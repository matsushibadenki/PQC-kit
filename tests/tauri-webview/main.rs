mod approval;
mod pending;

use approval::ApprovalCase;

use pending::{PendingCall, TrackedReply};
use std::sync::{Arc, atomic::Ordering};
use tauri::{
    AppHandle, Manager, ResourceId, RunEvent, State, Webview, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_pqc_kit::{Document, Operation, Recipient, RecipientKeyring, Signer, attach};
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
    approval: Option<Arc<ApprovalCase>>,
    expect_invalid_envelope: bool,
    conformance: bool,
    plaintext: Arc<Document>,
    owner_id: watch::Sender<Option<ResourceId>>,
    peer_stage: watch::Sender<PeerStage>,
}

#[tauri::command]
fn conformance_enabled(panels: State<'_, Panels>) -> bool {
    panels.conformance
}

#[tauri::command]
fn conformance_document(webview: Webview, bytes: Vec<u8>) -> ResourceId {
    attach(&webview, Arc::new(Document::new(bytes)))
}

#[tauri::command]
fn conformance_plaintext(webview: Webview, id: ResourceId) -> Result<bool, String> {
    Ok(tauri_plugin_pqc_kit::document(&webview, id)?.bytes() == fixture!("plaintext.bin"))
}

#[tauri::command]
fn conformance_passed(webview: Webview, cases: Vec<String>) -> Result<(), String> {
    if webview.label() != "main" {
        return Err("expected main WebView conformance result".into());
    }
    println!("Profile 1 cases: {}", cases.join(","));
    Ok(())
}

#[tauri::command]
fn damaged_envelope(webview: Webview) -> ResourceId {
    let mut bytes = fixture!("envelope.bin").to_vec();
    *bytes.last_mut().expect("fixture authentication tag") ^= 1;
    attach(&webview, Arc::new(Document::new(bytes)))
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
    envelope: ResourceId,
    probe: State<'_, Arc<PendingCall>>,
    panels: State<'_, Panels>,
) -> Result<(ResourceId, bool), String> {
    if webview.label() != "peer" || !matches!(*panels.peer_stage.borrow(), PeerStage::Original) {
        return Err("expected original peer".into());
    }
    let input = if let Some(case) = &panels.approval {
        case.attach(&webview)
    } else if panels.expect_invalid_envelope {
        damaged_envelope(webview)
    } else {
        envelope
    };
    probe.armed.store(true, Ordering::SeqCst);
    Ok((
        input,
        panels
            .approval
            .as_ref()
            .is_some_and(|c| c.operation == Operation::Sign),
    ))
}

#[tauri::command]
fn replacement_input(
    webview: Webview,
    panels: State<'_, Panels>,
) -> Result<Option<(ResourceId, bool)>, String> {
    if webview.label() != "peer" || !matches!(*panels.peer_stage.borrow(), PeerStage::Destroyed(_))
    {
        return Err("expected replacement peer".into());
    }
    Ok(panels
        .approval
        .as_ref()
        .map(|case| (case.attach(&webview), case.operation == Operation::Sign)))
}

#[tauri::command]
async fn approve_retry(
    webview: Webview,
    panels: State<'_, Panels>,
    id: ResourceId,
) -> Result<(), String> {
    if webview.label() != "peer" || !matches!(*panels.peer_stage.borrow(), PeerStage::Destroyed(_))
    {
        return Err("expected replacement peer".into());
    }
    panels
        .approval
        .as_ref()
        .ok_or("expected approval case")?
        .next(id)
        .await?
        .respond(true);
    Ok(())
}

#[tauri::command]
async fn resume_pending(
    replacement_id: Option<ResourceId>,
    webview: Webview,
    probe: State<'_, Arc<PendingCall>>,
    panels: State<'_, Panels>,
) -> Result<[u32; 2], String> {
    if webview.label() != "peer" || !matches!(*panels.peer_stage.borrow(), PeerStage::Destroyed(_))
    {
        return Err("expected replacement peer".into());
    }
    let callbacks = *probe.callbacks.get().ok_or("old callbacks missing")?;
    let mut completed = probe.completed.subscribe();
    eprintln!("Replacement observer ready; resuming original request");
    let replacement = if let Some(case) = &panels.approval {
        // Both invocations are now awaiting decisions for the very same Rust document.
        let request = case
            .next(replacement_id.ok_or("missing replacement handle")?)
            .await?;
        case.approve_original()?;
        Some(request)
    } else {
        tokio::task::block_in_place(|| probe.resume.wait());
        None
    };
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
    match (replacement, panels.expect_invalid_envelope, result) {
        (Some(request), _, TrackedReply::ApprovalExpired) => request.respond(false),
        (None, true, TrackedReply::InvalidEnvelope) => {}
        (None, false, TrackedReply::Document(id)) => {
            if tauri_plugin_pqc_kit::document(&webview, id).is_ok() {
                return Err("late result was attached to the replacement WebView".into());
            }
        }
        _ => return Err(format!("unexpected original command outcome: {result:?}")),
    }
    Ok(callbacks)
}

#[tauri::command]
async fn ready_to_close(
    input: ResourceId,
    webview: Webview,
    panels: State<'_, Panels>,
    handles: [ResourceId; 2],
    callbacks: [u32; 2],
    probe: State<'_, Arc<PendingCall>>,
) -> Result<(), String> {
    if webview.label() != "peer" || !matches!(*panels.peer_stage.borrow(), PeerStage::Original) {
        return Err("expected original peer".into());
    }
    probe
        .callbacks
        .set(callbacks)
        .map_err(|_| "duplicate old request")?;
    if let Some(case) = &panels.approval {
        case.hold_original(input).await?;
    } else {
        probe.polled.notified().await;
    }
    eprintln!("Original request in flight; closing peer");
    panels
        .peer_stage
        .send_replace(PeerStage::ReadyToClose(handles));
    Ok(())
}

#[tauri::command]
fn original_request_settled(app: AppHandle, panels: State<'_, Panels>, outcome: String) {
    // The old page may still run its own fetch continuation after its native
    // window has closed. The replacement independently checks its callback map.
    if matches!(
        *panels.peer_stage.borrow(),
        PeerStage::Original | PeerStage::ReadyToClose(_)
    ) {
        eprintln!("Original request completed before its window closed: {outcome}");
        app.exit(1);
    }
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
    println!(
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
    let scenario = std::env::args().nth(1).unwrap_or_else(|| "success".into());
    let approval = match scenario.as_str() {
        "approval-sign" => Some(Arc::new(ApprovalCase::new(
            Operation::Sign,
            fixture!("plaintext.bin"),
        ))),
        "approval-open" => Some(Arc::new(ApprovalCase::new(
            Operation::Open,
            fixture!("envelope.bin"),
        ))),
        "success" | "authentication-error" => None,
        other => panic!("unknown WebView test case: {other}"),
    };
    let ring = RecipientKeyring::new(
        Recipient::generate().expect("recipient"),
        [Recipient::from_seed(fixture!("recipient.seed")).expect("fixture recipient")],
    );
    let signer = Signer::generate().expect("signer");
    let plugin = if let Some(case) = approval.clone() {
        tauri_plugin_pqc_kit::init_with_approval(ring, signer, move |request| case.prompt(request))
    } else {
        tauri_plugin_pqc_kit::init_with_keyring(ring, signer)
    };
    tauri::Builder::default()
        .manage(PendingCall::install(
            approval.as_ref().map_or(Operation::Open, |c| c.operation),
            approval.is_none(),
        ))
        .manage(Panels {
            approval,
            expect_invalid_envelope: scenario == "authentication-error",
            conformance: scenario == "success",
            plaintext: Arc::new(Document::new(fixture!("plaintext.bin").to_vec())),
            owner_id: watch::channel(None).0,
            peer_stage: watch::channel(PeerStage::Original).0,
        })
        .plugin(plugin)
        .invoke_handler(tauri::generate_handler![
            conformance_enabled,
            conformance_document,
            conformance_plaintext,
            conformance_passed,
            sample_document,
            damaged_envelope,
            close_peer,
            reopen_peer,
            peer_handles,
            ready_to_close,
            original_request_settled,
            arm_pending,
            resume_pending,
            replacement_input,
            approve_retry,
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
