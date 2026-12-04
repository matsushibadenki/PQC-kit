use std::sync::Arc;
use tauri::{AppHandle, ResourceId, Webview};
use tauri_plugin_pqc_kit::{Document, Recipient, RecipientKeyring, Signer, attach};

macro_rules! fixture {
    ($file:literal) => {
        include_bytes!(concat!("../../swift/Tests/PQCKitTests/Profile1/", $file))
    };
}

#[tauri::command]
fn sample_document(webview: Webview, archived: bool) -> ResourceId {
    let bytes: &[u8] = if archived {
        fixture!("envelope.bin")
    } else {
        fixture!("plaintext.bin")
    };
    attach(&webview, Arc::new(Document::new(bytes.to_vec())))
}

#[tauri::command]
fn finish(app: AppHandle, result: Result<(), String>) {
    match result {
        Ok(()) => {
            println!("PQC WebView checks passed");
            app.exit(0);
        }
        Err(reason) => {
            eprintln!("WebView test failed: {reason}");
            app.exit(1);
        }
    }
}

fn main() {
    eprintln!(
        "WebView runtime: {}",
        tauri::webview_version().expect("installed WebView runtime")
    );
    tauri::Builder::default()
        .plugin(tauri_plugin_pqc_kit::init_with_keyring(
            RecipientKeyring::new(
                Recipient::generate().expect("recipient"),
                [Recipient::from_seed(fixture!("recipient.seed")).expect("fixture recipient")],
            ),
            Signer::generate().expect("signer"),
        ))
        .invoke_handler(tauri::generate_handler![sample_document, finish])
        .run(tauri::generate_context!())
        .expect("start WebView test");
}
