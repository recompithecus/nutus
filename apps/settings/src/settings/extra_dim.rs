//! Extra dim on the brightness slider (`appearance.extraDim`): on a phone,
//! the panel's brightness and its software dimming are one slider, as in
//! the shade. The top of the slider is the backlight, from its lowest
//! level to full; below `BOUNDARY` the backlight rests at its lowest and
//! the dimming takes the picture down to `DIMMING_FLOOR`.

use std::rc::Rc;

use denial_look::words::fill;
use gpui::{Context, Div, SharedString, Stateful};

use super::Settings;
use super::display_controls::Control;
use crate::denial::{self, DisplayTarget};

/// Where the backlight's range ends, as a share of the slider. The shell's
/// bar (`ExtraDimRange.boundary`) stops here too.
const BOUNDARY: f32 = 0.4;
/// The backlight's lowest level: a panel at 0 may be off.
const BACKLIGHT_FLOOR: f32 = 0.01;
/// The most dimming, as the Software dimming slider allows.
const DIMMING_FLOOR: f32 = 0.25;

/// The slider's value for a backlight and a dimming level (1 is none). Any
/// dimming puts it below the boundary, whatever the backlight.
fn value(backlight: f32, dimming: f32) -> f32 {
    if dimming < 1.0 {
        let strength = ((1.0 - dimming) / (1.0 - DIMMING_FLOOR)).clamp(0.0, 1.0);
        return BOUNDARY * (1.0 - strength);
    }
    let above = ((backlight - BACKLIGHT_FLOOR) / (1.0 - BACKLIGHT_FLOOR)).clamp(0.0, 1.0);
    BOUNDARY + (1.0 - BOUNDARY) * above
}

/// The backlight and the dimming the slider's `value` stands for.
fn levels(value: f32) -> (f32, f32) {
    let value = value.clamp(0.0, 1.0);
    if value >= BOUNDARY {
        let above = (value - BOUNDARY) / (1.0 - BOUNDARY);
        return (BACKLIGHT_FLOOR + (1.0 - BACKLIGHT_FLOOR) * above, 1.0);
    }
    let strength = (BOUNDARY - value) / BOUNDARY;
    (BACKLIGHT_FLOOR, 1.0 - strength * (1.0 - DIMMING_FLOOR))
}

/// Beside the title: the backlight's percent above the boundary, how far
/// into extra dim below it.
fn shown(value: f32) -> SharedString {
    if value >= BOUNDARY {
        return format!("{:.0}%", levels(value).0 * 100.0).into();
    }
    let strength = (BOUNDARY - value) / BOUNDARY * 100.0;
    fill("Extra dim {percent}%", &[("percent", &format!("{strength:.0}"))]).into()
}

impl Settings {
    /// Whether the brightness slider holds extra dim. Off unless set.
    pub(super) fn extra_dim(&self) -> bool {
        self.denial
            .document
            .as_ref()
            .is_some_and(|document| denial::at(document, "appearance.extraDim") == true)
    }

    /// One Brightness row for the panel's backlight and its `dimming`, with
    /// a mark where the backlight ends.
    pub(super) fn extra_dim_row(
        &self,
        output: &DisplayTarget,
        backlight: f32,
        dimming: f32,
        live: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let level = value(backlight, dimming);
        let output = output.clone();
        self.marked_slider_row(
            super::panel::BRIGHTNESS,
            None,
            "Brightness",
            None,
            shown(level),
            (level, Some(BOUNDARY)),
            live,
            (false, false),
            cx,
            Rc::new(move |this, value, done, cx| {
                let (backlight, dimming) = levels(value);
                this.set_brightness(backlight, cx);
                this.adjust_display_level(&output, Control::Dimming, dimming, done, cx);
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slider_is_the_backlight_above_the_mark_and_dimming_below() {
        assert_eq!(levels(1.0), (1.0, 1.0));
        assert_eq!(levels(BOUNDARY), (BACKLIGHT_FLOOR, 1.0));
        assert_eq!(levels(0.0), (BACKLIGHT_FLOOR, DIMMING_FLOOR));
        for at in [0.0, 0.1, BOUNDARY, 0.7, 1.0] {
            let (backlight, dimming) = levels(at);
            assert!((value(backlight, dimming) - at).abs() < 1e-6, "{at}");
        }
        // deniald lifted the dimming: the slider rests on the mark.
        assert_eq!(value(BACKLIGHT_FLOOR, 1.0), BOUNDARY);
        assert_eq!(value(0.6, DIMMING_FLOOR), 0.0);
        assert_eq!(shown(1.0), "100%");
        assert_eq!(shown(BOUNDARY), "1%");
        assert_eq!(shown(BOUNDARY * 0.63), "Extra dim 37%");
    }

    #[test]
    fn the_switch_sits_under_the_brightness_slider_off_by_default() {
        use crate::catalog::{DISPLAY_SETTINGS, Kind, Source};
        let under = &DISPLAY_SETTINGS[0];
        assert_eq!(under.title, None);
        let item = &under.items[0];
        assert_eq!(item.key, "display.extraDim");
        assert!(matches!(item.kind, Kind::Toggle(false)));
        assert!(matches!(item.source, Source::Denial("appearance.extraDim")));
    }
}
