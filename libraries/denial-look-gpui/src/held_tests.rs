//! Every state a finger or a pointer gives one of two that say which is on,
//! beside the other at rest; and a part's own mark while it is held.

use denial_look::theme::{DENIAL, Theme, Tier};

use super::tests::{FILLS, drawn, looks};
use super::*;
use crate::parts::Choice;
use crate::{hover_fill, pressed_fill, selected_fill, selected_pressed_fill};

/// The fill and the ink of one that is held can be told from `rest`, those of
/// the other, and read.
fn assert_told(what: &str, held: (u32, u32), rest: (u32, u32)) {
    let apart = contrast(held.0, rest.0);
    assert!(
        apart >= TOLD || inks_apart(held.1, rest.1),
        "{what}: {held:06X?} beside {rest:06X?}, {apart:.3}:1"
    );
    let reads = contrast(held.1, held.0);
    assert!(reads >= READS, "{what}: its ink is {reads:.3}:1");
}

fn assert_shows(look: &Look, what: &str) {
    for own in [pressed_fill(look), hover_fill(look)] {
        for under in surfaces(look) {
            for (name, choice) in [
                ("an option", Choice::of(look)),
                ("a toggle", Choice::toggles(look)),
                ("one in the accent", Choice::accented(look)),
            ] {
                for on in [true, false] {
                    let (_, ink) = choice.face(on);
                    let (fill, other) = choice.face(!on);
                    let held = drawn(choice.lit(on, own), under);
                    assert_told(
                        &format!("{name}, on {on}, {what}"),
                        (held, drawn(ink, 0)),
                        (drawn(fill, under), drawn(other, 0)),
                    );
                }
            }
            // A call's tile keeps its fill over what is pressed behind it.
            let tiles = Choice::tiles(look);
            for on in [true, false] {
                let (fill, ink) = tiles.face(on);
                let (rest, other) = tiles.face(!on);
                let behind = drawn(tiles.behind(on, own), under);
                assert_told(
                    &format!("a tile, on {on}, {what}"),
                    (drawn(fill, behind), drawn(ink, 0)),
                    (drawn(rest, under), drawn(other, 0)),
                );
            }
            // A segment that is off, in a quieter ink than the picked one's.
            let segment = Choice::in_track_inked(look, look.palette.tertiary);
            let track = drawn(segment.fill(0.0), under);
            assert_told(
                &format!("a segment, {what}"),
                (drawn(segment.lit_in_track(own), track), drawn(segment.ink(0.0), 0)),
                (drawn(segment.picked, track), drawn(segment.ink(1.0), 0)),
            );
            // A place in a side list, by its glyph or its fill.
            let places = Choice::places(look);
            let ((mark, on_mark), (_, glyph)) = (places.face(true), places.face(false));
            assert_told(
                &format!("a place, {what}"),
                (drawn(places.lit(false, own), under), drawn(glyph, 0)),
                (drawn(mark, under), drawn(on_mark, 0)),
            );
            // The selected row, beside one that has no fill.
            let row = drawn(selected_pressed_fill(look), under);
            assert!(contrast(row, under) >= TOLD, "a row, {what}: {row:06X} on {under:06X}");
        }
    }
}

/// Every kind of fill at rest, picked and pressed, with one weight for all.
#[test]
fn what_is_on_shows_in_every_state() {
    for off in FILLS {
        for on in FILLS {
            for held in FILLS {
                let set = |theme: &mut Theme| {
                    theme.parts.roles = on != Fill::Ink(0.5);
                    theme.weights.regular = 500.0;
                    theme.weights.medium = 500.0;
                    theme.states.segment_track = off;
                    theme.states.control = off;
                    theme.states.picked = on;
                    theme.states.selected = on;
                    theme.states.pressed = held;
                    theme.states.hover = held;
                    theme.parts.toggled = on;
                    theme.parts.round_toggled = on;
                    theme.parts.place = on;
                };
                for mut look in looks(set) {
                    for accent in [0xD0BCFF, 0x808080, look.palette.raised] {
                        look.set_accent(accent);
                        let mode = look.appearance;
                        let what = format!("{off:?}, {on:?}, held {held:?}, {accent:06X}, {mode:?}");
                        assert_shows(&look, &what);
                    }
                }
            }
        }
    }
}

/// The reviewer's: a mark in a grey accent on a field without a fill, whose
/// press is a lighter grey, was 1.515:1 while it was held.
#[test]
fn a_mark_of_its_own_colour_reads_while_it_is_held() {
    let reveal = |theme: &mut Theme| {
        for (palette, control) in [(&mut theme.dark, 0x5C5C5C), (&mut theme.light, 0xC8C8C8)] {
            palette.control = control;
        }
        (theme.dark.raised, theme.dark.panel, theme.dark.canvas) = (0, 0, 0);
        theme.states.control = Fill::Clear;
        theme.states.pressed = Fill::Tier(Tier::Control);
    };
    for mut look in looks(reveal) {
        for accent in [0x787878, 0xD0BCFF, 0x000000, 0xFFFFFF] {
            look.set_accent(accent);
            let marked = control(&look).marked(solid(look.accent_text));
            let held = marked.lit_over(pressed_fill(&look));
            for under in marked.drawn {
                let ratio = contrast(marked.ink, drawn(held, under));
                assert!(ratio >= READS, "{accent:06X}: {ratio:.3}:1 on {under:06X}");
            }
        }
    }
}

/// A row written in the error's colour, or the accent's, reads under a press.
#[test]
fn a_row_in_a_colour_reads_while_it_is_held() {
    for held in FILLS {
        for look in looks(|theme| theme.states.pressed = held) {
            for under in surfaces(&look) {
                for ink in [look.palette.error, look.accent_text] {
                    let ratio = contrast(ink, drawn(pressed_fill(&look), under));
                    let reads = ratio >= READS || contrast(ink, under) < READS;
                    assert!(reads, "{held:?}: {ink:06X} is {ratio:.3}:1 on {under:06X}");
                }
            }
        }
    }
}

/// A theme that writes the picked one stronger keeps its press on both.
#[test]
fn a_weight_tells_them_apart_too() {
    let tier = Fill::Tier(Tier::Control);
    let set = |theme: &mut Theme| {
        theme.parts.roles = true;
        theme.weights.regular = 400.0;
        theme.weights.medium = 500.0;
        theme.states.segment_track = Fill::Clear;
        theme.states.picked = tier;
        theme.states.pressed = tier;
    };
    for look in looks(set) {
        let (choice, own) = (Choice::of(&look), pressed_fill(&look));
        assert_eq!(own, solid(look.palette.control));
        assert_eq!(choice.lit(false, own), own);
        assert_eq!(choice.lit(true, own), own);
    }
}

#[test]
fn denial_s_presses_are_as_they_were() {
    for look in looks(|theme| *theme = DENIAL) {
        let (own, palette) = (pressed_fill(&look), &look.palette);
        let choices = [
            Choice::of(&look),
            Choice::accented(&look),
            Choice::tiles(&look),
            Choice::places(&look),
        ];
        for choice in choices {
            assert_eq!([choice.lit(true, own), choice.lit(false, own)], [own; 2]);
            assert_eq!([choice.behind(true, own), choice.behind(false, own)], [own; 2]);
        }
        assert_eq!(Choice::in_track_inked(&look, palette.foreground).lit_in_track(own), own);
        let tiles = Choice::tiles(&look);
        assert_eq!(tiles.face(true), (solid(palette.foreground), solid(palette.canvas)));
        assert_eq!(tiles.face(false), (control(&look).bare(), control(&look).ink()));
        let accented = Choice::accented(&look);
        assert_eq!(accented.face(true), (solid(look.accent), solid(look.on_accent)));
        assert_eq!(selected_pressed_fill(&look), own);
        assert_ne!(selected_fill(&look), own);
        let marked = control(&look).marked(solid(look.accent_text));
        assert_eq!(marked.ink(), solid(look.accent_text));
        assert_eq!(marked.lit_over(own), own);
    }
}
