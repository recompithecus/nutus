use denial_look::theme::{DENIAL, Theme, Tier};
use denial_look::{Appearance, PRESSED_FILL, TOLD, inks_apart};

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

/// `on` and `off` are not one picture: their fills on `under` differ, or the
/// inks on them do, and what is on reads.
fn assert_told(look: &Look, what: &str, under: [u32; 3], off: [Hsla; 2], on: [Hsla; 2]) {
    for under in under {
        let fills = [off[0], on[0]].map(|fill| drawn(fill, under));
        let inks = [off[1], on[1]].map(|ink| drawn(ink, 0));
        let apart = contrast(fills[0], fills[1]);
        let from_ground = contrast(fills[1], under);
        let told = apart >= TOLD && from_ground >= TOLD || inks_apart(inks[0], inks[1]);
        let at = format!("{what}, {:?}, on {under:06X}", look.appearance);
        assert!(told, "{at}: {apart:.2}:1 apart, {from_ground:.2}:1 from its ground");
        let ratio = contrast(inks[1], fills[1]);
        assert!(ratio >= READS, "{at}: its ink is {ratio:.2}:1");
    }
}

/// Every selectable part of `look`, on beside off.
fn assert_every_choice_told(look: &Look, what: &str) {
    let surfaces = surfaces(look);
    let chips = [
        ("an option", Choice::of(look)),
        ("a toggle", Choice::toggles(look)),
        ("a round toggle", Choice::round(look)),
    ];
    for (name, choice) in chips {
        let [off, on] = [0.0, 1.0].map(|t| [choice.fill(t), choice.ink(t)]);
        assert_told(look, &format!("{name}, {what}"), surfaces, off, on);
    }
    // A segment's slab is drawn over the track.
    let choice = Choice::in_track(look);
    let track = Ground::of(look, look.theme.states.segment_track);
    let clear = color(0x000000, 0.0);
    let [off, on] = [[clear, choice.ink(0.0)], [choice.picked, choice.ink(1.0)]];
    assert_told(look, &format!("a segment, {what}"), track.drawn, off, on);

    let [off, on] = [false, true].map(|on| parts::toggle_tint(look, 0.22, on));
    let [off, on] = [off, on].map(|(fill, ink)| [fill, ink]);
    assert_told(look, &format!("a tinted toggle, {what}"), surfaces, off, on);

    // A tab's glyph follows its mark, and a row's words stay as they are.
    let mark = parts::place(look);
    let on = [solid(mark), solid(parts::ink_on(look, mark))];
    let bar = [look.palette.raised; 3];
    assert_told(look, &format!("a tab, {what}"), bar, [clear, on[1]], on);
    let words = solid(look.palette.foreground);
    let row = [selected_fill(look), words];
    assert_told(look, &format!("a row, {what}"), surfaces, [clear, words], row);
}

#[test]
fn on_never_looks_as_off_does() {
    for on in FILLS {
        for off in FILLS {
            for roles in [true, false] {
                let set = |theme: &mut Theme| {
                    theme.id = "other";
                    theme.parts.roles = roles;
                    theme.states.picked = on;
                    theme.states.selected = on;
                    theme.states.segment_track = off;
                    theme.states.control = off;
                    theme.parts.toggled = on;
                    theme.parts.round_toggled = on;
                    theme.parts.place = on;
                };
                for mut look in looks(set) {
                    assert_every_choice_told(&look, &format!("{on:?} on, {off:?} off"));
                    // An accent that is a surface's colour, or its text's.
                    for accent in [look.palette.raised, look.palette.foreground, 0x808080] {
                        look.set_accent(accent);
                        let what = format!("{on:?} on, {off:?} off, accent {accent:06X}");
                        assert_every_choice_told(&look, &what);
                    }
                }
            }
        }
    }
}

/// The reviewer's: the picked option's fill is the track's, and every weight
/// the same, so nothing said which one an app was given.
#[test]
fn a_theme_with_one_fill_for_both_still_shows_what_is_picked() {
    let set = |theme: &mut Theme| {
        *theme = DENIAL;
        theme.id = "same-choice";
        theme.parts.roles = true;
        theme.states.segment_track = Fill::Tier(Tier::Control);
        theme.states.picked = Fill::Tier(Tier::Control);
        theme.weights.regular = 500.0;
        theme.weights.medium = 500.0;
        theme.weights.strong = 500.0;
    };
    for look in looks(set) {
        assert_every_choice_told(&look, "same-choice");
        let (chip, segment) = (Choice::of(&look), Choice::in_track(&look));
        let track = drawn(segment.fill(0.0), look.palette.raised);
        let slab = drawn(segment.picked, track);
        assert!(contrast(track, slab) >= APART, "{:.3}:1", contrast(track, slab));
        let on = drawn(chip.picked, look.palette.raised);
        assert!(contrast(track, on) >= APART);
        assert!(contrast(look.palette.raised, on) >= APART);
    }
}

/// Two tiers as near as a quiet light theme has them stay as the theme drew
/// them.
#[test]
fn a_quiet_theme_keeps_its_own_fills() {
    let set = |theme: &mut Theme| {
        *theme = DENIAL;
        theme.id = "quiet";
        theme.parts.roles = true;
        let tier = Fill::Tier(Tier::Control);
        theme.states.segment_track = Fill::Clear;
        theme.states.picked = tier;
        theme.states.selected = tier;
        theme.parts.place = tier;
        for (palette, control, raised, panel, canvas) in [
            (&mut theme.dark, 0x343A45, 0x22262D, 0x1B1F27, 0x14171D),
            (&mut theme.light, 0xDCDCE6, 0xEBEBF2, 0xEEEEF4, 0xF5F5F9),
        ] {
            palette.control = control;
            palette.raised = raised;
            palette.panel = panel;
            palette.canvas = canvas;
        }
        (theme.light.secondary, theme.light.tertiary) = (0x45454F, 0x686873);
        (theme.dark.secondary, theme.dark.tertiary) = (0xCAC4D0, 0xA9A3AF);
    };
    for look in looks(set) {
        let tier = solid(look.palette.control);
        assert_eq!(Choice::of(&look).picked, tier);
        assert_eq!(Choice::in_track(&look).picked, tier);
        assert_eq!(selected_fill(&look), tier);
        assert_eq!(parts::place(&look), look.palette.control);
    }
}
