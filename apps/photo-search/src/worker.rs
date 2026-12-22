pub const IDLE: std::time::Duration = std::time::Duration::from_secs(30);
use crate::{
    provider::{Background, charging, enabled},
    store::{Data, Db, Result},
};
use denial_ocr::priority;
use notify::{EventKind, RecursiveMode, Watcher};
use std::{
    path::PathBuf,
    sync::mpsc,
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
    let Some(ocr) = choose(
        clip.is_some(),
        words.is_some(),
        power,
        priority::available(),
    ) else {
        return Ok(Duration::from_secs(2));
    };
    if !enabled() {
        return Ok(Duration::from_secs(5));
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
            Ok(Duration::from_millis(40))
        }
        Err("invalid") => {
            db.save(&f, Data::Bad)?;
            Ok(Duration::from_millis(40))
        }
        Err("busy") => Ok(Duration::from_secs(1)),
        Err(_) => Ok(Duration::from_secs(5)),
    }
}
pub fn watch(
    mut db: Db,
    root: PathBuf,
    publish: impl Fn(crate::store::State, bool) -> Result<()>,
) -> Result<()> {
    let (tx, rx) = mpsc::sync_channel(1);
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
            let _ = tx.try_send(());
        }
    })?;
    watcher.watch(root.parent().unwrap(), RecursiveMode::NonRecursive)?;
    let mut models = Background::default();
    let mut last = Instant::now();
    let mut scan = true;
    let mut refresh = last;
    let mut watched = false;
    loop {
        let mut changed = false;
        if scan || refresh.elapsed() >= Duration::from_secs(60) {
            if !root.is_dir() {
                watched = false
            } else if !watched && root.canonicalize().ok().as_ref() == Some(&root) {
                watched = watcher.watch(&root, RecursiveMode::Recursive).is_ok()
            }
            changed = db.reconcile(&root)?;
            refresh = Instant::now();
        }
        let power = charging();
        let state = db.state(power)?;
        publish(state, changed)?;
        if last.elapsed() >= IDLE {
            models = Background::default()
        }
        let wait = step(&db, &mut models, power)?;
        if wait < Duration::from_secs(1) {
            last = Instant::now()
        }
        scan = rx.recv_timeout(wait).is_ok();
        if scan {
            std::thread::sleep(Duration::from_millis(75));
            let _ = rx.try_recv();
        }
    }
}
