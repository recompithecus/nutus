//! The recent files an editor shows when it opens with no file: a folder's
//! screenshots or recordings, newest first, by the day they were made.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// `$DENIAL_SCREENSHOT_DIR`, else `~/Pictures/Screenshots`.
pub fn dir() -> Option<PathBuf> {
    std::env::var_os("DENIAL_SCREENSHOT_DIR")
        .map(PathBuf::from)
        .filter(|dir| !dir.as_os_str().is_empty())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Pictures/Screenshots")))
}

pub fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
}

/// The images in `dir` with when each was last written, newest first.
pub fn scan(dir: &Path) -> Vec<(PathBuf, SystemTime)> {
    scan_for(dir, is_image)
}

/// The files in `dir` that `wanted` takes, with when each was last
/// written, newest first.
pub fn scan_for(dir: &Path, wanted: fn(&Path) -> bool) -> Vec<(PathBuf, SystemTime)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut shots: Vec<(PathBuf, SystemTime)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| wanted(path) && path.is_file())
        .filter_map(|path| {
            let modified = std::fs::metadata(&path).and_then(|meta| meta.modified()).ok()?;
            Some((path, modified))
        })
        .collect();
    shots.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
    shots
}

/// A row of the grid.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// The day the shots under it were taken.
    Day(String),
    /// Up to a row's worth of shots, as indices.
    Tiles(std::ops::Range<usize>),
}

/// The rows for shots with these day labels, in order: a caption over each
/// day's rows of `per_row`.
pub fn rows(labels: &[String], per_row: usize) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut index = 0;
    while index < labels.len() {
        let end = (index + 1..labels.len()).find(|&next| labels[next] != labels[index]).unwrap_or(labels.len());
        rows.push(Row::Day(labels[index].clone()));
        for start in (index..end).step_by(per_row.max(1)) {
            rows.push(Row::Tiles(start..(start + per_row).min(end)));
        }
        index = end;
    }
    rows
}

const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];

/// "Today", "Yesterday", "21 October", or with the year when it is not this
/// one, for the local date `day` seen on `today` and `yesterday`.
pub fn day_label(day: [u32; 3], today: [u32; 3], yesterday: [u32; 3]) -> String {
    if day == today {
        return "Today".into();
    }
    if day == yesterday {
        return "Yesterday".into();
    }
    let month = MONTHS[(day[1] as usize).clamp(1, 12) - 1];
    if day[0] == today[0] { format!("{} {month}", day[2]) } else { format!("{} {month} {}", day[2], day[0]) }
}

/// The local date of `time`.
pub fn local_date(time: SystemTime) -> [u32; 3] {
    let seconds = time.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_secs()) as libc::time_t;
    // SAFETY: localtime_r fills `tm` from `seconds`.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&seconds, &mut tm) };
    [(tm.tm_year + 1900) as u32, (tm.tm_mon + 1) as u32, tm.tm_mday as u32]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_put_a_caption_over_each_day() {
        let labels: Vec<String> = ["Today", "Today", "Today", "Today", "Yesterday"].map(String::from).to_vec();
        assert_eq!(
            rows(&labels, 3),
            [Row::Day("Today".into()), Row::Tiles(0..3), Row::Tiles(3..4), Row::Day("Yesterday".into()), Row::Tiles(4..5)]
        );
        assert!(rows(&[], 3).is_empty());
    }

    #[test]
    fn days_read_as_people_say_them() {
        let today = [2026, 12, 16];
        let yesterday = [2026, 12, 15];
        assert_eq!(day_label(today, today, yesterday), "Today");
        assert_eq!(day_label(yesterday, today, yesterday), "Yesterday");
        assert_eq!(day_label([2026, 10, 21], today, yesterday), "21 October");
        assert_eq!(day_label([2025, 1, 2], today, yesterday), "2 January 2025");
    }

    #[test]
    fn the_folder_lists_images_newest_first() {
        let dir = std::env::temp_dir().join(format!("markup-shots-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, age) in [("old.png", 300), ("new.png", 10), ("note.txt", 0), ("half.png.partial", 0)] {
            let path = dir.join(name);
            std::fs::write(&path, b"x").unwrap();
            let file = std::fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(SystemTime::now() - std::time::Duration::from_secs(age)).unwrap();
        }
        let names: Vec<String> =
            scan(&dir).into_iter().map(|(path, _)| path.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["new.png", "old.png"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
