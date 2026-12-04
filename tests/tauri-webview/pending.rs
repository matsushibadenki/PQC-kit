// Test-only instrumentation for the locked Tauri IPC implementation. Observe one
// real plugin open, pause its async task after its first poll, then observe the
// matching transport responder returning. Other commands continue normally.
use std::{
    fmt,
    sync::{
        Arc, Barrier, OnceLock,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
};
use tauri::ResourceId;
use tokio::sync::{Notify, watch};
use tracing::{
    field::{Field, Visit},
    span::{Attributes, Id},
};
use tracing_subscriber::{
    Layer, Registry,
    layer::{Context, SubscriberExt},
};

pub struct PendingOpen {
    pub armed: AtomicBool,
    pub polled: Notify,
    pub resume: Barrier,
    pub callbacks: OnceLock<[u32; 2]>,
    pub completed: watch::Sender<Option<Result<ResourceId, String>>>,
}

impl PendingOpen {
    pub fn install() -> Arc<Self> {
        let probe = Arc::new(Self {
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

struct Observe(Arc<PendingOpen>);
struct Request;
struct Pause(AtomicBool);
#[derive(Default)]
struct Reply(Option<ResourceId>);

#[derive(Default)]
struct Fields {
    open: bool,
    result: Option<ResourceId>,
}
impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        match field.name() {
            "cmd" => self.open = value == "plugin:pqc-kit|open",
            "response" => self.result = value.parse().ok(),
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
                if fields.open && self.0.armed.swap(false, SeqCst) {
                    eprintln!("Tracking the original peer’s open request");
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
                if attrs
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
                self.0.polled.notify_one();
                self.0.resume.wait();
            }
        }
    }

    fn on_close(&self, id: Id, ctx: Context<'_, Registry>) {
        if let Some(span) = ctx.span(&id)
            && let Some(reply) = span.extensions().get::<Reply>()
        {
            let result = reply
                .0
                .ok_or_else(|| "old open did not return a document handle".to_owned());
            eprintln!("Original peer IPC responder returned");
            self.0.completed.send_replace(Some(result));
        }
    }
}
