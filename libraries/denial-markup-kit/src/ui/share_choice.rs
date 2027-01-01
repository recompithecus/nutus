//! How Share hidden and Share as is are drawn. The two decide whether private
//! details leave the phone, so in any theme the chosen one can be told from
//! the other and both can be read.

use denial_look::theme::DENIAL;
use denial_look::{Look, READS, TOLD, contrast, inks_apart, lerp_rgb};
use denial_look_gpui::parts::Choice;
use denial_look_gpui::{Ground, control, solid};
use gpui::Hsla;

use super::caution;

/// The fills and inks of the two, on their shared track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Faces {
    pub track: Hsla,
    /// The chosen one.
    pub on: Hsla,
    pub on_ink: Hsla,
    /// The other, which has no fill of its own.
    pub off_ink: Hsla,
}

/// The faces while `hides`, or not: Markup's own, and the shared options'
/// where a theme makes those unreadable or alike.
pub fn faces(look: &Look, hides: bool) -> Faces {
    let own = own(look, hides);
    match look.theme.id == DENIAL.id || holds(look, &own) {
        true => own,
        false => shared(look, hides),
    }
}

/// Hiding is chosen in the caution tone, sharing as it is in a plain control.
fn own(look: &Look, hides: bool) -> Faces {
    let palette = &look.palette;
    let (on, on_ink) = match hides {
        true => (caution::fill(look), caution::ink(look)),
        false => (solid(palette.control), solid(palette.foreground)),
    };
    Faces {
        track: control(look).bare(),
        on,
        on_ink,
        off_ink: solid(palette.secondary),
    }
}

/// As any two options in a track, hiding still in the tone where it shows.
fn shared(look: &Look, hides: bool) -> Faces {
    let track = Ground::of(look, look.theme.states.segment_track);
    let tone = caution::fill(look);
    let (on, on_ink) = match hides && track.mark(tone) == tone {
        true => (tone, caution::ink(look)),
        false => Choice::in_track(look).face(true),
    };
    Faces {
        track: track.bare(),
        on,
        on_ink,
        off_ink: track.secondary(),
    }
}

/// Whether both can be read, and the chosen one told, wherever the sheet has
/// them.
fn holds(look: &Look, faces: &Faces) -> bool {
    let [on_ink, off_ink] = [faces.on_ink, faces.off_ink].map(|ink| painted(ink, 0));
    let palette = &look.palette;
    [palette.raised, palette.panel, palette.canvas].into_iter().all(|under| {
        let track = painted(faces.track, under);
        let on = painted(faces.on, track);
        let told = contrast(on, track) >= TOLD || inks_apart(on_ink, off_ink);
        told && contrast(on_ink, on) >= READS && contrast(off_ink, track) >= READS
    })
}

/// `top` over `under`, as it is painted.
fn painted(top: Hsla, under: u32) -> u32 {
    let rgb = top.to_rgb();
    let channel = |value: f32| (value * 255.0).round() as u32;
    let rgb = (channel(rgb.r) << 16) | (channel(rgb.g) << 8) | channel(rgb.b);
    lerp_rgb(under, rgb, top.a)
}

#[cfg(test)]
#[path = "share_choice_tests.rs"]
mod tests;
