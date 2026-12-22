//! The editor's frame: the canvas under the chrome, then the popover, the
//! chips and a sheet over everything.

use std::sync::Arc;
use std::time::Instant;

use denial_look_gpui::{backing, island, motion::drive, solid};
use gpui::{Context, EventEmitter, IntoElement, Render, RenderImage, Window, div, prelude::*, px, relative};

use image::Frame;

use super::host::Host;
use super::editor::{Editor, Load};
use super::keys::Back;
use super::paint::canvas_element;
use crate::doc::{Mark, Shape};
use crate::raster;

/// How the editor is left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    /// Saved, or closed with nothing to save: the app is done.
    Done,
    /// Back, or discarded: to where it came from.
    Back,
}

impl<H: Host> EventEmitter<Leave> for Editor<H> {}

/// Above this many pixels a redaction's live preview waits for the tiles.
const PREVIEW_MAX: u32 = 2_500_000;

/// A redaction of `r` (image px) as the window draws it: the base's real
/// pixels pixelated or blurred, BGRA. None when it is empty or too large to
/// make on the main thread.
pub fn redaction_image(base: &image::RgbaImage, r: crate::geom::Rect, mode: crate::doc::RedactMode, strength: usize, px_per_lp: f32) -> Option<Arc<RenderImage>> {
    let pixels = r.pixels(base.width(), base.height()).filter(|p| p.2 * p.3 <= PREVIEW_MAX)?;
    let patch = raster::redaction_patch(base, pixels, mode, strength, px_per_lp);
    let bgra = image::RgbaImage::from_fn(patch.width(), patch.height(), |x, y| {
        let [r, g, b, a] = patch.get_pixel(x, y).0;
        image::Rgba([b, g, r, a])
    });
    Some(Arc::new(RenderImage::new([Frame::new(bgra)])))
}

impl<H: Host> Editor<H> {
    pub fn leave(&mut self, how: Leave, cx: &mut Context<Self>) {
        self.left = true;
        cx.emit(how);
    }

    /// The live redaction's pixels, for the mark drawn or moved.
    pub fn refresh_preview(&mut self) {
        let mark = self.live.as_ref().or(self.lifted.as_ref());
        let Some(Mark { shape: Shape::Redact { rect, mode, strength }, .. }) = mark else {
            if let Some((_, old)) = self.preview.take() {
                self.retired.push(old);
            }
            return;
        };
        let r = rect.norm();
        if self.preview.as_ref().is_some_and(|(at, _)| *at == r) {
            return;
        }
        let Some(base) = &self.base else {
            return;
        };
        let image = redaction_image(base, r, *mode, *strength, self.px_per_lp()).map(|image| (r, image));
        if let Some((_, old)) = std::mem::replace(&mut self.preview, image) {
            self.retired.push(old);
        }
    }

    fn failed(&self, error: &str) -> impl IntoElement {
        let name = self.path.file_name().map_or_else(|| self.path.display().to_string(), |n| n.to_string_lossy().into_owned());
        div().absolute().inset_0().flex().items_center().justify_center().p(px(12.)).child(
            island(&self.look)
                .p(px(16.))
                .max_w(px(420.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(div().text_size(px(17.)).child(format!("Could not open {name}")))
                .child(div().text_size(px(14.)).text_color(solid(self.look.palette.secondary)).child(format!("{error}."))),
        )
    }
}

impl<H: Host> Render for Editor<H> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        H::tick(self, now, cx);
        self.sync_layout(window);
        self.settle_sheet(now);
        let retired: Vec<_> = self.retired.drain(..).chain(self.layer.iter_mut().flat_map(|layer| layer.retired.drain(..))).collect();
        for image in retired {
            let _ = window.drop_image(image);
        }
        let look = &self.look;
        let mut root = div()
            .id(H::NAME)
            .key_context(H::NAME)
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(backing(look))
            .font(self.ui_font.clone())
            .text_color(solid(look.palette.foreground))
            .line_height(relative(1.3))
            .on_action(cx.listener(|this, _: &Back, _, cx| this.back(cx)))
            .on_key_down(cx.listener(Self::key_down))
            .on_key_up(cx.listener(Self::key_up));
        match &self.load {
            Load::Loading => {}
            Load::Failed(error) => root = root.child(self.failed(error)),
            Load::Ready => {
                let frame = self.frame(now, window.scale_factor());
                root = root
                    .child(canvas_element(frame, cx.entity(), self.focus.clone()))
                    .child(self.chrome(now, cx))
                    .children(self.popover(now, cx))
                    .children(self.chips(now))
                    .children(self.auto_chips(now, cx))
                    .children(H::overlay(self, now, cx))
                    .children(self.sheet_layer(window, now, cx));
            }
        }
        drive(window, self.animating(now));
        root
    }
}

impl<H: Host> gpui::Focusable for Editor<H> {
    fn focus_handle(&self, _: &gpui::App) -> gpui::FocusHandle {
        self.focus.clone()
    }
}
