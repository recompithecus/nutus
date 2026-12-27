//! Only background OCR yields to heat. Private checks remain independent.
use crate::timing::{THERMAL_COOL, THERMAL_HOT, THERMAL_SAMPLE};
use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

// The worker and its graph callbacks run on the same thread.
thread_local! {
    static GATE: RefCell<Gate> = RefCell::new(Gate::default());
}

pub fn cool(root: &Path) -> bool {
    GATE.with(|gate| {
        gate.borrow_mut()
            .allow(Instant::now(), || read_sensors(root))
    })
}

#[derive(Default)]
struct Gate {
    last: Option<Instant>,
    since: Option<Instant>,
    paused: bool,
}

impl Gate {
    fn allow(&mut self, now: Instant, read: impl FnOnce() -> Heat) -> bool {
        if let Some(last) = self.last {
            let elapsed = now.duration_since(last);
            if elapsed < THERMAL_SAMPLE {
                return !self.paused;
            }
            // Time waiting for power or foreground work is not a series of samples.
            if elapsed > THERMAL_SAMPLE * 3 {
                self.since = None;
            }
        }
        self.last = Some(now);
        let heat = read();
        if !self.paused && heat.immediate() {
            self.paused = true;
            self.since = None;
        } else if let Some(hold) = if self.paused {
            heat.recovered().then_some(THERMAL_COOL)
        } else {
            (heat.zone >= 85_000).then_some(THERMAL_HOT)
        } {
            if now.duration_since(*self.since.get_or_insert(now)) >= hold {
                self.paused = !self.paused;
                self.since = None;
            }
        } else {
            self.since = None;
        }
        !self.paused
    }
}

// Millidegrees Celsius. Missing sensors contribute nothing to the maxima.
#[derive(Default)]
struct Heat {
    battery: i32,
    skin: i32,
    zone: i32,
}
impl Heat {
    fn immediate(&self) -> bool {
        self.battery >= 40_000 || self.skin >= 42_000
    }
    fn recovered(&self) -> bool {
        self.battery <= 37_000 && self.skin <= 39_000 && self.zone <= 82_000
    }
}
fn entries(path: PathBuf) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
}
fn temperature(p: &Path) -> Option<i32> {
    fs::read_to_string(p.join("temp")).ok()?.trim().parse().ok()
}
fn read_sensors(root: &Path) -> Heat {
    let mut heat = Heat::default();
    for p in entries(root.join("class/power_supply")) {
        if fs::read_to_string(p.join("type")).is_ok_and(|s| s.trim() == "Battery")
            && let Some(t) = temperature(&p)
        {
            heat.battery = heat.battery.max(t.saturating_mul(100));
        }
    }
    for p in entries(root.join("class/thermal")) {
        if !p
            .file_name()
            .is_some_and(|n| n.as_encoded_bytes().starts_with(b"thermal_zone"))
        {
            continue;
        }
        let Some(t) = temperature(&p) else { continue };
        if fs::read_to_string(p.join("type")).is_ok_and(|s| s.contains("skin")) {
            heat.skin = heat.skin.max(t)
        }
        heat.zone = heat.zone.max(t);
    }
    heat
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transient_spikes_do_not_pause_and_recovery_needs_a_margin_and_time() {
        let mut gate = Gate::default();
        let start = Instant::now();
        let mut allow = |s, t| {
            gate.allow(start + THERMAL_SAMPLE * s, || Heat {
                zone: t,
                ..Heat::default()
            })
        };
        assert!(allow(0, 86800));
        assert!(allow(1, 47000));
        for s in 2..7 {
            assert!(allow(s, 85000))
        }
        assert!(!allow(7, 85000));
        assert!(!allow(8, 47000));
        assert!(!allow(9, 83000));
        for s in 10..20 {
            assert!(!allow(s, 82000))
        }
        assert!(allow(20, 82000));
        assert!(allow(21, 87000));
        assert!(allow(80, 87000));
    }
    #[test]
    fn battery_and_skin_pause_immediately_and_missing_sensors_do_not_stall() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let start = Instant::now();
        for (dir, kind, hot) in [
            ("class/power_supply/bat", "Battery", "400"),
            ("class/thermal/thermal_zone0", "skin-msm-thermal", "42000"),
        ] {
            let mut gate = Gate::default();
            let dir = root.join(dir);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("type"), kind).unwrap();
            assert!(gate.allow(start, || read_sensors(root)));
            fs::write(dir.join("temp"), hot).unwrap();
            assert!(!gate.allow(start + THERMAL_SAMPLE, || read_sensors(root)));
            assert!(!gate.allow(start + THERMAL_SAMPLE, || panic!("duplicate sample")));
            fs::write(dir.join("temp"), "unreadable").unwrap();
            for i in 2..12 {
                assert!(!gate.allow(start + THERMAL_SAMPLE * i, || read_sensors(root)))
            }
            assert!(gate.allow(start + THERMAL_SAMPLE * 12, || read_sensors(root)));
        }
    }
}
