use crate::{
    provider::Text,
    rank::{self, Reply, empty},
    store::{Db, Result, State},
    timing::MODEL_IDLE,
    worker,
};
use denial_ocr::priority;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use zbus::{message::Header, object_server::SignalEmitter};
pub const NAME: &str = "org.denialwm.PhotoSearch1";
pub const PATH: &str = "/org/denialwm/PhotoSearch1";
#[derive(Default)]
pub struct Pending(Mutex<HashMap<String, Arc<AtomicBool>>>);
impl Pending {
    pub fn replace(&self, key: &str) -> Arc<AtomicBool> {
        let flag = Arc::new(AtomicBool::new(false));
        if let Some(old) = self.0.lock().unwrap().insert(key.into(), flag.clone()) {
            old.store(true, Ordering::Release)
        }
        flag
    }
    pub fn cancel(&self, key: &str) {
        if let Some(old) = self.0.lock().unwrap().remove(key) {
            old.store(true, Ordering::Release)
        }
    }
    fn finish(&self, key: &str, flag: &Arc<AtomicBool>) -> bool {
        let mut p = self.0.lock().unwrap();
        if p.get(key).is_some_and(|x| Arc::ptr_eq(x, flag)) {
            p.remove(key);
            true
        } else {
            false
        }
    }
}
pub struct Api {
    pub state: Mutex<State>,
    path: PathBuf,
    pending: Pending,
    text: Mutex<(Option<Instant>, Text)>,
    wake: std::sync::mpsc::SyncSender<()>,
}
impl Api {
    fn expire(&self) -> Duration {
        let Ok(mut slot) = self.text.try_lock() else {
            return MODEL_IDLE;
        };
        if let Some(at) = slot.0 {
            if let Some(left) = MODEL_IDLE.checked_sub(at.elapsed()) {
                return left;
            }
            *slot = (None, Text::default());
        }
        Duration::MAX
    }
    async fn request(
        self: &Arc<Self>,
        sender: String,
        input: String,
        limit: u32,
        similar: bool,
    ) -> Reply {
        let flag = self.pending.replace(&sender);
        let api = self.clone();
        let work = flag.clone();
        let response = blocking::unblock(move || {
            let cancelled = || work.load(Ordering::Acquire);
            if cancelled() {
                return empty("cancelled");
            }
            let q = if similar { &input } else { input.trim() };
            if limit == 0 || q.is_empty() || (!similar && q.len() > 256) {
                return empty("invalid");
            }
            let _lease = priority::foreground().ok();
            rank::query(
                &api.path,
                q,
                limit,
                similar,
                || {
                    let mut slot = api.text.lock().unwrap();
                    if cancelled() {
                        return Err("cancelled");
                    }
                    let r = slot.1.search(q);
                    slot.0 = Some(Instant::now());
                    drop(slot);
                    let _ = api.wake.try_send(());
                    r
                },
                cancelled,
            )
            .unwrap_or_else(|_| empty("unavailable"))
        })
        .await;
        if self.pending.finish(&sender, &flag) {
            response
        } else {
            empty("cancelled")
        }
    }
}
struct Service(Arc<Api>);
fn sender(h: &Header<'_>) -> String {
    h.sender().map(ToString::to_string).unwrap_or_default()
}
#[zbus::interface(name = "org.denialwm.PhotoSearch1")]
impl Service {
    #[zbus(out_args("status", "hits"))]
    async fn search(
        &self,
        text: String,
        limit: u32,
        #[zbus(header)] h: Header<'_>,
    ) -> (String, Vec<(String, f64, String, String)>) {
        self.0.request(sender(&h), text, limit, false).await
    }
    #[zbus(out_args("status", "hits"))]
    async fn similar(
        &self,
        path: String,
        limit: u32,
        #[zbus(header)] h: Header<'_>,
    ) -> (String, Vec<(String, f64, String, String)>) {
        self.0.request(sender(&h), path, limit, true).await
    }
    fn cancel(&self, #[zbus(header)] h: Header<'_>) {
        self.0.pending.cancel(&sender(&h))
    }
    #[zbus(out_args("done", "total", "text_pending", "charging"))]
    fn state(&self) -> (u32, u32, u32, bool) {
        *self.0.state.lock().unwrap()
    }
    #[zbus(signal)]
    async fn changed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}
pub fn serve() -> Result<()> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME")?);
    let root = home.join("Pictures");
    let path = home.join(".local/state/denial-photo-search/clip-v1.db");
    let db = Db::open(&path)?;
    let (wake, events) = std::sync::mpsc::sync_channel(1);
    let mut power = worker::Power::new();
    let api = Arc::new(Api {
        state: Mutex::new(db.state(power.get(Instant::now(), crate::provider::charging))?),
        path,
        pending: Pending::default(),
        text: Mutex::new((None, Text::default())),
        wake: wake.clone(),
    });
    let bus = zbus::blocking::connection::Builder::session()?
        .serve_at(PATH, Service(api.clone()))?
        .name(NAME)?
        .build()?;
    worker::watch(db, root, power, wake, events, move |state, changed| {
        let expiry = api.expire();
        let mut old = api.state.lock().unwrap();
        if !changed && *old == state {
            return Ok(expiry);
        }
        *old = state;
        drop(old);
        bus.emit_signal(None::<&str>, PATH, NAME, "Changed", &())?;
        Ok(expiry)
    })
}
