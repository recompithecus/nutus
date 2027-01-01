use crate::{
    provider::{Background, charging, enabled, ocr_allowed},
    store::{Data, Db, Result},
    timing,
};
use denial_ocr::priority;
use notify::{EventKind, RecursiveMode, Watcher};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

pub fn choose(clip: bool, ocr: bool, power: bool, available: bool) -> Option<bool> {
    if !available {
        None
    } else if clip {
        Some(false)
    } else if power && ocr {
        Some(true)
    } else {
        None
    }
}
fn step(db: &Db, models: &mut Background, power: bool) -> Result<Duration> {
    let clip = db.next(false)?;
    let words = if power && clip.is_none() {
        db.next(true)?
    } else {
        None
    };
    if clip.is_none() && words.is_none() {
        return Ok(timing::RESCAN);
    }
    let Some(ocr) = choose(
        clip.is_some(),
        words.is_some(),
        power,
        priority::available(),
    ) else {
        return Ok(timing::POLL);
    };
    if !enabled() {
        return Ok(timing::BACKOFF);
    }
    if ocr && !ocr_allowed() {
        return Ok(timing::THERMAL_SAMPLE);
    }
    let f = clip.or(words).unwrap();
    let data = match f.decode() {
        None => Ok(Data::Bad),
        Some(img) if ocr => models.words(&img).map(Data::Words),
        Some(img) => models.image(&img).map(Data::Vector),
    };
    match data {
        Ok(d) => {
            db.save(&f, d)?;
            Ok(timing::NEXT_FILE)
        }
        Err("invalid") => {
            db.save(&f, Data::Bad)?;
            Ok(timing::NEXT_FILE)
        }
        Err("busy") => Ok(timing::RETRY_BUSY),
        Err(_) => Ok(timing::BACKOFF),
    }
}
pub fn watch(
    mut db: Db,
    root: PathBuf,
    mut power: Power,
    wake: std::sync::mpsc::SyncSender<()>,
    events: std::sync::mpsc::Receiver<()>,
    publish: impl Fn(crate::store::State, bool) -> Result<Duration>,
) -> Result<()> {
    let dirty = Arc::new(AtomicBool::new(false));
    let changed_files = dirty.clone();
    let monitored = root.clone();
    let mut watcher = notify::recommended_watcher(move |e: notify::Result<notify::Event>| {
        if e.as_ref().is_ok_and(|ev| {
            !ev.paths.is_empty() && !ev.paths.iter().any(|p| p.starts_with(&monitored))
        }) {
            return;
        }
        if !matches!(
            e,
            Ok(notify::Event {
                kind: EventKind::Access(_),
                ..
            })
        ) {
            changed_files.store(true, Ordering::Release);
            let _ = wake.try_send(());
        }
    })?;
    watcher.watch(root.parent().unwrap(), RecursiveMode::NonRecursive)?;
    let mut models = Background::default();
    let mut last: Option<Instant> = None;
    let mut scan = true;
    let mut refresh = Instant::now();
    let mut watched = false;
    loop {
        let mut changed = false;
        if scan || refresh.elapsed() >= timing::RESCAN {
            if !root.is_dir() {
                watched = false
            } else if !watched && root.canonicalize().ok().as_ref() == Some(&root) {
                watched = watcher.watch(&root, RecursiveMode::Recursive).is_ok()
            }
            changed = db.reconcile(&root)?;
            refresh = Instant::now();
        }
        let powered = power.get(Instant::now(), charging);
        let expiry = publish(db.state(powered)?, changed)?;
        if last.is_some_and(|at| at.elapsed() >= timing::MODEL_IDLE) {
            models = Background::default();
            last = None;
        }
        let mut wait = step(&db, &mut models, powered)?;
        if wait == timing::NEXT_FILE {
            last = Some(Instant::now());
        }
        if let Some(at) = last {
            wait = wait.min(timing::MODEL_IDLE.saturating_sub(at.elapsed()));
        }
        wait = wait
            .min(expiry)
            .min(timing::RESCAN.saturating_sub(refresh.elapsed()))
            .min(power.remaining());
        let _ = events.recv_timeout(wait);
        scan = dirty.load(Ordering::Acquire);
        if scan {
            std::thread::sleep(timing::WATCH_DEBOUNCE);
            dirty.store(false, Ordering::Release);
        }
    }
}

// Only a powered worker needs to recheck between files. File events and
// model unload deadlines still wake the worker while it waits for power.
pub struct Power {
    unplugged: Option<Instant>,
}
impl Power {
    pub fn new() -> Self {
        Self { unplugged: None }
    }
    pub fn get(&mut self, now: Instant, read: impl FnOnce() -> bool) -> bool {
        if self
            .unplugged
            .is_some_and(|at| now.duration_since(at) < timing::POWER_RECHECK)
        {
            return false;
        }
        let online = read();
        self.unplugged = (!online).then_some(now);
        online
    }
    fn remaining(&self) -> Duration {
        self.unplugged.map_or(Duration::MAX, |at| {
            timing::POWER_RECHECK.saturating_sub(at.elapsed())
        })
    }
}

#[test]
fn unplugged_wakeups_do_not_poll_for_power() {
    let now = Instant::now();
    let mut power = Power::new();
    assert!(!power.get(now, || false));
    for s in 1..60 {
        assert!(!power.get(now + Duration::from_secs(s), || panic!("early power read")))
    }
    assert!(power.get(now + timing::POWER_RECHECK, || true));
}
