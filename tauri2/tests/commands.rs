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
