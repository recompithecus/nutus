//! Recent: the files `recently-used.xbel` names (GTK writes it, and so do
//! the portals' pickers), newest first, those still there.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::fs::{Clock, Entry, Listing, read_entry, time_words};

/// One file the list names, and when it was last used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Used {
    pub path: PathBuf,
    /// Seconds since the epoch.
    pub at: i64,
}

/// The local files `xbel` names, newest first, each once.
pub fn parse(xbel: &str) -> Vec<Used> {
    let mut used: Vec<Used> = xbel
        .split("<bookmark ")
        .skip(1)
        .filter_map(|tag| {
            // Every attribute after a space, the first one too.
            let tag = format!(" {}", &tag[..tag.find('>')?]);
            let path = unescape_uri(attribute(&tag, "href")?.strip_prefix("file://")?)?;
            let at = ["modified", "visited", "added"]
                .iter()
                .find_map(|name| attribute(&tag, name).and_then(|stamp| seconds(&stamp)))?;
            Some(Used {
                path: PathBuf::from(path),
                at,
            })
        })
        .filter(|used| used.path.is_absolute())
        .collect();
    used.sort_by_key(|used| std::cmp::Reverse(used.at));
    let mut seen = HashSet::new();
    used.retain(|used| seen.insert(used.path.clone()));
    used
}

/// `name="value"` in a tag, its XML escapes decoded.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    let rest = &tag[start..];
    let value = &rest[..rest.find('"')?];
    Some(
        value
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&"),
    )
}

/// A URI's path with its `%XX` escapes decoded; nothing when not UTF-8.
fn unescape_uri(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// "2026-12-20T01:44:39.659425Z" as seconds since the epoch (UTC).
pub fn seconds(stamp: &str) -> Option<i64> {
    let number = |range: std::ops::Range<usize>| stamp.get(range)?.parse::<i64>().ok();
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    let valid = stamp.as_bytes().get(4) == Some(&b'-')
        && stamp.as_bytes().get(10) == Some(&b'T')
        && (1..=12).contains(&month)
        && (1..=31).contains(&day);
    valid.then(|| days(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second)
}

/// Days from 1970-01-01 to a date (Howard Hinnant's days_from_civil).
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `$XDG_DATA_HOME/recently-used.xbel`, else under `~/.local/share`.
pub fn xbel_path() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".local/share")))
        .map(|dir| dir.join("recently-used.xbel"))
}

/// Recent as a folder's listing: the files still there, each said as when
/// it was used. Blocks; run it off the main thread.
pub fn read(clock: Clock) -> Listing {
    let text = xbel_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    let entries: Vec<Entry> = parse(&text)
        .into_iter()
        .filter_map(|used| {
            let mut entry = read_entry(&used.path, clock)?;
            if entry.is_folder() {
                return None;
            }
            entry.modified = used.at;
            entry.when = time_words(used.at, clock);
            Some(entry)
        })
        .collect();
    Listing::Ready(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    const XBEL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<xbel version="1.0">
  <bookmark href="file:///home/simon/Pictures/Screenshots/Screenshot-1797257574-136.png" added="2026-12-14T14:13:06.440342Z" modified="2026-12-20T01:44:39.659425Z" visited="2026-12-14T14:13:06.440343Z">
    <info/>
  </bookmark>
  <bookmark href="file:///home/simon/My%20Files/a&amp;b.txt" added="2026-12-15T03:51:27Z" modified="2026-12-15T03:51:27Z">
  </bookmark>
  <bookmark href="sftp://host/share/x" modified="2026-12-19T00:00:00Z"></bookmark>
  <bookmark href="file:///home/simon/Pictures/Screenshots/Screenshot-1797257574-136.png" modified="2026-12-01T00:00:00Z"></bookmark>
</xbel>"#;

    #[test]
    fn recent_is_the_local_files_newest_first_each_once() {
        let used = parse(XBEL);
        let paths: Vec<_> = used
            .iter()
            .map(|used| used.path.to_str().unwrap())
            .collect();
        assert_eq!(
            paths,
            [
                "/home/simon/Pictures/Screenshots/Screenshot-1797257574-136.png",
                "/home/simon/My Files/a&b.txt"
            ]
        );
        assert_eq!(used[0].at, seconds("2026-12-20T01:44:39Z").unwrap());
    }

    #[test]
    fn stamps_read_as_utc_seconds() {
        assert_eq!(seconds("1970-01-01T00:00:00Z"), Some(0));
        // The mock's clock: 19 Dec 2026, 23:45 UTC.
        assert_eq!(seconds("2026-12-19T23:45:00.5Z"), Some(1_797_723_900));
        assert_eq!(seconds("2026-02-29T00:00:00Z").map(|s| s % 86_400), Some(0));
        assert_eq!(seconds("not a time"), None);
        assert_eq!(seconds("2026-13-01T00:00:00Z"), None);
    }
}
