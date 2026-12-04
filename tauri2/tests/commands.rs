use serde_json::{Value, json};
use std::sync::Arc;
use tauri::{
    Manager, WebviewWindow, WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody},
    test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets},
    webview::InvokeRequest,
};
use tauri_plugin_pqc_kit::{
    Document, Recipient, RecipientKeyring, Signer, attach, document, init_with_keyring,
};

fn invoke(view: &WebviewWindow<MockRuntime>, name: &str, args: Value) -> Result<Value, Value> {
    let req = InvokeRequest {
        cmd: format!("plugin:pqc-kit|{name}"),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: "tauri://localhost".parse().unwrap(),
        body: InvokeBody::Json(args),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.into(),
    };
    get_ipc_response(view, req).map(|res| res.deserialize().unwrap())
}

#[test]
fn exchange_by_document_handle() {
    let mut context = mock_context(noop_assets());
    for name in ["public_keys", "seal", "open", "sign", "verify", "release"] {
        context
            .runtime_authority_mut()
            .__allow_command(format!("plugin:pqc-kit|{name}"), Default::default());
    }
    let old = Recipient::generate().unwrap();
    let old_envelope = pqc_kit::seal(&old.public_key(), b"archived").unwrap();
    let current = Recipient::generate().unwrap();
    let current_pk = current.public_key();
    let app = mock_builder()
        .plugin(init_with_keyring(
            RecipientKeyring::new(current, [old]),
            Signer::generate().unwrap(),
        ))
        .build(context)
        .unwrap();
    let view = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let id = attach(view.as_ref(), Arc::new(Document::new(b"document".to_vec())));
    let keys = invoke(&view, "public_keys", json!({})).unwrap();
    assert_eq!(keys["recipient"], json!(current_pk));
    let archived = attach(view.as_ref(), Arc::new(Document::new(old_envelope)));
    let opened = invoke(&view, "open", json!({"id": archived})).unwrap();
    let saved = document(view.as_ref(), serde_json::from_value(opened).unwrap()).unwrap();
    assert_eq!(saved.bytes(), b"archived");
    let sealed = invoke(
        &view,
        "seal",
        json!({"id": id, "publicKey": keys["recipient"]}),
    )
    .unwrap();
    let opened = invoke(&view, "open", json!({"id": sealed})).unwrap();
    let recovered = document(view.as_ref(), serde_json::from_value(opened).unwrap()).unwrap();
    assert_eq!(recovered.bytes(), b"document");
    let sig = invoke(&view, "sign", json!({"id": id})).unwrap();
    assert_eq!(
        invoke(
            &view,
            "verify",
            json!({"id": id, "publicKey": keys["signer"], "signature": sig})
        )
        .unwrap(),
        true
    );
    assert_eq!(
        invoke(
            &view,
            "verify",
            json!({"id": sealed, "publicKey": keys["signer"], "signature": sig})
        )
        .unwrap(),
        false
    );
    let second = WebviewWindowBuilder::new(&app, "second", Default::default())
        .build()
        .unwrap();
    assert!(invoke(&second, "sign", json!({"id": id})).is_err());
    assert!(invoke(&second, "release", json!({"id": id})).is_err());
    let shared = attach(second.as_ref(), document(view.as_ref(), id).unwrap());
    struct Other;
    impl tauri::Resource for Other {}
    let other = view.as_ref().resources_table().add(Other);
    assert!(invoke(&view, "release", json!({"id": other})).is_err());
    assert!(view.as_ref().resources_table().get::<Other>(other).is_ok());
    invoke(&view, "release", json!({"id": id})).unwrap();
    assert!(invoke(&view, "release", json!({"id": id})).is_err());
    assert!(invoke(&view, "sign", json!({"id": id})).is_err());
    assert_eq!(
        document(second.as_ref(), shared).unwrap().bytes(),
        b"document"
    );
}

#[test]
fn approval_is_single_use_and_bound_to_the_requested_document_and_operation() {
    use std::{sync::mpsc, thread, time::Duration};
    use tauri_plugin_pqc_kit::{Operation, init_with_approval};

    let mut context = mock_context(noop_assets());
    for name in ["sign", "open", "release"] {
        context
            .runtime_authority_mut()
            .__allow_command(format!("plugin:pqc-kit|{name}"), Default::default());
    }
    let recipient = Recipient::generate().unwrap();
    let signer = Signer::generate().unwrap();
    let public_key = signer.public_key();
    let plaintext = Arc::new(Document::new(b"approved".to_vec()));
    let encrypted = Arc::new(Document::new(
        pqc_kit::seal(&recipient.public_key(), plaintext.bytes()).unwrap(),
    ));
    let (send, receive) = mpsc::channel();
    let app = mock_builder()
        .plugin(init_with_approval(
            RecipientKeyring::new(recipient, []),
            signer,
            move |request| send.send(request).unwrap(),
        ))
        .build(context)
        .unwrap();
    let view = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let plain_id = attach(view.as_ref(), plaintext.clone());
    let cipher_id = attach(view.as_ref(), encrypted.clone());
    let prompt = || {
        receive
            .recv_timeout(Duration::from_secs(5))
            .expect("native approval callback")
    };
    thread::scope(|scope| {
        let sign = scope.spawn(|| invoke(&view, "sign", json!({"id": plain_id})));
        let signing = prompt();
        assert_eq!(signing.operation, Operation::Sign);
        assert_eq!(signing.webview.label(), view.label());
        assert_eq!(signing.document_id, plain_id);
        assert!(Arc::ptr_eq(&signing.document, &plaintext));

        let open = scope.spawn(|| invoke(&view, "open", json!({"id": cipher_id})));
        let opening = prompt();
        assert_eq!(opening.operation, Operation::Open);
        assert_eq!(opening.document_id, cipher_id);
        assert!(Arc::ptr_eq(&opening.document, &encrypted));
        drop(opening);
        assert_eq!(open.join().unwrap(), Err(json!("approval denied")));
        signing.respond(true);
        let signature: Vec<u8> = serde_json::from_value(sign.join().unwrap().unwrap()).unwrap();
        assert!(pqc_kit::verify(&public_key, plaintext.bytes(), &signature));

        let retry = scope.spawn(|| invoke(&view, "sign", json!({"id": plain_id})));
        let signing = prompt();
        invoke(&view, "release", json!({"id": plain_id})).unwrap();
        signing.respond(true);
        assert_eq!(retry.join().unwrap(), Err(json!("approval expired")));
    });
}
