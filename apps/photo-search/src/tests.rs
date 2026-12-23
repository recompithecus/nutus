use super::{
    bus::Pending,
    clip, provider,
    rank::{self, Scores},
    store::{Data, Db},
    worker::choose,
};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    sync::atomic::Ordering,
};
use tempfile::tempdir;
#[test]
fn priority_and_power() {
    for charged in [true, false] {
        assert_eq!(choose(true, true, charged, false), None);
        assert_eq!(choose(true, true, charged, true), Some(false));
        assert_eq!(choose(false, true, charged, true), charged.then_some(true));
    }
}
#[test]
fn cancellation_is_sender_scoped() {
    let pending = Pending::default();
    let first = pending.replace("a");
    let other = pending.replace("b");
    let second = pending.replace("a");
    assert!(first.load(Ordering::Acquire));
    assert!(!other.load(Ordering::Acquire));
    pending.cancel("a");
    assert!(second.load(Ordering::Acquire));
    assert!(!other.load(Ordering::Acquire))
}
#[test]
fn remote_only_and_unknown_models_are_unavailable() {
    let t = tempdir().unwrap();
    for (id, model, allowed) in [
        ("remote", provider::MODEL, false),
        ("phone-npu", "other", false),
        ("phone-npu", provider::MODEL, true),
    ] {
        let r=denial_ai_providers::Registry::parse(&format!("version=1\n[[provider]]\nid='remote'\nkind='openai-compatible'\nbase_url='https://example.org/v1'\n[capability.photo-search]\nroutes=[{{provider='{id}',model='{model}'}}]"),t.path().into()).unwrap();
        assert_eq!(provider::route(&r), allowed);
    }
}
#[test]
fn literal_tokens() {
    assert_eq!(
        rank::literal(&["date", "invo"], "Invoice: DATE"),
        Some((true, "Invoice"))
    );
    assert_eq!(
        rank::literal(&["date", "invo"], "Date Invoice INVO"),
        Some((false, "INVO"))
    );
    assert_eq!(rank::literal(&["d"], "date"), None);
    assert_eq!(rank::literal(&["dat", "invo"], "date invoice"), None)
}
#[test]
fn gate_keeps_clear_outliers_but_not_weak_neighbors() {
    let mut s = Scores::default();
    for _ in 0..100 {
        s.add(0.25)
    }
    assert!(s.floor().is_infinite());
    s.add(0.27);
    assert_eq!(s.floor(), 0.23);
    s.add(0.4);
    assert!(s.floor() > 0.34)
}
#[test]
fn hidden_moves_edits_and_stale_results() {
    let t = tempdir().unwrap();
    let root = t.path().join("Pictures");
    fs::create_dir_all(root.join(".hidden")).unwrap();
    let p = root.join("first.png");
    fs::write(&p, b"a").unwrap();
    fs::write(root.join(".hidden/hidden.png"), b"a").unwrap();
    symlink(&p, root.join("link.png")).unwrap();
    let db = t.path().join("private/clip.db");
    let mut index = Db::open(&db).unwrap();
    assert_eq!(
        fs::metadata(&db).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(db.parent().unwrap())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
    index.reconcile(&root).unwrap();
    assert_eq!(index.state(false).unwrap(), (0, 1, 1, false));
    let f = index.next(false).unwrap().unwrap();
    assert!(index.save(&f, Data::Words("Date INVOICE".into())).unwrap());
    let query = || rank::query(&db, "date,invo", 9, false, || Err("busy"), || false).unwrap();
    assert_eq!(query().1[0].3, "INVOICE");
    fs::write(&p, b"changed").unwrap();
    assert!(query().1.is_empty());
    assert!(!index.save(&f, Data::Vector(vec![1.; 512])).unwrap());
    fs::rename(p, root.join(".hidden/moved.png")).unwrap();
    index.reconcile(&root).unwrap();
    assert_eq!(index.state(true).unwrap(), (0, 0, 0, true))
}
#[test]
fn similar_excludes_self_and_search_honors_limit() {
    let t = tempdir().unwrap();
    let db = t.path().join("private/clip.db");
    let mut index = Db::open(&db).unwrap();
    for name in ["a.png", "b.png", "c.png"] {
        fs::write(t.path().join(name), b"x").unwrap()
    }
    index.reconcile(t.path()).unwrap();
    let mut v = vec![0.; 512];
    v[1] = 1.;
    while let Some(f) = index.next(false).unwrap() {
        index.save(&f, Data::Vector(v.clone())).unwrap();
    }
    let src = t.path().join("a.png");
    let hits = rank::query(
        &db,
        src.to_str().unwrap(),
        9,
        true,
        || unreachable!(),
        || false,
    )
    .unwrap()
    .1;
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().all(|h| h.0 != src.to_str().unwrap()));
    assert_eq!(
        rank::query(&db, "query", 1, false, || Ok(v), || false)
            .unwrap()
            .1
            .len(),
        1
    );
}
#[test]
fn rgb_and_crop() {
    let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        300,
        224,
        image::Rgb([255, 0, 0]),
    ));
    let p = clip::pixels(&img).unwrap();
    assert_eq!(p.len(), 224 * 224 * 3);
    assert!((p[0] - 1.9303361).abs() < 0.0001);
    assert!(p[224 * 224] < 0.)
}
#[test]
fn real_bpe_when_assets_are_present() {
    let Some(root) = std::env::var_os("PHOTO_TEST_TOKENIZER") else {
        return;
    };
    let t = clip::Tokenizer::load(std::path::Path::new(&root)).unwrap();
    let v = t.encode("a photo of a cat").unwrap();
    assert_eq!(&v[..7], &[49406., 320., 1125., 539., 320., 2368., 49407.]);
    assert_eq!(v.len(), 77);
}
#[test]
fn weak_matches_are_bounded_and_never_mixed() {
    let t = tempdir().unwrap();
    let db = t.path().join("private/index");
    let mut index = Db::open(&db).unwrap();
    for i in 0..10 {
        fs::write(t.path().join(format!("{i}.png")), b"x").unwrap()
    }
    index.reconcile(t.path()).unwrap();
    let mut i = 0;
    while let Some(f) = index.next(false).unwrap() {
        let mut v = vec![0.; 512];
        v[i] = 1.;
        i += 1;
        index.save(&f, Data::Vector(v)).unwrap();
    }
    let weak = |limit| {
        rank::query(
            &db,
            "calendar",
            limit,
            false,
            || Ok(vec![0.1; 512]),
            || false,
        )
        .unwrap()
        .1
    };
    assert_eq!(weak(50).len(), 6);
    assert_eq!(weak(2).len(), 2);
    assert!(weak(50).iter().all(|h| h.2 == "closest"));
    let f = index.next(true).unwrap().unwrap();
    let similar = rank::query(&db, &f.path, 50, true, || unreachable!(), || false)
        .unwrap()
        .1;
    assert_eq!(similar.len(), 6);
    assert!(similar.iter().all(|h| h.2 == "closest" && h.0 != f.path));
    index.save(&f, Data::Words("Calendar".into())).unwrap();
    assert_eq!(weak(50).len(), 1);
    assert_eq!(weak(50)[0].2, "text");
}
