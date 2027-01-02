//! Themes that hid what is picked while a finger or a pointer was on it, each
//! read from its file. Every state of an option is compared, as it is painted,
//! with the other one at rest.

use std::fs;

use denial_look::{Look, READS, TOLD, contrast, inks_apart, lerp_rgb};
use denial_look_gpui::parts::Choice;
use denial_look_gpui::{hover_fill, pressed_fill, veil_fill};
use gpui::Hsla;

const THEMES: [(&str, &str); 8] = [
    ("translucent-track", include_str!("themes/translucent-track.json")),
    ("held-clear", include_str!("themes/held-clear.json")),
    ("held-equal", include_str!("themes/held-equal.json")),
    ("held-choice", include_str!("themes/held-choice.json")),
    ("held-reveal", include_str!("themes/held-reveal.json")),
    ("same-choice", include_str!("themes/same-choice.json")),
    ("coal-apps", include_str!("themes/coal-apps.json")),
    ("calls-flat", include_str!("themes/calls-flat.json")),
];

fn painted(over: Hsla, under: u32) -> u32 {
    let rgb = over.to_rgb();
    let channel = |value: f32| (value * 255.0).round() as u32;
    let rgb = (channel(rgb.r) << 16) | (channel(rgb.g) << 8) | channel(rgb.b);
    lerp_rgb(under, rgb, over.a)
}

/// What is wrong with one that is held as `held`, beside the other at `rest`,
/// each a fill and an ink.
fn wrong(what: &str, under: u32, held: [Hsla; 2], rest: [Hsla; 2]) -> Option<String> {
    let [held, rest] = [held, rest].map(|[fill, ink]| {
        let fill = painted(fill, under);
        (fill, painted(ink, fill))
    });
    let (apart, reads) = (contrast(held.0, rest.0), contrast(held.1, held.0));
    let told = apart >= TOLD || inks_apart(held.1, rest.1);
    (!told || reads < READS).then(|| {
        format!("{what} on {under:06X}: {apart:.3}:1 from the other, its text {reads:.3}:1")
    })
}

#[test]
fn what_is_picked_shows_whichever_option_is_held() {
    let root = std::env::temp_dir().join(format!("denial-held-{}", std::process::id()));
    fs::create_dir_all(root.join("data/denial/themes")).unwrap();
    fs::create_dir_all(root.join("run/denial")).unwrap();
    // SAFETY: the file's one test sets these before it reads a look.
    unsafe {
        std::env::set_var("XDG_DATA_HOME", root.join("data"));
        std::env::set_var("XDG_DATA_DIRS", "/nowhere");
        std::env::set_var("XDG_RUNTIME_DIR", root.join("run"));
    }
    let mut faults = Vec::new();
    for (id, theme) in THEMES {
        fs::write(root.join(format!("data/denial/themes/{id}.json")), theme).unwrap();
        for scheme in ["preferDark", "preferLight"] {
            let settings = format!(
                r#"{{"appearance": {{"theme": "{id}", "colorSchemePreference": "{scheme}", "accentSource": "theme"}}}}"#
            );
            fs::write(root.join("run/denial/settings.json"), settings).unwrap();
            let look = &Look::load();
            assert_eq!(look.theme.id, id);
            let palette = &look.palette;
            for (state, own) in [
                ("pressed", pressed_fill(look)),
                ("hovered", hover_fill(look)),
                ("in a panel", veil_fill(look)),
            ] {
                let option = Choice::of(look);
                let rest = |on: bool| {
                    let t = f32::from(u8::from(on));
                    [option.fill(t), option.ink(t)]
                };
                for under in [palette.raised, palette.panel, palette.canvas] {
                    for on in [true, false] {
                        let [_, ink] = rest(on);
                        let what = format!("{id} {scheme}, an option, picked {on}, {state}");
                        let held = [option.lit(on, own), ink];
                        faults.extend(wrong(&what, under, held, rest(!on)));
                    }
                    let segment = Choice::in_track(look);
                    let track = painted(segment.fill(0.0), under);
                    let held = [segment.lit_in_track(own), segment.ink(0.0)];
                    let picked = [segment.picked, segment.ink(1.0)];
                    let what = format!("{id} {scheme}, a segment, {state}");
                    faults.extend(wrong(&what, track, held, picked));
                }
            }
        }
    }
    let _ = fs::remove_dir_all(&root);
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}
