use denial_look::theme::{Fill, Theme, Tier};
use denial_look::{Appearance, palette};

use super::*;

fn look(theme: Theme, appearance: Appearance) -> Look {
    let theme: &'static Theme = Box::leak(Box::new(theme));
    let mut look = Look::from_settings(&Default::default());
    look.theme = theme;
    look.appearance = appearance;
    look.palette = match appearance {
        Appearance::Dark => theme.dark,
        Appearance::Light => theme.light,
    };
    look.set_accent(look.chosen_accent);
    look
}

#[test]
fn the_chosen_one_shows_and_both_read_in_any_theme() {
    let fills = [
        Fill::Clear,
        Fill::Ink(0.08),
        Fill::Ink(0.5),
        Fill::Ink(1.0),
        Fill::Secondary,
        Fill::Tier(Tier::Raised),
        Fill::Tier(Tier::Control),
        Fill::Accent,
    ];
    // An accent of the tone itself is the hardest: the track may have it.
    for accent in [caution::CAUTION_DARK, caution::CAUTION_LIGHT, 0xC7B7FA] {
        for track in fills {
            for picked in fills {
                for appearance in [Appearance::Dark, Appearance::Light] {
                    let mut theme = DENIAL;
                    theme.id = "other";
                    theme.states.segment_track = track;
                    theme.states.control = track;
                    theme.states.picked = picked;
                    let mut look = look(theme, appearance);
                    look.set_accent(accent);
                    for hides in [true, false] {
                        let what = format!("{track:?} with {picked:?}, {appearance:?}, {accent:06X}, hides {hides}");
                        let faces = faces(&look, hides);
                        assert!(holds(&look, &faces), "{what}: {faces:?}");
                    }
                }
            }
        }
    }
}

/// A theme is no reason to change them: only one where they cannot be read or
/// told is.
#[test]
fn the_two_stay_as_they_are_where_they_read() {
    let mut theme = DENIAL;
    theme.id = "other";
    for appearance in [Appearance::Dark, Appearance::Light] {
        let look = look(theme, appearance);
        for hides in [true, false] {
            assert_eq!(faces(&look, hides), own(&look, hides));
        }
    }
}

#[test]
fn denial_s_own_two_are_as_they_were() {
    for (appearance, palette) in [(Appearance::Dark, palette::DARK), (Appearance::Light, palette::LIGHT)] {
        let look = look(DENIAL, appearance);
        let [hidden, as_is] = [true, false].map(|hides| faces(&look, hides));
        assert_eq!((hidden.on, hidden.on_ink), (caution::fill(&look), caution::ink(&look)));
        assert_eq!((as_is.on, as_is.on_ink), (solid(palette.control), solid(palette.foreground)));
        assert_eq!(hidden.off_ink, solid(palette.secondary));
        assert_eq!(hidden.track, denial_look_gpui::control_fill(&look));
    }
}
