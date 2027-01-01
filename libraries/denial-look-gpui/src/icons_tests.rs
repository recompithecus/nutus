use std::path::PathBuf;
use std::sync::Arc;

use denial_look::icons::{IconFamily, is_drawn};
use denial_look::theme::DENIAL;

use super::*;
use crate::fonts::put_in_use;

/// Denial's own drawings that no theme has a word for yet.
const UNNAMED: [Icon; 16] = [
    Icon::Move,
    Icon::PictureInPicture,
    Icon::BellOff,
    Icon::DoNotDisturb,
    Icon::Flash,
    Icon::FlashAuto,
    Icon::FlashOff,
    Icon::Torch,
    Icon::Hdr,
    Icon::Night,
    Icon::Level,
    Icon::Histogram,
    Icon::Raw,
    Icon::Stop,
    Icon::Camera,
    Icon::Aperture,
];

#[test]
fn every_icon_has_a_meaning_the_shared_list_knows() {
    for icon in ALL {
        let known = is_drawn(icon.meaning());
        assert_eq!(known, !UNNAMED.contains(&icon), "{icon:?}");
    }
}

#[test]
fn every_icon_is_listed_once_and_served() {
    for (ix, icon) in ALL.iter().enumerate() {
        assert!(!ALL[ix + 1..].contains(icon), "{icon:?} is twice in ALL");
        assert!(Assets.load(&icon.path()).unwrap().is_some(), "{icon:?}");
    }
}

/// Each is drawn by itself and, for a picture GPUI does not paint, inside
/// another SVG, where it takes its colour.
#[test]
fn every_icon_is_valid_alone_and_inside_another_svg() {
    for icon in ALL {
        let name = icon.name();
        let kebab = |b: u8| b.is_ascii_lowercase() || b == b'-';
        assert!(!name.is_empty() && name.bytes().all(kebab), "{icon:?}: {name}");
        let bytes = Assets.load(&icon.path()).unwrap().unwrap();
        let svg = std::str::from_utf8(&bytes).unwrap();
        assert!(svg.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24""#));
        assert!(svg.ends_with("</svg>"));
        let embedded = icon.in_svg(0.0, 0.0, 24.0, 0xabcdef);
        assert!(embedded.contains("#abcdef") && !embedded.contains("\"black\""), "{icon:?}");
    }
}

/// Two of one drawing mean two things: else one would do.
#[test]
fn icons_drawn_alike_mean_different_things() {
    for (ix, one) in ALL.iter().enumerate() {
        for other in &ALL[ix + 1..] {
            if one.path() == other.path() {
                assert_eq!(one.shapes(), other.shapes());
                assert_ne!(one.meaning(), other.meaning(), "{one:?} and {other:?}");
            }
        }
    }
}

#[test]
fn a_theme_draws_what_it_has_and_denial_the_rest() {
    let folder = Folder(std::env::temp_dir().join(format!("look-gpui-icons-{}", std::process::id())));
    let icons = folder.0.join("icons");
    std::fs::create_dir_all(&icons).unwrap();
    let shape = r#"<svg viewBox="0 0 24 24"><path d="M1 1h2"/></svg>"#;
    for icon in ALL {
        for name in [icon.meaning().to_owned(), format!("{}.on", icon.meaning())] {
            // As many as a family needs are there without this one.
            if icon != Icon::Close {
                std::fs::write(icons.join(format!("{name}.svg")), shape).unwrap();
            }
        }
    }
    // The words only apps outside the shared set draw.
    for name in include_str!("../../denial-look/theme_icons/meanings.json").split('"') {
        if is_drawn(name) && name != "close" {
            std::fs::write(icons.join(format!("{name}.svg")), shape).unwrap();
        }
    }
    let family = Arc::new(IconFamily::read(&folder.0).unwrap());
    let key = family.key;
    // As an app takes a look that brings them.
    put_in_use(&DENIAL, Some(family));
    let path = Icon::Search.themed_path().unwrap();
    let svg = Assets.load(&path).unwrap().unwrap();
    assert!(String::from_utf8_lossy(&svg).contains(r#"stroke-width="2""#));
    assert_ne!(svg, Assets.load(&Icon::Search.path()).unwrap().unwrap());
    assert_ne!(Icon::Add.themed_path(), Icon::New.themed_path());
    assert_ne!(Icon::Pin.themed_path(), Icon::Pinned.themed_path());
    assert_eq!(Icon::Close.themed_path(), None);
    assert_eq!(Icon::Move.themed_path(), None);
    // One of Denial's own stays so, alone and in a part that asks for it.
    const OWN: Icon = Icon::BuiltIn(&Icon::Search);
    assert_eq!((OWN.themed_path(), OWN.path()), (None, Icon::Search.path()));
    let nested = || (built_in_icons(|| ()), Icon::Search.themed_path()).1;
    assert_eq!(built_in_icons(nested), None);
    let panics = std::panic::catch_unwind(|| built_in_icons(|| panic!("on purpose")));
    assert!(panics.is_err());
    assert_eq!(Icon::Search.themed_path().as_deref(), Some(path.as_str()));
    // A frame already built still finds its drawings after the next switch.
    put_in_use(&DENIAL, None);
    assert_eq!(Icon::Search.themed_path(), None);
    assert!(Assets.load(&path).unwrap().is_some());
    let gone = format!("icons/{:016x}/search.svg", key ^ 1);
    assert!(Assets.load(&gone).unwrap().is_none());
    assert!(Assets.load("icons/not-a-key/search.svg").unwrap().is_none());
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
