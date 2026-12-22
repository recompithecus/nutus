//! When an automatic check stays away: a low battery that is not charging.
//! Read from sysfs. The NPU's own busy state is npud's to say: an automatic
//! read fails fast when a game holds it. A hot phone is checked all the
//! same (Simon, 2026-12-21).
//!
//! The threshold is a guess until measured on asama.

use std::path::{Path, PathBuf};

use crate::report::Skip;

/// Under this battery level, and not charging, the check is skipped.
pub const LOW_BATTERY: u8 = 15;

/// Where the kernel's power supplies are.
pub struct Sysfs {
    pub root: PathBuf,
}

impl Default for Sysfs {
    fn default() -> Self {
        Self { root: "/sys".into() }
    }
}

fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn dirs(path: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(path).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    v.sort();
    v
}

impl Sysfs {
    /// The first battery's level and whether it charges (Charging or Full).
    pub fn battery(&self) -> Option<(u8, bool)> {
        dirs(&self.root.join("class/power_supply")).into_iter().find_map(|p| {
            (read(&p.join("type"))? == "Battery").then_some(())?;
            let level: u8 = read(&p.join("capacity"))?.parse().ok()?;
            let status = read(&p.join("status")).unwrap_or_default();
            Some((level, status == "Charging" || status == "Full"))
        })
    }

    /// Why an automatic check should not run now, or none.
    pub fn skip(&self) -> Option<Skip> {
        let (level, charging) = self.battery()?;
        (level < LOW_BATTERY && !charging).then(|| Skip::new("battery-low", format!("Battery at {level}%, not charging")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("denial-privacy-sys-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    fn put(root: &Path, rel: &str, value: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, format!("{value}\n")).unwrap();
    }

    #[test]
    fn a_low_battery_that_charges_is_no_skip() {
        let root = tree("bat");
        put(&root, "class/power_supply/usb/type", "USB");
        put(&root, "class/power_supply/bat/type", "Battery");
        put(&root, "class/power_supply/bat/capacity", "12");
        put(&root, "class/power_supply/bat/status", "Not charging");
        let s = Sysfs { root: root.clone() };
        assert_eq!(s.battery(), Some((12, false)));
        assert_eq!(s.skip(), Some(Skip::new("battery-low", "Battery at 12%, not charging")));
        put(&root, "class/power_supply/bat/status", "Charging");
        assert_eq!(s.skip(), None);
        put(&root, "class/power_supply/bat/status", "Discharging");
        put(&root, "class/power_supply/bat/capacity", "15");
        assert_eq!(s.skip(), None, "15% is not under 15%");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_hot_phone_is_checked_all_the_same() {
        let root = tree("hot");
        put(&root, "class/power_supply/bat/type", "Battery");
        put(&root, "class/power_supply/bat/capacity", "80");
        put(&root, "class/power_supply/bat/status", "Discharging");
        put(&root, "class/thermal/thermal_zone0/type", "skin-msm-thermal");
        put(&root, "class/thermal/thermal_zone0/temp", "52000");
        put(&root, "class/thermal/cooling_device0/type", "cpufreq-cpu0");
        put(&root, "class/thermal/cooling_device0/cur_state", "5");
        assert_eq!(Sysfs { root: root.clone() }.skip(), None);
        assert_eq!(Sysfs { root: root.join("none") }.skip(), None);
        std::fs::remove_dir_all(root).unwrap();
    }
}
