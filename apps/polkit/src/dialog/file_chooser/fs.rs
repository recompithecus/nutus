//! A folder as the picker lists it: its entries, their kinds, the words for
//! their sizes and times, the order, and which pass a filter. Reading runs
//! off the main thread ([`read_folder`]); the rest is pure.

use std::cmp::Ordering;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use super::request::{Filter, Pattern};

/// What kind of file an entry is, for its glyph and the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileType {
    Image,
    Video,
    Archive,
    Package,
    Script,
    Text,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    File(FileType),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub kind: Kind,
    pub size: u64,
    /// Seconds since the epoch.
    pub modified: i64,
    /// A folder's line under its name ("5 items"), a file's size ("1.7 MB").
    pub detail: String,
    /// When it changed, as people say it ("15:54", "Yesterday").
    pub when: String,
}

impl Entry {
    pub fn is_folder(&self) -> bool {
        self.kind == Kind::Folder
    }

    pub fn hidden(&self) -> bool {
        self.name.starts_with('.')
    }
}

/// What a folder holds, once read.
#[derive(Clone, Debug, PartialEq)]
pub enum Listing {
    Loading,
    Ready(Vec<Entry>),
    /// The folder is there, but this user cannot read it.
    NoAccess,
    /// The folder is not there (any more).
    Gone,
}

/// The order a folder shows its entries in; folders always come first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Name,
    Newest,
    Oldest,
    Largest,
}

impl Order {
    pub const ALL: [Order; 4] = [Order::Name, Order::Newest, Order::Oldest, Order::Largest];

    /// The word the strip shows for it.
    pub fn word(self) -> &'static str {
        match self {
            Order::Name => "Name",
            Order::Newest => "Newest",
            Order::Oldest => "Oldest",
            Order::Largest => "Largest",
        }
    }

    /// Its name in the order panel.
    pub fn label(self) -> &'static str {
        match self {
            Order::Name => "Name",
            Order::Newest => "Newest first",
            Order::Oldest => "Oldest first",
            Order::Largest => "Largest first",
        }
    }

    /// Its name in the store.
    pub fn key(self) -> &'static str {
        match self {
            Order::Name => "name",
            Order::Newest => "newest",
            Order::Oldest => "oldest",
            Order::Largest => "largest",
        }
    }

    pub fn from_key(key: &str) -> Option<Order> {
        Order::ALL.into_iter().find(|order| order.key() == key)
    }
}

/// The clock the words are said against: now, and the local time's offset
/// from UTC in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub now: i64,
    pub offset: i64,
}

impl Clock {
    /// The system's clock and time zone.
    pub fn system() -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64);
        Self {
            now,
            offset: local_offset(now),
        }
    }
}

/// The local time zone's offset from UTC at `at`, from the C library.
fn local_offset(at: i64) -> i64 {
    let time = at as libc::time_t;
    // SAFETY: `tm` is plain data that localtime_r fills; both pointers are
    // valid for the call.
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&time, &mut tm).is_null() {
            0
        } else {
            tm.tm_gmtoff
        }
    }
}

/// Reads the folder `path`: every entry, hidden ones too, unsorted. Blocks;
/// run it off the main thread.
pub fn read_folder(path: &Path, clock: Clock) -> Listing {
    let reader = match std::fs::read_dir(path) {
        Ok(reader) => reader,
        Err(error) => return listing_error(path, &error),
    };
    let entries = reader
        .filter_map(Result::ok)
        .filter_map(|entry| read_entry(&entry.path(), clock))
        .collect();
    Listing::Ready(entries)
}

fn listing_error(path: &Path, error: &io::Error) -> Listing {
    match error.kind() {
        io::ErrorKind::PermissionDenied => Listing::NoAccess,
        _ if path.is_dir() => Listing::NoAccess,
        _ => Listing::Gone,
    }
}

/// One entry at `path`, following a link to what it names; nothing for a
/// broken link or something gone.
pub fn read_entry(path: &Path, clock: Clock) -> Option<Entry> {
    let metadata = std::fs::metadata(path).ok()?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    let modified = metadata.mtime();
    let (kind, size, detail) = if metadata.is_dir() {
        (Kind::Folder, 0, count_words(count_items(path)))
    } else {
        let size = metadata.len();
        (Kind::File(file_type(&name)), size, size_words(size))
    };
    Some(Entry {
        path: path.to_path_buf(),
        name,
        kind,
        size,
        modified,
        detail,
        when: time_words(modified, clock),
    })
}

/// How many entries a folder shows, hidden ones left out; none when it
/// cannot be read.
fn count_items(path: &Path) -> Option<usize> {
    let reader = std::fs::read_dir(path).ok()?;
    Some(
        reader
            .filter_map(Result::ok)
            .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
            .count(),
    )
}

fn count_words(count: Option<usize>) -> String {
    match count {
        None => String::new(),
        Some(0) => "Empty".to_owned(),
        Some(1) => "1 item".to_owned(),
        Some(n) => format!("{n} items"),
    }
}

/// "1.7 MB": decimal units, one decimal under 10.
pub fn size_words(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["bytes", "kB", "MB", "GB", "TB"];
    if bytes == 1 {
        return "1 byte".to_owned();
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} bytes")
    } else if value < 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{} {}", value.round() as u64, UNITS[unit])
    }
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// A time as people say it: today's time ("15:54"), "Yesterday", a date
/// this year ("18 Dec"), a date with its year before that ("13 Dec 2025").
pub fn time_words(at: i64, clock: Clock) -> String {
    let local = at + clock.offset;
    let day = local.div_euclid(86_400);
    let today = (clock.now + clock.offset).div_euclid(86_400);
    if day == today {
        let seconds = local.rem_euclid(86_400);
        return format!("{:02}:{:02}", seconds / 3600, seconds % 3600 / 60);
    }
    if day == today - 1 {
        return "Yesterday".to_owned();
    }
    let (year, month, date) = civil(day);
    let (this_year, _, _) = civil(today);
    let month = MONTHS[(month - 1) as usize];
    if year == this_year {
        format!("{date} {month}")
    } else {
        format!("{date} {month} {year}")
    }
}

/// The year, month (1–12) and day of the month of `days` after 1970-01-01
/// (Howard Hinnant's civil_from_days).
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let date = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, date)
}

/// A file's kind, from its name.
pub fn file_type(name: &str) -> FileType {
    let lower = name.to_lowercase();
    let extension = lower
        .rsplit_once('.')
        .map_or("", |(_, extension)| extension);
    match extension {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" | "avif" | "heic" | "jxl" => {
            FileType::Image
        }
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => FileType::Video,
        "zip" | "tar" | "zst" | "gz" | "xz" | "7z" | "bz2" | "rar" => FileType::Archive,
        "apk" | "appimage" | "deb" | "rpm" | "flatpak" => FileType::Package,
        "sh" | "bash" | "py" => FileType::Script,
        "txt" | "md" | "log" | "json" | "nix" | "toml" | "yaml" | "yml" | "conf" | "cfg"
        | "csv" | "pdf" => FileType::Text,
        _ => FileType::Other,
    }
}

/// A file's MIME type, from its name.
pub fn mime_type(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    let extension = lower
        .rsplit_once('.')
        .map_or("", |(_, extension)| extension);
    match extension {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "avif" => "image/avif",
        "heic" => "image/heic",
        "jxl" => "image/jxl",
        "mp4" | "m4v" => "video/mp4",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "avi" => "video/x-msvideo",
        "mp3" => "audio/mpeg",
        "ogg" | "oga" => "audio/ogg",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "gz" => "application/gzip",
        "json" => "application/json",
        "txt" | "log" | "md" | "nix" | "toml" | "conf" | "cfg" => "text/plain",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        _ => "application/octet-stream",
    }
}

/// Whether `entry` passes `filter`: a folder always does.
pub fn passes(entry: &Entry, filter: Option<&Filter>) -> bool {
    let Some(filter) = filter else {
        return true;
    };
    if entry.is_folder() || filter.patterns.is_empty() {
        return true;
    }
    let mime = mime_type(&entry.name);
    filter.patterns.iter().any(|pattern| match pattern {
        Pattern::Glob(glob) => glob_matches(&glob.to_lowercase(), &entry.name.to_lowercase()),
        Pattern::Mime(wanted) => mime_matches(wanted, mime),
    })
}

/// `*` any run, `?` one character, `[...]` one of a set (`a-z` a range,
/// `[!...]` none of it); case is the caller's.
pub fn glob_matches(glob: &str, name: &str) -> bool {
    fn in_set(set: &[char], c: char) -> bool {
        let (negated, set) = match set.first() {
            Some('!') | Some('^') => (true, &set[1..]),
            _ => (false, set),
        };
        let mut found = false;
        let mut i = 0;
        while i < set.len() {
            if i + 2 < set.len() && set[i + 1] == '-' {
                found |= (set[i]..=set[i + 2]).contains(&c);
                i += 3;
            } else {
                found |= set[i] == c;
                i += 1;
            }
        }
        found != negated
    }
    fn go(glob: &[char], name: &[char]) -> bool {
        match glob.first() {
            None => name.is_empty(),
            Some('*') => (0..=name.len()).any(|skip| go(&glob[1..], &name[skip..])),
            Some('?') => !name.is_empty() && go(&glob[1..], &name[1..]),
            Some('[') => {
                let Some(close) = glob.iter().skip(2).position(|c| *c == ']') else {
                    return name.first() == Some(&'[') && go(&glob[1..], &name[1..]);
                };
                let close = close + 2;
                !name.is_empty()
                    && in_set(&glob[1..close], name[0])
                    && go(&glob[close + 1..], &name[1..])
            }
            Some(c) => name.first() == Some(c) && go(&glob[1..], &name[1..]),
        }
    }
    let glob: Vec<char> = glob.chars().collect();
    let name: Vec<char> = name.chars().collect();
    go(&glob, &name)
}

fn mime_matches(wanted: &str, mime: &str) -> bool {
    match wanted.strip_suffix("/*") {
        Some(group) => mime.split('/').next() == Some(group),
        None => wanted == mime || wanted == "application/octet-stream",
    }
}

/// `entries` in `order`, folders first. Folders under Largest go by name.
pub fn sort(entries: &mut [Entry], order: Order) {
    entries.sort_by(|a, b| {
        b.is_folder().cmp(&a.is_folder()).then_with(|| {
            let order = if a.is_folder() && order == Order::Largest {
                Order::Name
            } else {
                order
            };
            compare(a, b, order)
        })
    });
}

fn compare(a: &Entry, b: &Entry, order: Order) -> Ordering {
    let by_name = || natural(&a.name, &b.name);
    match order {
        Order::Name => by_name(),
        Order::Newest => b.modified.cmp(&a.modified).then_with(by_name),
        Order::Oldest => a.modified.cmp(&b.modified).then_with(by_name),
        Order::Largest => b.size.cmp(&a.size).then_with(by_name),
    }
}

/// Names as people order them: case aside, and "IMG_9" before "IMG_10".
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let number = |chars: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut digits = String::new();
                    while let Some(c) = chars.peek().copied().filter(char::is_ascii_digit) {
                        digits.push(c);
                        chars.next();
                    }
                    digits
                };
                let (x, y) = (number(&mut a), number(&mut b));
                let (x, y) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                let by = x.len().cmp(&y.len()).then_with(|| x.cmp(y));
                if by != Ordering::Equal {
                    return by;
                }
            }
            (Some(x), Some(y)) => {
                let by = x.to_lowercase().cmp(y.to_lowercase());
                if by != Ordering::Equal {
                    return by;
                }
                a.next();
                b.next();
            }
        }
    }
}

/// What a folder shows: its entries without hidden ones unless asked, those
/// that pass the filter, in `order`.
pub fn shown(entries: &[Entry], hidden: bool, filter: Option<&Filter>, order: Order) -> Vec<Entry> {
    let mut shown: Vec<Entry> = entries
        .iter()
        .filter(|entry| hidden || !entry.hidden())
        .filter(|entry| passes(entry, filter))
        .cloned()
        .collect();
    sort(&mut shown, order);
    shown
}

#[cfg(test)]
#[path = "fs_tests.rs"]
mod tests;
