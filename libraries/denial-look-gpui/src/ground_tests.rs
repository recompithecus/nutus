use denial_look::theme::{DENIAL, Theme, Tier};
use denial_look::{Appearance, PRESSED_FILL, TOLD, inks_apart};

use super::*;
use crate::parts::{self, Choice};
use crate::{chip_ground, hover_fill, pressed_fill, pressed_on, selected_fill, veil_fill};

/// Every kind of fill a theme can set: its text colour at once, half and
/// hardly there, a mid grey (the secondary ink below), a tier, the accent.
pub(super) const FILLS: [Fill; 10] = [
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
pub(super) fn looks(set: impl Fn(&mut Theme)) -> [Look; 2] {
    let mut theme = DENIAL;
    // Denial's own look is left as it is drawn.
    theme.id = "other";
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
        look.set_accent(look.chosen_accent);
        look
    })
}

/// `top` over `under`, as it is drawn.
pub(super) fn drawn(top: Hsla, under: u32) -> u32 {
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

/// Every ink a look has for what stands on one of its grounds.
fn inks_of(on: &Look) -> [Hsla; 6] {
    let palette = &on.palette;
    [
        palette.foreground,
        palette.secondary,
        palette.tertiary,
        palette.error,
        palette.success,
        on.accent_text,
    ]
    .map(solid)
}

#[test]
fn a_ground_s_own_look_reads_on_it() {
    for fill in FILLS {
        for look in looks(|theme| theme.states.control = fill) {
            let ground = control(&look);
            let on = ground.look(&look);
            assert_reads(&look, &format!("a control of {fill:?}"), ground.bare(), &inks_of(&on));
        }
    }
    let mut denial = Look::from_settings(&Default::default());
    denial.theme = &DENIAL;
    let on = control(&denial).look(&denial);
    assert_eq!(on.palette, denial.palette, "Denial's own look is as it is drawn");
}

/// A chip may be tinted with the colour of the warning that is on it.
#[test]
fn a_chip_s_words_and_its_warning_read_whatever_tints_it() {
    let tints: [fn(&palette::Palette) -> u32; 4] =
        [|p| p.error, |p| p.foreground, |p| p.canvas, |_| 0x808080];
    for tint in tints {
        let set = |theme: &mut Theme| {
            theme.dark.glass = tint(&theme.dark);
            theme.light.glass = tint(&theme.light);
            theme.dark.chip_floor = 1.0;
            theme.light.chip_floor = 1.0;
        };
        for look in looks(set) {
            let ground = chip_ground(&look);
            let warning = solid(ground.reads(look.palette.error));
            let what = format!("a chip of {:06X}", look.palette.glass);
            assert_reads(&look, &what, ground.bare(), &[ground.ink(), warning]);
            assert_reads(&look, &what, ground.bare(), &inks_of(&ground.look(&look)));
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

/// Every kind of press a theme may have, each over every option, on and off.
fn assert_lit_reads(look: &Look, what: &str) {
    let states = [pressed_fill(look), hover_fill(look), veil_fill(look)];
    let surfaces = surfaces(look);
    for own in states {
        for (name, choice) in [
            ("an option", Choice::of(look)),
            ("a toggle", Choice::toggles(look)),
            ("a round toggle", Choice::round(look)),
        ] {
            for (on, t) in [(false, 0.0), (true, 1.0)] {
                let at = format!("{name}, on {on}, held, {what}");
                assert_reads(look, &at, choice.lit(on, own), &[choice.ink(t)]);
            }
        }
        // A segment that is off has the track under it, not the group.
        let choice = Choice::in_track(look);
        let track = Ground::of(look, look.theme.states.segment_track);
        for under in track.drawn {
            let held = drawn(choice.lit_in_track(own), under);
            let ratio = contrast(drawn(choice.ink(0.0), 0), held);
            assert!(ratio >= READS, "a segment held, {what}: {ratio:.2}:1");
        }
        for (name, ground) in [
            ("a control", control(look)),
            ("Cancel", parts::secondary_ground(look)),
            ("the accent", Ground::accent(look)),
        ] {
            let at = format!("{name} held, {what}");
            assert_reads(look, &at, ground.lit(own), &[ground.ink()]);
        }
    }
    // What is filled at once: the action, the accent, Delete and Call.
    for fill in [
        parts::action(look),
        look.accent,
        palette::DESTRUCTIVE,
        palette::CALL,
    ] {
        let ink = solid(parts::ink_on(look, fill));
        for (state, painted) in [
            ("at rest", solid(fill)),
            ("pressed", pressed_on(look, fill)),
            ("hovered", crate::hover_on(look, fill)),
        ] {
            assert_reads(look, &format!("{fill:06X} {state}, {what}"), painted, &[ink]);
        }
    }
    let text = solid(look.accent_text);
    for under in surfaces {
        let ratio = contrast(drawn(text, 0), under);
        assert!(ratio >= READS, "accent text, {what}: {ratio:.2}:1 on {under:06X}");
    }
    // A switch that is on, beside one that is off, by their tracks alone.
    let (track, knob) = parts::switch_on(look);
    let off = control(look).drawn[0];
    let [apart, knob] = [contrast(track, off), contrast(track, knob)];
    assert!(apart >= TOLD, "a switch, {what}: {apart:.2}:1 from one that is off");
    assert!(knob >= READS, "a switch's knob, {what}: {knob:.2}:1");
}

const ACCENTS: [u32; 5] = [0xD0BCFF, 0x333333, 0x808080, 0xFFFFFF, 0x000000];

#[test]
fn every_state_is_judged_as_it_is_painted() {
    use denial_look::theme::AccentRule;
    for rest in FILLS {
        for held in FILLS {
            for rule in [AccentRule::Readable, AccentRule::Floor { ratio: 1.0 }] {
                let set = |theme: &mut Theme| {
                    theme.id = "other";
                    theme.accent = rule;
                    theme.parts.roles = true;
                    theme.states.picked = rest;
                    theme.states.control = rest;
                    theme.states.pressed = held;
                    theme.states.hover = held;
                    theme.states.veil = held;
                    theme.parts.toggled = rest;
                    theme.parts.action = rest;
                    theme.parts.secondary = rest;
                };
                for mut look in looks(set) {
                    for accent in ACCENTS {
                        look.set_accent(accent);
                        let what = format!("{rest:?}, {held:?} held, accent {accent:06X}");
                        assert_lit_reads(&look, &what);
                    }
                }
            }
        }
    }
}

/// The reviewer's two: an accent and its ink the same, at a ratio of 1, and a
/// picked option in the accent whose press is a tier.
#[test]
fn an_answer_and_a_held_option_read_in_the_reviewer_s_themes() {
    use denial_look::theme::AccentRule;
    let coal = |theme: &mut Theme| {
        *theme = DENIAL;
        theme.id = "coal-apps";
        theme.accent = AccentRule::Floor { ratio: 1.0 };
    };
    for mut look in looks(coal) {
        look.set_accent(0x333333);
        assert!(contrast(look.on_accent, look.accent) >= READS);
        assert_lit_reads(&look, "coal-apps");
    }
    let held = |theme: &mut Theme| {
        *theme = DENIAL;
        theme.id = "held-choice";
        theme.dark.control = 0x292825;
        theme.parts.roles = true;
        theme.states.picked = Fill::Accent;
        theme.states.pressed = Fill::Tier(Tier::Control);
    };
    for look in looks(held) {
        let choice = Choice::of(&look);
        let lit = choice.lit(true, pressed_fill(&look));
        assert_reads(&look, "held-choice", lit, &[choice.ink(1.0)]);
        assert_lit_reads(&look, "held-choice");
    }
}

#[test]
fn denial_s_states_are_as_they_were() {
    for look in looks(|theme| *theme = DENIAL) {
        let own = pressed_fill(&look);
        for choice in [Choice::of(&look), Choice::toggles(&look), Choice::round(&look)] {
            assert_eq!(choice.lit(true, own), own);
            assert_eq!(choice.lit(false, own), own);
        }
        assert_eq!(parts::switch_on(&look), (look.accent, look.on_accent));
        assert_eq!(parts::toggle_tint(&look, 0.22, true), parts::tint(&look, 0.22));
        let words = control(&look).reads_through(0x808080, &[&[(0x808080, 1.0)]]);
        assert_eq!(words, 0x808080);
    }
}

/// A picked row's words lie still most of the time: a press that takes them a
/// little under what reads is no reason to draw them in another ink at rest.
#[test]
fn a_press_alone_does_not_change_words_that_read_at_rest() {
    let (accent, white) = (0xF28AA8, 0xF4EFF4);
    for look in looks(|_| {}) {
        let ground = Ground::tinted(&look, 0x343A45, 1.0);
        let (rest, press) = ((accent, 0.18), (white, 0.10));
        let through = ground.reads_through(accent, &[&[rest], &[rest, press]]);
        assert_ne!(through, accent, "the press alone takes it under 3:1");
        assert_eq!(ground.reads_at_rest(accent, &[rest], &[&[rest, press]]), accent);
        // Lost under the press, or not read at rest: what reads takes its place.
        assert_ne!(ground.reads_at_rest(accent, &[rest], &[&[(accent, 1.0)]]), accent);
        assert_ne!(ground.reads_at_rest(0x3A404B, &[rest], &[]), 0x3A404B);
    }
}
