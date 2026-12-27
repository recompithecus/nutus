//! Chips: Copied, Saved, errors and the zoom readout. 160 ms in, 1800 ms
//! held, 160 ms out; with reduced motion they only hold.

use std::time::Instant;

use denial_look::{Look, motion};
use denial_look_gpui::{Icon, chip, chip_ground, solid};
use gpui::{AnyElement, IntoElement, div, prelude::*, px};

use super::host::Host;
use super::editor::{Chip, Editor};
use super::icons::{Glyph, glyph};
use crate::plan::{GroupId, Mode};

fn fade(look: &Look) -> f32 {
    motion::CHIP_FADE as f32 * look.duration_scale
}

fn elapsed(chip: &Chip, now: Instant) -> f32 {
    now.saturating_duration_since(chip.since).as_secs_f32() * 1000.0
}

pub fn visible(chip: &Chip, now: Instant, look: &Look) -> bool {
    elapsed(chip, now) < 2.0 * fade(look) + motion::NOTICE as f32
}

fn opacity(chip: &Chip, now: Instant, look: &Look) -> f32 {
    let (t, f) = (elapsed(chip, now), fade(look));
    let total = 2.0 * f + motion::NOTICE as f32;
    if f <= 0.0 {
        return if t < total { 1.0 } else { 0.0 };
    }
    (t / f).min((total - t) / f).clamp(0.0, 1.0)
}

impl<H: Host> Editor<H> {
    fn chip_element(&self, c: &Chip, now: Instant) -> AnyElement {
        let look = &self.look;
        let on = chip_ground(look).look(look);
        let ink = if c.error { on.palette.error } else { on.palette.foreground };
        chip(look)
            .opacity(opacity(c, now, look))
            .text_color(solid(ink))
            .when(c.error, |chip| chip.child(glyph(Glyph::Shared(Icon::Alert), 16.0, solid(ink))))
            .child(c.text.clone())
            .into_any_element()
    }

    /// The notice chip, centred 12 u above the bottom group in bars and at
    /// the canvas's bottom in rails; the zoom chip at the canvas's top.
    pub fn chips(&self, now: Instant) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let canvas = self.canvas_rect();
        let row = |element: AnyElement| div().absolute().left(px(canvas.x)).w(px(canvas.w)).flex().justify_center().child(element);
        if let Some(c) = self.chip.as_ref().filter(|c| visible(c, now, &self.look)) {
            let above = if self.plan.mode == Mode::Bars {
                let lowest = self
                    .plan
                    .groups
                    .iter()
                    .filter(|group| group.id != GroupId::Top)
                    .map(|group| group.rect.y + self.status_top)
                    .fold(canvas.bottom(), f32::min);
                self.window_size.1 - lowest + 12.0
            } else {
                self.window_size.1 - canvas.bottom() + 16.0
            };
            out.push(row(self.chip_element(c, now)).bottom(px(above)).into_any_element());
        }
        if let Some(c) = self.zoom_chip.as_ref().filter(|c| visible(c, now, &self.look)) {
            out.push(row(self.chip_element(c, now)).top(px(canvas.y + 12.0)).into_any_element());
        }
        out
    }
}
