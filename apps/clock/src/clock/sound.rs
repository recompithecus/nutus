//! Whether an alarm would be heard: the alarm plays at the sound output's
//! volume, so at zero, or muted, it rings in silence.

use std::process::{Command, Stdio};

use denial_look::words::tr;
use denial_look_gpui::{Icon, icon, solid};
use gpui::{Context, Div, FontWeight, div, prelude::*, px};

use super::Clock;
use super::parts::secondary;

/// Whether `wpctl get-volume` says the output makes no sound: "Volume: 0.50",
/// with "[MUTED]" after it when it is muted. False when it says anything else.
fn is_silent(said: &str) -> bool {
    let Some(volume) = said.trim().strip_prefix("Volume:") else {
        return false;
    };
    let mut words = volume.split_whitespace();
    let level = words.next().and_then(|level| level.parse::<f32>().ok());
    level.is_some_and(|level| level <= 0.0) || words.any(|word| word == "[MUTED]")
}

/// Asks WirePlumber. False when it cannot be asked: no false alarm about one.
fn output_is_silent() -> bool {
    Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .is_ok_and(|output| is_silent(&String::from_utf8_lossy(&output.stdout)))
}

impl Clock {
    /// Looks at the volume afresh, as the alarm editor opens.
    pub(super) fn check_sound(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let silent = cx.background_spawn(async { output_is_silent() }).await;
            let _ = this.update(cx, |view, cx| {
                view.silent = silent;
                cx.notify();
            });
        })
        .detach();
    }

    /// The alarm editor's warning, while the sound is off.
    pub(super) fn silent_warning(&self) -> Option<Div> {
        self.silent.then(|| {
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(icon(Icon::Alert, px(18.), secondary(&self.look)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(solid(self.look.palette.foreground))
                        .child(tr("The sound is off, so this alarm will not be heard")),
                )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::is_silent;

    #[test]
    fn silent_at_zero_or_muted() {
        assert!(is_silent("Volume: 0.00\n"));
        assert!(is_silent("Volume: 0.50 [MUTED]\n"));
        assert!(!is_silent("Volume: 0.01\n"));
        assert!(!is_silent("Volume: 1.00\n"));
    }

    #[test]
    fn no_warning_when_nobody_can_tell() {
        assert!(!is_silent(""));
        assert!(!is_silent("Translate ID error: '@DEFAULT_AUDIO_SINK@'"));
        assert!(!is_silent("Volume: loud"));
    }
}
