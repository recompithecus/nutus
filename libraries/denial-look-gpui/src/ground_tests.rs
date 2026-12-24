use denial_look::theme::{DENIAL, Theme, Tier};
use denial_look::{Appearance, PRESSED_FILL};

use super::*;
use crate::parts::{self, Choice};
use crate::{hover_fill, pressed_fill, pressed_on, selected_fill, veil_fill};

/// Every kind of fill a theme can set: its text colour at once, half and
/// hardly there, a mid grey (the secondary ink below), a tier, the accent.
const FILLS: [Fill; 10] = [
    Fill::Clear,
    Fill::Ink(0.08),
    Fill::Ink(0.35),
    Fill::Ink(0.5),
    Fill::Ink(0.7),
    Fill::Ink(1.0),
    Fill::Secondary,
    Fill::Tier(Tier::Raised),
    Fill::Tier(Tier::Control),
    Fill::Accent,
];

/// Denial's look with `set` changed, dark and light, its secondary ink a mid
/// grey that a theme file may have.
fn looks(set: impl Fn(&mut Theme)) -> [Look; 2] {
    let mut theme = DENIAL;
    theme.dark.secondary = 0x808080;
    theme.light.secondary = 0x767676;
    set(&mut theme);
    let theme: &'static Theme = Box::leak(Box::new(theme));
    [Appearance::Dark, Appearance::Light].map(|appearance| {
        let mut look = Look::from_settings(&Default::default());
        look.theme = theme;
        look.appearance = appearance;
        look.palette = match appearance {
            Appearance::Dark => theme.dark,
            Appearance::Light => theme.light,
        };
        look
    })
}

/// `top` over `under`, as it is drawn.
fn drawn(top: Hsla, under: u32) -> u32 {
    let rgb = top.to_rgb();
    let channel = |value: f32| (value * 255.0).round() as u32;
    let rgb = (channel(rgb.r) << 16) | (channel(rgb.g) << 8) | channel(rgb.b);
    lerp_rgb(under, rgb, top.a)
}

/// Each of `inks` reaches 3:1 on `fill`, on every surface of `look`.
fn assert_reads(look: &Look, what: &str, fill: Hsla, inks: &[Hsla]) {
    for under in surfaces(look) {
        for &ink in inks {
            let ratio = contrast(drawn(ink, 0), drawn(fill, under));
            assert!(
                ratio >= READS,
                "{what}, {:?}: {ratio:.2}:1 on {under:06X}",
                look.appearance
            );
        }
    }
}

#[test]
fn what_stands_on_any_control_reads() {
    for fill in FILLS {
        for look in looks(|theme| theme.states.control = fill) {
            let ground = control(&look);
            let error = solid(ground.reads(look.palette.error));
            let inks = [ground.ink(), ground.secondary(), error];
            assert_reads(&look, &format!("{fill:?}"), ground.bare(), &inks);
            let lit = ground.lit(pressed_fill(&look));
            assert_reads(&look, &format!("{fill:?} pressed"), lit, &inks[..2]);
        }
    }
}

#[test]
fn a_row_reads_under_any_press() {
    for fill in FILLS {
        let set = |theme: &mut Theme| {
            theme.states.pressed = fill;
            theme.states.hover = fill;
            theme.states.selected = fill;
            theme.states.veil = fill;
        };
        for look in looks(set) {
            let inks = [look.palette.foreground, look.palette.secondary].map(solid);
            for under in [
                pressed_fill(&look),
                hover_fill(&look),
                selected_fill(&look),
                veil_fill(&look),
            ] {
                assert_reads(&look, &format!("a row under {fill:?}"), under, &inks);
            }
            let button = solid(parts::ink_on(&look, palette::DESTRUCTIVE));
            let pressed = pressed_on(&look, palette::DESTRUCTIVE);
            assert_reads(&look, &format!("Delete under {fill:?}"), pressed, &[button]);
        }
    }
}

#[test]
fn an_option_reads_on_or_off_in_any_track() {
    for on in FILLS {
        for off in FILLS {
            let set = |theme: &mut Theme| {
                theme.states.picked = on;
                theme.states.segment_track = off;
                theme.states.control = off;
                theme.parts.toggled = on;
                theme.parts.round_toggled = on;
                theme.parts.secondary = on;
            };
            for look in looks(set) {
                for choice in [
                    Choice::of(&look),
                    Choice::toggles(&look),
                    Choice::round(&look),
                ] {
                    let what = format!("{on:?} in {off:?}");
                    assert_reads(&look, &what, choice.fill(0.0), &[choice.ink(0.0)]);
                    assert_reads(&look, &what, choice.fill(1.0), &[choice.ink(1.0)]);
                }
                let (fill, ink) = parts::secondary(&look);
                assert_reads(&look, &format!("Cancel on {on:?}"), fill, &[solid(ink)]);
            }
        }
    }
}

#[test]
fn a_picked_option_reads_over_its_track() {
    for on in FILLS {
        for track in FILLS {
            for look in looks(|theme| theme.states.segment_track = track) {
                let track = Ground::of(&look, track);
                let picked = track.with(&look, on);
                for under in track.drawn {
                    let ratio = contrast(picked.ink, drawn(picked.bare(), under));
                    assert!(ratio >= READS, "{on:?}: {ratio:.2}:1 on {under:06X}");
                }
            }
        }
    }
}

#[test]
fn denial_keeps_its_own_inks_and_fills() {
    let own = |theme: &mut Theme| *theme = DENIAL;
    for look in looks(own) {
        let (palette, states) = (&look.palette, &look.theme.states);
        let ground = control(&look);
        assert_eq!(ground.ink(), solid(palette.foreground));
        assert_eq!(ground.secondary(), solid(palette.secondary));
        assert_eq!(ground.lit(pressed_fill(&look)), pressed_fill(&look));
        assert_eq!(pressed_fill(&look), crate::fill(&look, states.pressed));
        assert_eq!(selected_fill(&look), crate::fill(&look, states.selected));
        for fill in [palette::DESTRUCTIVE, palette::CALL, look.accent] {
            let own = lerp_rgb(fill, palette.foreground, PRESSED_FILL);
            assert_eq!(pressed_on(&look, fill), solid(own));
        }
    }
}

#[test]
fn a_quieter_ink_and_a_selection_read_as_they_are_painted() {
    for fill in FILLS {
        for look in looks(|theme| {
            theme.id = "other";
            theme.states.control = fill;
        }) {
            for ground in surfaces(&look) {
                let quiet = quieter(&look, look.palette.secondary, 0.7, ground);
                let ratio = contrast(drawn(quiet, ground), ground);
                assert!(ratio >= READS, "{ratio:.2}:1 on {ground:06X}");
            }
            for accent in [look.accent, 0xFFFFFF, 0x000000, 0x808080] {
                let caret = control(&look).mark(solid(accent));
                assert_reads(&look, "a caret", control(&look).bare(), &[caret]);
                let selected = selection(&look, solid(accent), true);
                let ground = control(&look);
                for under in ground.drawn {
                    let ratio = contrast(ground.ink, drawn(selected, under));
                    assert!(ratio >= READS, "{fill:?}, {accent:06X}: {ratio:.2}:1");
                }
            }
        }
    }
}
