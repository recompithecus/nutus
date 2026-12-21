use std::fs;
use std::os::unix::fs::PermissionsExt;

use super::*;

/// The mock's clock: 19 Dec 2026, 16:45 on asama (UTC-7).
const ASAMA: Clock = Clock {
    now: 1_797_723_900,
    offset: -7 * 3600,
};
const DAY: i64 = 86_400;

fn entry(name: &str, kind: Kind, size: u64, modified: i64) -> Entry {
    Entry {
        path: PathBuf::from("/d").join(name),
        name: name.to_owned(),
        kind,
        size,
        modified,
        detail: String::new(),
        when: String::new(),
    }
}

fn file(name: &str, size: u64, modified: i64) -> Entry {
    entry(name, Kind::File(file_type(name)), size, modified)
}

fn names(entries: &[Entry]) -> Vec<&str> {
    entries.iter().map(|entry| entry.name.as_str()).collect()
}

#[test]
fn times_read_as_people_say_them() {
    assert_eq!(time_words(ASAMA.now - 51 * 60, ASAMA), "15:54");
    // 00:30 today, local, is still today.
    let midnight = ASAMA.now - (16 * 3600 + 45 * 60);
    assert_eq!(time_words(midnight + 30 * 60, ASAMA), "00:30");
    assert_eq!(time_words(midnight - 60, ASAMA), "Yesterday");
    assert_eq!(time_words(ASAMA.now - DAY, ASAMA), "Yesterday");
    assert_eq!(time_words(ASAMA.now - 2 * DAY, ASAMA), "17 Dec");
    assert_eq!(time_words(ASAMA.now - 340 * DAY, ASAMA), "13 Jan");
    assert_eq!(time_words(ASAMA.now - 371 * DAY, ASAMA), "13 Dec 2025");
    assert_eq!(time_words(0, Clock { now: 0, offset: 0 }), "00:00");
}

#[test]
fn sizes_read_in_decimal_units() {
    assert_eq!(size_words(0), "0 bytes");
    assert_eq!(size_words(1), "1 byte");
    assert_eq!(size_words(999), "999 bytes");
    assert_eq!(size_words(780_000), "780 kB");
    assert_eq!(size_words(1_100_000), "1.1 MB");
    assert_eq!(size_words(2_210_000_000), "2.2 GB");
}

#[test]
fn folders_come_first_in_every_order() {
    let mut entries = vec![
        file("b.png", 10, 300),
        entry("Zeta", Kind::Folder, 0, 100),
        file("a.png", 30, 200),
        entry("alpha", Kind::Folder, 0, 400),
        file("IMG_10.jpg", 20, 100),
        file("IMG_9.jpg", 20, 100),
    ];
    sort(&mut entries, Order::Name);
    assert_eq!(
        names(&entries),
        ["alpha", "Zeta", "a.png", "b.png", "IMG_9.jpg", "IMG_10.jpg"]
    );
    sort(&mut entries, Order::Newest);
    assert_eq!(
        names(&entries),
        ["alpha", "Zeta", "b.png", "a.png", "IMG_9.jpg", "IMG_10.jpg"]
    );
    sort(&mut entries, Order::Oldest);
    assert_eq!(
        names(&entries),
        ["Zeta", "alpha", "IMG_9.jpg", "IMG_10.jpg", "a.png", "b.png"]
    );
    sort(&mut entries, Order::Largest);
    assert_eq!(
        names(&entries),
        ["alpha", "Zeta", "a.png", "IMG_9.jpg", "IMG_10.jpg", "b.png"]
    );
}

#[test]
fn natural_order_counts_numbers() {
    assert_eq!(natural("IMG_9", "IMG_10"), Ordering::Less);
    assert_eq!(natural("img_010", "IMG_9"), Ordering::Greater);
    assert_eq!(natural("Apple", "apple"), Ordering::Equal);
    assert_eq!(natural("a", "ab"), Ordering::Less);
}

#[test]
fn filters_hide_what_does_not_match() {
    let images = Filter {
        name: "Images".into(),
        patterns: vec![Pattern::Mime("image/*".into())],
    };
    let png = Filter {
        name: "PNG".into(),
        patterns: vec![Pattern::Glob("*.png".into())],
    };
    let mut mimes = Mimes::default();
    mimes.read_globs("50:image/jpeg:*.jpg\n50:image/png:*.png\n50:video/mp4:*.mp4\n");
    let mimes = Some(&mimes);
    let folder = entry("Camera", Kind::Folder, 0, 0);
    // MIME types come from the database, whatever the name's case.
    assert!(passes(&file("A.JPG", 1, 0), Some(&images), mimes));
    assert!(!passes(&file("clip.mp4", 1, 0), Some(&images), mimes));
    // Before the database is read, a MIME type matches nothing.
    assert!(!passes(&file("a.jpg", 1, 0), Some(&images), None));
    // Globs are the portal's: case-sensitive.
    assert!(passes(&file("shot.png", 1, 0), Some(&png), mimes));
    assert!(!passes(&file("Shot.PNG", 1, 0), Some(&png), mimes));
    assert!(!passes(&file("shot.jpg", 1, 0), Some(&png), mimes));
    assert!(passes(&folder, Some(&png), mimes));
    assert!(passes(&file("x", 1, 0), None, mimes));
}

#[test]
fn hidden_entries_show_only_when_asked() {
    let entries = vec![file(".bashrc", 1, 0), file("notes.txt", 1, 0)];
    assert_eq!(
        names(&shown(&entries, false, None, None, Order::Name)),
        ["notes.txt"]
    );
    assert_eq!(
        names(&shown(&entries, true, None, None, Order::Name)),
        [".bashrc", "notes.txt"]
    );
}

#[test]
fn a_folder_reads_its_entries_and_says_what_it_cannot() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path();
    fs::create_dir(path.join("Camera")).unwrap();
    fs::write(path.join("Camera/a.jpg"), b"x").unwrap();
    fs::write(path.join("Camera/.hidden"), b"x").unwrap();
    fs::create_dir(path.join("Empty")).unwrap();
    fs::write(path.join("notes.txt"), vec![0; 1500]).unwrap();
    std::os::unix::fs::symlink(path.join("missing"), path.join("broken")).unwrap();
    let Listing::Ready(entries) = read_folder(path, ASAMA) else {
        panic!("a readable folder");
    };
    let entries = shown(&entries, false, None, None, Order::Name);
    assert_eq!(names(&entries), ["Camera", "Empty", "notes.txt"]);
    assert_eq!(entries[0].detail, "1 item");
    assert_eq!(entries[1].detail, "Empty");
    assert_eq!(entries[2].detail, "1.5 kB");
    assert_eq!(entries[2].kind, Kind::File(FileType::Text));
    assert_eq!(read_folder(&path.join("missing"), ASAMA), Listing::Gone);
    let locked = path.join("locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    // Root reads every folder; the test means something only for a user.
    // SAFETY: geteuid has no preconditions.
    if unsafe { libc::geteuid() } != 0 {
        assert_eq!(read_folder(&locked, ASAMA), Listing::NoAccess);
    }
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn orders_have_keys_that_round_trip() {
    for order in Order::ALL {
        assert_eq!(Order::from_key(order.key()), Some(order));
    }
    assert_eq!(Order::from_key("size"), None);
}
