//! The list of sources in themes that fill a control with one of their inks.

use denial_look::theme::{DENIAL, Fill, Tier};
use denial_look::{Look, READS, TOLD, contrast, inks_apart, lerp_rgb};
use denial_look_gpui::{control_fill, island_fill, selected_fill};
use gpui::TestAppContext;

use super::*;

/// `top` over `under`, as it is painted.
fn painted(top: Hsla, under: u32) -> u32 {
    let rgb = top.to_rgb();
    let channel = |value: f32| (value * 255.0).round() as u32;
    let rgb = (channel(rgb.r) << 16) | (channel(rgb.g) << 8) | channel(rgb.b);
    lerp_rgb(under, rgb, top.a)
}

/// The picker on a phone's sheet, where the material is a control's fill.
fn picker(theme: denial_look::theme::Theme, cx: &mut TestAppContext) -> gpui::Entity<Share> {
    let mut look = Look::from_settings(&Default::default());
    look.theme = Box::leak(Box::new(theme));
    look.palette = look.theme.dark;
    look.set_accent(look.chosen_accent);
    let sources = sources("Monitor: DP-1 Example 27\nWindow: notes (a1)\n");
    let (view, _) = cx.add_window_view(|window, cx| {
        Share::new(Frame::plain(look, true), Request::default(), sources, window, cx)
    });
    view
}

/// Each name and detail reads, and the picked source can be told, whatever a
/// theme fills a control with.
#[gpui::test]
fn each_source_reads_and_the_picked_one_shows(cx: &mut TestAppContext) {
    for fill in [
        Fill::Ink(0.08),
        Fill::Ink(0.5),
        Fill::Ink(1.0),
        Fill::Secondary,
        Fill::Tier(Tier::Control),
        Fill::Accent,
    ] {
        let mut theme = DENIAL;
        theme.id = "other";
        theme.states.control = fill;
        picker(theme, cx).read_with(cx, |share, _| {
            let look = &share.frame.look;
            let shared = share.shared_rows();
            let (list, over) = match shared {
                true => (island_fill(look), selected_fill(look)),
                false => (control_fill(look), color(look.accent, PICKED)),
            };
            let list = painted(list, look.palette.raised);
            let rows = [(list, false), (painted(over, list), true)];
            for (row, picked) in rows {
                let (name, quiet) = share.inks(picked);
                for ink in [name, quiet] {
                    let ratio = contrast(painted(ink, 0), row);
                    assert!(ratio >= READS, "{fill:?}, picked {picked}: {ratio:.2}:1");
                }
            }
            let names = [false, true].map(|picked| painted(share.inks(picked).0, 0));
            let told = contrast(rows[1].0, rows[0].0) >= TOLD || inks_apart(names[0], names[1]);
            assert!(told, "{fill:?}: the picked source cannot be told");
        });
    }
}

/// In a look whose inks read there, the rows are as upstream draws them.
#[gpui::test]
fn denial_s_own_rows_are_as_they_were(cx: &mut TestAppContext) {
    picker(DENIAL, cx).read_with(cx, |share, _| {
        let look = &share.frame.look;
        assert!(!share.shared_rows());
        let secondary = solid(look.palette.secondary);
        assert_eq!(share.inks(true), (solid(look.accent_text), secondary));
        assert_eq!(share.inks(false), (solid(look.palette.foreground), secondary));
    });
}
