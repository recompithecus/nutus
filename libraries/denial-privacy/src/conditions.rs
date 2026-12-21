//! When an automatic check stays away: a low battery that is not charging,
//! or a hot phone. Read from sysfs; the NPU's own busy state is npud's to
//! say (an automatic read fails fast when a game holds it).
//!
//! The thresholds are guesses until measured on asama.

use std::path::{Path, PathBuf};

use crate::report::Skip;

/// Under this battery level, and not charging, the check is skipped.
pub const LOW_BATTERY: u8 = 15;
/// A skin or battery sensor at or over this (m°C) is a hot phone.
pub const HOT_MILLI_C: i64 = 45_000;

/// Where the kernel's power supplies and thermal zones are.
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

    /// Hot: a skin or battery sensor at `HOT_MILLI_C` or over, or a CPU
    /// throttled by its cooling device.
    pub fn hot(&self) -> bool {
        dirs(&self.root.join("class/thermal")).into_iter().any(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            if name.starts_with("thermal_zone") {
                let kind = read(&p.join("type")).unwrap_or_default();
                let watched = kind.contains("skin") || kind.contains("bat");
                watched && read(&p.join("temp")).and_then(|t| t.parse::<i64>().ok()).is_some_and(|t| t >= HOT_MILLI_C)
            } else if name.starts_with("cooling_device") {
                let kind = read(&p.join("type")).unwrap_or_default();
                kind.starts_with("cpufreq") && read(&p.join("cur_state")).and_then(|s| s.parse::<u32>().ok()).is_some_and(|s| s > 0)
            } else {
                false
            }
        })
    }

    /// Why an automatic check should not run now, or none.
    pub fn skip(&self) -> Option<Skip> {
        if let Some((level, charging)) = self.battery()
            && level < LOW_BATTERY
            && !charging
        {
            return Some(Skip::new("battery-low", format!("Battery at {level}%, not charging")));
        }
        self.hot().then(|| Skip::new("hot", "The phone was hot"))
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
    fn hot_is_the_skin_or_a_throttled_cpu_not_a_busy_cpu() {
        let root = tree("hot");
        put(&root, "class/thermal/thermal_zone0/type", "cpu-0-0-0-thermal");
        put(&root, "class/thermal/thermal_zone0/temp", "80000");
        put(&root, "class/thermal/thermal_zone1/type", "skin-msm-thermal");
        put(&root, "class/thermal/thermal_zone1/temp", "37297");
        put(&root, "class/thermal/cooling_device0/type", "devfreq-3d00000.gpu");
        put(&root, "class/thermal/cooling_device0/cur_state", "6");
        put(&root, "class/thermal/cooling_device1/type", "cpufreq-cpu0");
        put(&root, "class/thermal/cooling_device1/cur_state", "0");
        let s = Sysfs { root: root.clone() };
        assert!(!s.hot());
        put(&root, "class/thermal/thermal_zone1/temp", "45000");
        assert!(s.hot());
        assert_eq!(s.skip(), Some(Skip::new("hot", "The phone was hot")));
        put(&root, "class/thermal/thermal_zone1/temp", "30000");
        put(&root, "class/thermal/cooling_device1/cur_state", "3");
        assert!(s.hot());
        assert_eq!(Sysfs { root: root.join("none") }.skip(), None);
        std::fs::remove_dir_all(root).unwrap();
    }
}
