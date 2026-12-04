// Test-only instrumentation for the locked Tauri IPC implementation. Observe one
// real plugin command and its matching transport responder. In the decryption
// cases we also pause the async task after its first poll.
use std::{
    fmt,
    sync::{
        Arc, Barrier, OnceLock,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
};
use tauri::ResourceId;
use tauri_plugin_pqc_kit::Operation;
use tokio::sync::{Notify, watch};
use tracing::{
    field::{Field, Visit},
    span::{Attributes, Id},
};
use tracing_subscriber::{
    Layer, Registry,
    layer::{Context, SubscriberExt},
};

#[derive(Clone, Copy, Debug)]
pub enum TrackedReply {
    Document(ResourceId),
    InvalidEnvelope,
    ApprovalExpired,
}

pub struct PendingCall {
    operation: Operation,
    pause_after_poll: bool,
    pub armed: AtomicBool,
    pub polled: Notify,
    pub resume: Barrier,
    pub callbacks: OnceLock<[u32; 2]>,
    pub completed: watch::Sender<Option<Result<TrackedReply, String>>>,
}

impl PendingCall {
    pub fn install(operation: Operation, pause_after_poll: bool) -> Arc<Self> {
        let probe = Arc::new(Self {
            operation,
            pause_after_poll,
            armed: false.into(),
            polled: Notify::new(),
            resume: Barrier::new(2),
            callbacks: OnceLock::new(),
            completed: watch::channel(None).0,
        });
        tracing::subscriber::set_global_default(Registry::default().with(Observe(probe.clone())))
            .expect("install IPC test observer");
        probe
    }
}

struct Observe(Arc<PendingCall>);
struct Request;
struct Pause(AtomicBool);
#[derive(Default)]
struct Reply(Option<TrackedReply>);

#[derive(Default)]
struct Fields {
    operation: Option<Operation>,
    result: Option<TrackedReply>,
}
impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "cmd" => {
                self.operation = match value {
                    "plugin:pqc-kit|open" => Some(Operation::Open),
                    "plugin:pqc-kit|sign" => Some(Operation::Sign),
                    _ => None,
                }
            }
            // Tauri's fetch responder records rejections as "error"; the
            // postMessage responder records the same InvokeError as "response".
            "response" | "error" => {
                let rejection =
                    tauri::ipc::InvokeError::from("invalid or unauthenticated envelope");
                self.result = if value == format!("{rejection:?}") {
                    Some(TrackedReply::InvalidEnvelope)
                } else if value
                    == format!("{:?}", tauri::ipc::InvokeError::from("approval expired"))
                {
                    Some(TrackedReply::ApprovalExpired)
                } else if field.name() == "response" {
                    value.parse().ok().map(TrackedReply::Document)
                } else {
                    None
                };
            }
            _ => {}
        }
    }
    fn record_debug(&mut self, _: &Field, _: &dyn fmt::Debug) {}
}

impl Layer<Registry> for Observe {
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, ctx: Context<'_, Registry>) {
        let span = ctx.span(id).unwrap();
        match attrs.metadata().name() {
            "ipc::request::handle" if self.0.armed.load(SeqCst) => {
                let mut fields = Fields::default();
                attrs.record(&mut fields);
                if fields.operation == Some(self.0.operation) && self.0.armed.swap(false, SeqCst) {
                    eprintln!("Tracking the original peer’s document request");
                    span.extensions_mut().insert(Request);
                    // The async command span is created under the transport request;
                    // the responder uses the handle span as its explicit parent.
                    span.parent()
                        .expect("IPC transport span")
                        .extensions_mut()
                        .insert(Request);
                }
            }
            "ipc::request::run"
                if self.0.pause_after_poll
                    && attrs
                        .metadata()
                        .target()
                        .starts_with("tauri_plugin_pqc_kit")
                    && span
                        .scope()
                        .skip(1)
                        .any(|s| s.extensions().get::<Request>().is_some()) =>
            {
                span.extensions_mut().insert(Pause(true.into()));
            }
            "ipc::request::respond" => {
                if span
                    .parent()
                    .is_some_and(|p| p.extensions().get::<Request>().is_some())
                {
                    span.extensions_mut().insert(Reply::default());
                }
            }
            "ipc::request::response" => {
                if let Some(parent) = span.parent()
                    && let Some(reply) = parent.extensions_mut().get_mut::<Reply>()
                {
                    let mut fields = Fields::default();
                    attrs.record(&mut fields);
                    reply.0 = fields.result;
                }
            }
            _ => {}
        }
    }

    fn on_exit(&self, id: &Id, ctx: Context<'_, Registry>) {
        let span = ctx.span(id).unwrap();
        if span.metadata().name() == "ipc::request::run" {
            let pause = span
                .extensions()
                .get::<Pause>()
                .is_some_and(|p| p.0.swap(false, SeqCst));
            if pause {
                eprintln!("Original peer open polled; holding its reply");
                // Hand off Tokio's worker queue before waking the command that
                // closes the panel; that command may already be queued locally.
                tokio::task::block_in_place(|| {
                    self.0.polled.notify_one();
                    self.0.resume.wait();
                });
            }
        }
    }

    fn on_close(&self, id: Id, ctx: Context<'_, Registry>) {
        if let Some(span) = ctx.span(&id)
            && let Some(reply) = span.extensions().get::<Reply>()
        {
            let result = reply.0.ok_or_else(|| {
                "unrecognized or missing response from the original command".to_owned()
            });
            eprintln!("Original peer IPC responder returned: {result:?}");
            self.0.completed.send_replace(Some(result));
        }
    }
}
