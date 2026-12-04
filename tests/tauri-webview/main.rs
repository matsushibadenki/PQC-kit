mod pending;

use pending::PendingOpen;
use std::sync::{Arc, atomic::Ordering};
use tauri::{
    AppHandle, Manager, ResourceId, RunEvent, State, Webview, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_pqc_kit::{Document, Recipient, RecipientKeyring, Signer, attach};
use tokio::sync::watch;

macro_rules! fixture {
    ($file:literal) => {
        include_bytes!(concat!("../../swift/Tests/PQCKitTests/Profile1/", $file))
    };
}

#[derive(Clone, Copy)]
enum PeerStage {
    Original,
    ReadyToClose([ResourceId; 2]),
    Destroyed([ResourceId; 2]),
    Verified,
}

struct Panels {
    plaintext: Arc<Document>,
    owner_id: watch::Sender<Option<ResourceId>>,
    peer_stage: watch::Sender<PeerStage>,
}

#[tauri::command]
fn sample_document(webview: Webview, panels: State<'_, Panels>, archived: bool) -> ResourceId {
    let doc = if archived {
        Arc::new(Document::new(fixture!("envelope.bin").to_vec()))
    } else {
        Arc::clone(&panels.plaintext)
    };
    attach(&webview, doc)
}

// Only the numeric ID crosses panels. Each plugin command still resolves it in
// the resource table of its actual caller. Watch retains messages across startup order.
#[tauri::command]
async fn close_peer(
    app: AppHandle,
    webview: Webview,
    panels: State<'_, Panels>,
    id: ResourceId,
) -> Result<(), String> {
    if webview.label() != "main" {
        return Err("expected owner panel".into());
    }
    let mut stage = panels.peer_stage.subscribe();
    panels.owner_id.send_replace(Some(id));
    stage
        .wait_for(|s| matches!(s, PeerStage::ReadyToClose(_)))
        .await
        .map_err(|e| e.to_string())?;
    app.get_webview_window("peer")
        .ok_or("original peer missing")?
        .close()
        .map_err(|e| e.to_string())?;
    stage
        .wait_for(|s| matches!(s, PeerStage::Destroyed(_)))
        .await
        .map_err(|e| e.to_string())?;
    if app.get_webview_window("peer").is_some() {
        return Err("peer still registered after destruction".into());
    }
    Ok(())
}

#[tauri::command]
async fn reopen_peer(
    app: AppHandle,
    webview: Webview,
    panels: State<'_, Panels>,
) -> Result<(), String> {
    let mut stage = panels.peer_stage.subscribe();
    if webview.label() != "main" || !matches!(*stage.borrow(), PeerStage::Destroyed(_)) {
        return Err("expected owner after peer destruction".into());
    }
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == "peer")
        .ok_or("peer config missing")?;
    WebviewWindowBuilder::from_config(&app, config)
        .and_then(|builder| builder.build())
        .map_err(|e| e.to_string())?;
    stage
        .wait_for(|s| matches!(s, PeerStage::Verified))
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn peer_handles(
    webview: Webview,
    panels: State<'_, Panels>,
) -> Result<(ResourceId, Option<[ResourceId; 2]>), String> {
    if webview.label() != "peer" {
        return Err("expected peer panel".into());
    }
    let mut ids = panels.owner_id.subscribe();
    let ready = ids
        .wait_for(Option::is_some)
        .await
        .map_err(|e| e.to_string())?;
    let owner = ready.ok_or("owner handle missing")?;
    match *panels.peer_stage.borrow() {
        PeerStage::Original => Ok((owner, None)),
        PeerStage::Destroyed(old) => Ok((owner, Some(old))),
        _ => Err("unexpected peer startup".into()),
    }
}

#[tauri::command]
fn arm_pending(
    webview: Webview,
    probe: State<'_, Arc<PendingOpen>>,
    panels: State<'_, Panels>,
) -> Result<(), String> {
    if webview.label() != "peer" || !matches!(*panels.peer_stage.borrow(), PeerStage::Original) {
        return Err("expected original peer".into());
    }
    probe.armed.store(true, Ordering::SeqCst);
    Ok(())
}

#[tauri::command]
async fn resume_pending(
    webview: Webview,
    probe: State<'_, Arc<PendingOpen>>,
    panels: State<'_, Panels>,
) -> Result<[u32; 2], String> {
    if webview.label() != "peer" || !matches!(*panels.peer_stage.borrow(), PeerStage::Destroyed(_))
    {
        return Err("expected replacement peer".into());
    }
    let callbacks = *probe.callbacks.get().ok_or("old callbacks missing")?;
    let mut completed = probe.completed.subscribe();
    probe.resume.wait();
    let result = completed
        .wait_for(Option::is_some)
        .await
        .map_err(|e| e.to_string())?
        .clone()
        .ok_or("old response missing")??;
    // Queue a JS round trip after the old transport handoff. The observer in
    // the replacement stays installed until this and its own IPC reply complete.
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    webview
        .eval_with_callback("true", move |value| {
            let _ = tx.try_send(value);
        })
        .map_err(|e| e.to_string())?;
    if rx.recv().await.as_deref() != Some("true") {
        return Err("replacement WebView did not acknowledge the JS round trip".into());
    }
    if tauri_plugin_pqc_kit::document(&webview, result).is_ok() {
        return Err("late result was attached to the replacement WebView".into());
    }
    Ok(callbacks)
}

#[tauri::command]
async fn ready_to_close(
    webview: Webview,
    panels: State<'_, Panels>,
    handles: [ResourceId; 2],
    callbacks: [u32; 2],
    probe: State<'_, Arc<PendingOpen>>,
) -> Result<(), String> {
    if webview.label() != "peer" || !matches!(*panels.peer_stage.borrow(), PeerStage::Original) {
        return Err("expected original peer".into());
    }
    probe
        .callbacks
        .set(callbacks)
        .map_err(|_| "duplicate old request")?;
    probe.polled.notified().await;
    panels
        .peer_stage
        .send_replace(PeerStage::ReadyToClose(handles));
    Ok(())
}

#[tauri::command]
fn finish(app: AppHandle, webview: Webview, panels: State<'_, Panels>, result: Result<(), String>) {
    let stage = *panels.peer_stage.borrow();
    match (webview.label(), result) {
        ("peer", Ok(())) if matches!(stage, PeerStage::Destroyed(_)) => {
            panels.peer_stage.send_replace(PeerStage::Verified);
        }
        ("main", Ok(())) if matches!(stage, PeerStage::Verified) => {
            println!("PQC WebView checks passed");
            app.exit(0);
        }
        (panel, result) => {
            eprintln!("WebView test failed in {panel}: {result:?}");
            app.exit(1);
        }
    }
}

fn main() {
    eprintln!(
        "WebView runtime: {}",
        tauri::webview_version().expect("installed WebView runtime")
    );
    // The old task waits on one worker while the remaining IPC commands run.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .unwrap();
    tauri::async_runtime::set(runtime.handle().clone());
    tauri::Builder::default()
        .manage(PendingOpen::install())
        .manage(Panels {
            plaintext: Arc::new(Document::new(fixture!("plaintext.bin").to_vec())),
            owner_id: watch::channel(None).0,
            peer_stage: watch::channel(PeerStage::Original).0,
        })
        .plugin(tauri_plugin_pqc_kit::init_with_keyring(
            RecipientKeyring::new(
                Recipient::generate().expect("recipient"),
                [Recipient::from_seed(fixture!("recipient.seed")).expect("fixture recipient")],
            ),
            Signer::generate().expect("signer"),
        ))
        .invoke_handler(tauri::generate_handler![
            sample_document,
            close_peer,
            reopen_peer,
            peer_handles,
            ready_to_close,
            arm_pending,
            resume_pending,
            finish
        ])
        .build(tauri::generate_context!())
        .expect("build WebView test")
        .run(|app, event| {
            // This run event follows removal from Tauri's window and WebView registries.
            if let RunEvent::WindowEvent {
                label,
                event: WindowEvent::Destroyed,
                ..
            } = event
                && label == "peer"
            {
                app.state::<Panels>().peer_stage.send_if_modified(|stage| {
                    if let PeerStage::ReadyToClose(handles) = *stage {
                        *stage = PeerStage::Destroyed(handles);
                        return true;
                    }
                    false
                });
            }
        });
}
