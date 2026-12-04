//! Tauri 2 commands over Rust-owned documents. Grant each command to trusted webviews via capabilities.
pub use pqc_kit::{Recipient, RecipientKeyring, Signer, VerifierKeyring, signer_key_id};
use std::sync::Arc;
use tauri::{
    Manager, Resource, ResourceId, Runtime, Webview,
    plugin::{Builder, TauriPlugin},
};
use zeroize::Zeroizing;

pub struct Document(Zeroizing<Vec<u8>>);
impl Resource for Document {}

impl Document {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(Zeroizing::new(bytes))
    }
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

/// Give a webview a handle to a host-owned document. The host can share the same Arc across panels.
pub fn attach<R: Runtime>(view: &Webview<R>, doc: Arc<Document>) -> ResourceId {
    view.resources_table().add_arc(doc)
}

pub fn document<R: Runtime>(view: &Webview<R>, id: ResourceId) -> Result<Arc<Document>, String> {
    view.resources_table()
        .get(id)
        .map_err(|_| "unknown document".to_owned())
}

#[tauri::command]
fn release<R: Runtime>(webview: Webview<R>, id: ResourceId) -> Result<(), String> {
    let document = webview
        .resources_table()
        .take::<Document>(id)
        .map_err(|_| "unknown document".to_owned())?;
    drop(document);
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Operation {
    Sign,
    Open,
}

/// A single native approval prompt. Dropping it without responding denies the operation.
pub struct ApprovalRequest<R: Runtime> {
    pub operation: Operation,
    pub webview: Webview<R>,
    pub document_id: ResourceId,
    pub document: Arc<Document>,
    decision: tokio::sync::oneshot::Sender<bool>,
}

impl<R: Runtime> ApprovalRequest<R> {
    pub fn respond(self, allow: bool) {
        let _ = self.decision.send(allow);
    }
}

type ApprovalHandler<R> = Box<dyn Fn(ApprovalRequest<R>) + Send + Sync>;

struct Keys<R: Runtime> {
    approval: Option<ApprovalHandler<R>>,
    recipient: RecipientKeyring,
    signer: Signer,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PublicKeys {
    recipient: Vec<u8>,
    signer: Vec<u8>,
}

#[tauri::command]
fn public_keys<R: Runtime>(view: Webview<R>) -> PublicKeys {
    let keys = view.state::<Keys<R>>();
    PublicKeys {
        recipient: keys.recipient.public_key(),
        signer: keys.signer.public_key(),
    }
}

#[tauri::command]
async fn seal<R: Runtime>(
    webview: Webview<R>,
    id: ResourceId,
    public_key: Vec<u8>,
) -> Result<ResourceId, String> {
    let doc = document(&webview, id)?;
    let bytes =
        tauri::async_runtime::spawn_blocking(move || pqc_kit::seal(&public_key, doc.bytes()))
            .await
            .map_err(|_| "worker failed")?
            .map_err(|e| e.to_string())?;
    Ok(attach(&webview, Arc::new(Document::new(bytes))))
}

// Webview equality compares labels. Clones of one instance share its resource
// table, which stays allocated while the requesting Webview handle is held.
fn still_attached<R: Runtime>(caller: &Webview<R>, id: ResourceId, doc: &Arc<Document>) -> bool {
    let original_table = std::ptr::from_ref(&*caller.resources_table());
    caller
        .window()
        .webviews()
        .into_iter()
        .find(|view| view.label() == caller.label())
        .is_some_and(|live| {
            let table = live.resources_table();
            std::ptr::eq(original_table, &*table)
                && table
                    .get::<Document>(id)
                    .is_ok_and(|current| Arc::ptr_eq(&current, doc))
        })
}

async fn use_key<R: Runtime>(
    caller: Webview<R>,
    id: ResourceId,
    operation: Operation,
) -> Result<Vec<u8>, String> {
    let doc = document(&caller, id)?;
    let keys = caller.state::<Keys<R>>();
    let needs_approval = keys.approval.is_some();
    if let Some(prompt) = &keys.approval {
        let (decision, answer) = tokio::sync::oneshot::channel();
        prompt(ApprovalRequest {
            operation,
            webview: caller.clone(),
            document_id: id,
            document: doc.clone(),
            decision,
        });
        if !answer.await.unwrap_or(false) {
            return Err("approval denied".into());
        }
    }
    tauri::async_runtime::spawn_blocking(move || {
        if needs_approval && !still_attached(&caller, id, &doc) {
            return Err("approval expired".into());
        }
        let keys = caller.state::<Keys<R>>();
        match operation {
            Operation::Open => keys.recipient.open(doc.bytes()),
            Operation::Sign => keys.signer.sign(doc.bytes()),
        }
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|_| "worker failed")?
}

#[tauri::command]
async fn open<R: Runtime>(webview: Webview<R>, id: ResourceId) -> Result<ResourceId, String> {
    let bytes = use_key(webview.clone(), id, Operation::Open).await?;
    Ok(attach(&webview, Arc::new(Document::new(bytes))))
}

#[tauri::command]
async fn sign<R: Runtime>(webview: Webview<R>, id: ResourceId) -> Result<Vec<u8>, String> {
    use_key(webview, id, Operation::Sign).await
}

#[tauri::command]
async fn verify<R: Runtime>(
    webview: Webview<R>,
    id: ResourceId,
    public_key: Vec<u8>,
    signature: Vec<u8>,
) -> Result<bool, String> {
    let doc = document(&webview, id)?;
    tauri::async_runtime::spawn_blocking(move || {
        pqc_kit::verify(&public_key, doc.bytes(), &signature)
    })
    .await
    .map_err(|_| "worker failed".into())
}

pub fn init<R: Runtime>(recipient: Recipient, signer: Signer) -> TauriPlugin<R> {
    init_with_keyring(RecipientKeyring::new(recipient, []), signer)
}

pub fn init_with_keyring<R: Runtime>(
    recipient: RecipientKeyring,
    signer: Signer,
) -> TauriPlugin<R> {
    plugin(recipient, signer, None)
}

/// Ask the trusted host for a fresh decision before every sign or decrypt operation.
/// Start the prompt without blocking and move the request into its completion callback.
pub fn init_with_approval<R: Runtime>(
    recipient: RecipientKeyring,
    signer: Signer,
    prompt: impl Fn(ApprovalRequest<R>) + Send + Sync + 'static,
) -> TauriPlugin<R> {
    plugin(recipient, signer, Some(Box::new(prompt)))
}

fn plugin<R: Runtime>(
    recipient: RecipientKeyring,
    signer: Signer,
    approval: Option<ApprovalHandler<R>>,
) -> TauriPlugin<R> {
    Builder::new("pqc-kit")
        .setup(move |app, _| {
            if !app.manage(Keys {
                recipient,
                signer,
                approval,
            }) {
                return Err("PQC keys are already registered".into());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            public_keys,
            seal,
            open,
            sign,
            verify,
            release
        ])
        .build()
}
