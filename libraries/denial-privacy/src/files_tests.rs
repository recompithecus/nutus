use super::*;
use crate::report::BoxPx;
use crate::settings::Detail;

fn place(name: &str) -> (std::path::PathBuf, Store) {
    let dir = std::env::temp_dir().join(format!("denial-privacy-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = Store { dir: dir.join("state/originals") };
    (dir, store)
}

/// A 40 × 20 picture where every pixel differs from its neighbours.
fn picture(path: &Path) -> Vec<u8> {
    let img = RgbaImage::from_fn(40, 20, |x, y| image::Rgba([(x * 6) as u8, (y * 12) as u8, ((x + y) % 2 * 255) as u8, 255]));
    let bytes = encode(&img, path).unwrap();
    std::fs::write(path, &bytes).unwrap();
    bytes
}

fn finds() -> Vec<Find> {
    vec![Find { kind: Detail::Email, label: "Email".into(), boxes: vec![BoxPx { x: 2.0, y: 2.0, w: 12.0, h: 9.0 }] }]
}

fn job<'a>(path: &'a Path, finds: &'a [Find], keep: bool) -> HideJob<'a> {
    HideJob { path, finds, px_per_lp: 1.0, keep_original: keep, context: Context::Screenshot, read_by: None, read_ms: None }
}

#[test]
fn hide_replaces_the_file_and_restore_puts_it_back() {
    let (dir, store) = place("round");
    let path = dir.join("Screenshot.png");
    let before = picture(&path);
    let f = finds();
    let r = hide_file(&job(&path, &f, true), Some(&store)).unwrap();
    assert_eq!(r.status, Status::Hidden);
    assert_eq!(r.count, 1);
    let after = std::fs::read(&path).unwrap();
    assert_ne!(after, before);
    assert_eq!(r.sha256.as_deref(), Some(originals::sha256_hex(&after).as_str()));
    assert!(!originals::partial(&path).exists());
    // The pixels are Markup's: hide_boxes over the original.
    let want = pixels::hide_boxes(&decode(&before, &path).unwrap(), &all_boxes(&f), 1.0);
    assert_eq!(decode(&after, &path).unwrap(), want);
    let kept = r.original.unwrap();
    assert_eq!(std::fs::read(&kept.path).unwrap(), before, "the original's own bytes are kept");
    assert!(kept_for(&path, Some(&store)).is_some());

    let back = restore_file(&path, Context::Screenshot, Some(&store)).unwrap();
    assert_eq!((back.status, back.count), (Status::Restored, 1));
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert!(!Path::new(&kept.path).exists(), "the kept copy goes once used");
    let again = restore_file(&path, Context::Screenshot, Some(&store)).unwrap();
    assert_eq!(again.status, Status::NoOriginal);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn nothing_to_hide_or_no_keep_leaves_no_original() {
    let (dir, store) = place("plain");
    let path = dir.join("a.png");
    let before = picture(&path);
    let r = hide_file(&job(&path, &[], true), Some(&store)).unwrap();
    assert_eq!(r.status, Status::Nothing);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let f = finds();
    let r = hide_file(&job(&path, &f, false), Some(&store)).unwrap();
    assert_eq!(r.status, Status::Hidden);
    assert!(r.original.is_none());
    assert!(!store.dir.exists() || std::fs::read_dir(&store.dir).unwrap().next().is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_file_changed_after_hide_has_no_original_and_errors_are_file_errors() {
    let (dir, store) = place("changed");
    let path = dir.join("b.png");
    picture(&path);
    let f = finds();
    hide_file(&job(&path, &f, true), Some(&store)).unwrap();
    picture(&path); // edited since
    assert_eq!(restore_file(&path, Context::Markup, Some(&store)).unwrap().status, Status::NoOriginal);
    assert!(hide_file(&job(&dir.join("none.png"), &f, true), Some(&store)).is_err());
    std::fs::write(dir.join("bad.png"), b"not an image").unwrap();
    assert!(hide_file(&job(&dir.join("bad.png"), &f, true), Some(&store)).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_jpeg_stays_a_jpeg() {
    let (dir, store) = place("jpeg");
    let path = dir.join("c.jpg");
    picture(&path);
    let f = finds();
    hide_file(&job(&path, &f, false), Some(&store)).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[..2], &[0xFF, 0xD8]);
    std::fs::remove_dir_all(dir).unwrap();
}
