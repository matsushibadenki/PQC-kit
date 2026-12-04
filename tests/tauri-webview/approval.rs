// Native test prompt. Each matching invocation delivers its own decision handle.
use std::sync::{Arc, Mutex};
use tauri::{ResourceId, Webview, Wry};
use tauri_plugin_pqc_kit::{ApprovalRequest, Document, Operation, attach};
use tokio::sync::mpsc;

pub struct ApprovalCase {
    pub operation: Operation,
    document: Arc<Document>,
    prompts: mpsc::UnboundedSender<ApprovalRequest<Wry>>,
    pending: tokio::sync::Mutex<mpsc::UnboundedReceiver<ApprovalRequest<Wry>>>,
    original: Mutex<Option<ApprovalRequest<Wry>>>,
}

impl ApprovalCase {
    pub fn new(operation: Operation, bytes: &[u8]) -> Self {
        let (prompts, pending) = mpsc::unbounded_channel();
        Self {
            operation,
            document: Arc::new(Document::new(bytes.to_vec())),
            prompts,
            pending: pending.into(),
            original: Mutex::new(None),
        }
    }

    pub fn attach(&self, view: &Webview) -> ResourceId {
        attach(view, self.document.clone())
    }

    pub fn prompt(&self, request: ApprovalRequest<Wry>) {
        if request.webview.label() == "peer"
            && request.operation == self.operation
            && Arc::ptr_eq(&request.document, &self.document)
        {
            let _ = self.prompts.send(request);
        } else {
            request.respond(true);
        }
    }

    pub async fn next(&self, id: ResourceId) -> Result<ApprovalRequest<Wry>, String> {
        let request = self
            .pending
            .lock()
            .await
            .recv()
            .await
            .ok_or("missing native prompt")?;
        if request.document_id != id {
            return Err("approval requested for unexpected handle".into());
        }
        Ok(request)
    }

    pub async fn hold_original(&self, id: ResourceId) -> Result<(), String> {
        let request = self.next(id).await?;
        *self.original.lock().unwrap() = Some(request);
        Ok(())
    }

    pub fn approve_original(&self) -> Result<(), String> {
        self.original
            .lock()
            .unwrap()
            .take()
            .ok_or("missing original prompt")?
            .respond(true);
        Ok(())
    }
}
