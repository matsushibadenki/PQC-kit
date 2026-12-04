//! Tauri 2 commands over Rust-owned documents. Grant each command to trusted webviews via capabilities.
pub use pqc_kit::{Recipient, RecipientKeyring, Signer};
use std::sync::Arc;
use tauri::{
    Manager, Resource, ResourceId, Runtime, State, Webview,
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

struct Keys {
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
fn public_keys(keys: State<'_, Keys>) -> PublicKeys {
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

#[tauri::command]
async fn open<R: Runtime>(webview: Webview<R>, id: ResourceId) -> Result<ResourceId, String> {
    let doc = document(&webview, id)?;
    let app = webview.app_handle().clone();
    let bytes = tauri::async_runtime::spawn_blocking(move || {
        app.state::<Keys>().recipient.open(doc.bytes())
    })
    .await
    .map_err(|_| "worker failed")?
    .map_err(|e| e.to_string())?;
    Ok(attach(&webview, Arc::new(Document::new(bytes))))
}

#[tauri::command]
async fn sign<R: Runtime>(webview: Webview<R>, id: ResourceId) -> Result<Vec<u8>, String> {
    let doc = document(&webview, id)?;
    let app = webview.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || app.state::<Keys>().signer.sign(doc.bytes()))
        .await
        .map_err(|_| "worker failed")?
        .map_err(|e| e.to_string())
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
    Builder::new("pqc-kit")
        .setup(move |app, _| {
            if !app.manage(Keys { recipient, signer }) {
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
