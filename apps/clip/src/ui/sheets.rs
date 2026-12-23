//! Clip's sheets: Share, with Video or GIF and a line that says what you
//! get, and the save that takes time, with its progress and Cancel.

use std::time::Instant;

use denial_look::gutter;
use denial_look::mobile::touch_size;
use denial_look_gpui::{Icon, color, control_fill, pressed_fill, solid};
use gpui::{AnyElement, Context, FontWeight, IntoElement, div, list, prelude::*, px};

use denial_markup_kit::ui::icons::{Glyph, glyph};
use denial_markup_kit::ui::options::pill_fill;

use super::app::Editor;
use super::output::{ShareKind, job};
use crate::media::export::{Job, Kind, estimate_bytes, estimate_seconds};
use crate::timeline::clock;

/// As the editor's own sheets: the rows reach the sheet's sides.
fn side() -> f32 {
    gutter() + 20.0
}
fn row_space() -> f32 {
    gutter()
}
const ROWS_SHOWN: f32 = 5.5;

/// A size as the line says it: "about 1.5 MB".
pub fn size_words(bytes: u64) -> String {
    let mb = bytes as f64 / 1e6;
    if mb >= 10.0 {
        format!("about {} MB", mb.round() as u64)
    } else if mb >= 1.0 {
        format!("about {mb:.1} MB")
    } else {
        format!("about {} kB", ((bytes as f64 / 1e3).round() as u64).max(1))
    }
}

/// The line under Video / GIF: the length, the sound, an estimated size,
/// and whether the save is at once or takes time.
pub fn share_line(job: &Job) -> String {
    let length = clock(job.length());
    let sound = match (job.kind, job.info.sound, job.sound) {
        (Kind::Video, true, true) => format!("{length} with sound"),
        (Kind::Video, true, false) => format!("{length}, sound off"),
        _ => format!("{length}, no sound"),
    };
    let speed = if job.encodes() { format!("Takes about {} s.", estimate_seconds(job).round().max(1.0) as u64) } else { "Saves at once.".to_owned() };
    format!("{sound}, {}. {speed}", size_words(estimate_bytes(job)))
}

/// Video or GIF: two choices in one control.
fn kind_switch(editor: &Editor, cx: &mut Context<Editor>) -> impl IntoElement {
    let look = &editor.look;
    let choice = |kind: ShareKind, label: &'static str| {
        let on = editor.host.share_kind == kind;
        div()
            .id(label)
            .flex_1()
            .h(px(touch_size() - 8.0))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(15.))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .text_color(solid(if on { look.palette.foreground } else { look.palette.secondary }))
            .when(on, |choice| choice.bg(pill_fill(look)))
            .child(label)
            .on_click(cx.listener(move |editor, _, _, cx| {
                cx.stop_propagation();
                if editor.host.share_kind != kind {
                    editor.host.share_kind = kind;
                    // Other apps take the other type.
                    editor.apps = None;
                    editor.scan_apps(cx);
                    cx.notify();
                }
            }))
    };
    div().h(px(touch_size())).p(px(4.)).rounded_full().bg(control_fill(look)).flex().gap(px(4.)).child(choice(ShareKind::Video, "Video")).child(choice(ShareKind::Gif, "GIF"))
}

pub fn share_body(editor: &Editor, cx: &mut Context<Editor>) -> AnyElement {
    let look = &editor.look;
    let secondary = solid(look.palette.secondary);
    let gif = editor.host.share_kind == ShareKind::Gif;
    let line = job(editor, editor.host.share_kind.kind(), Default::default()).map(|job| share_line(&job)).unwrap_or_default();
    let rows: Option<AnyElement> = match &editor.apps {
        Some(apps) if apps.is_empty() => Some(
            div()
                .h(px(touch_size()))
                .flex()
                .items_center()
                .text_size(px(15.))
                .text_color(secondary)
                .child(if gif { "No app here opens GIFs" } else { "No app here opens videos" })
                .into_any_element(),
        ),
        Some(apps) => {
            let height = (apps.len() as f32).min(ROWS_SHOWN) * (touch_size() + row_space());
            Some(list(editor.share_list.clone(), cx.processor(|editor: &mut Editor, ix: usize, _, cx| editor.app_row(ix, cx))).mx(px(-side())).h(px(height)).into_any_element())
        }
        None => None,
    };
    div()
        .flex()
        .flex_col()
        .gap(px(row_space()))
        .child(editor.sheet_title("Share"))
        .child(kind_switch(editor, cx))
        .child(div().text_size(px(14.)).text_color(secondary).child(line))
        .child(
            editor
                .sheet_row("copy-clip")
                .mx(px(-side()))
                .child(glyph(Glyph::Shared(Icon::Copy), 24.0, secondary))
                .child(if gif { "Copy GIF" } else { "Copy video" })
                .on_click(cx.listener(|editor, _, _, cx| super::output::share_copy(editor, cx))),
        )
        .children(rows)
        .child(editor.sheet_buttons(false, cx))
        .into_any_element()
}

/// "Saving video" or "Making GIF": a bar that fills with the frames
/// written, the time left, and Cancel.
pub fn saving_body(editor: &Editor, cx: &mut Context<Editor>) -> AnyElement {
    let look = &editor.look;
    let Some(saving) = &editor.host.saving else {
        return div().into_any_element();
    };
    let share = saving.progress.share();
    div()
        .flex()
        .flex_col()
        .gap(px(row_space()))
        .child(editor.sheet_title(if saving.kind == Kind::Gif { "Making GIF" } else { "Saving video" }))
        .child(
            // The accent is ✓ Done's alone: the bar fills in the foreground.
            div().mt(px(8.)).h(px(6.)).rounded_full().bg(control_fill(look)).child(div().h_full().w(gpui::relative(share)).rounded_full().bg(solid(look.palette.foreground))),
        )
        .child(div().text_size(px(14.)).text_color(solid(look.palette.secondary)).child(saving.left(Instant::now())))
        .child(
            div()
                .id("cancel-save")
                .mt(px(14.))
                .h(px(touch_size()))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .bg(control_fill(look))
                .active(|button| button.bg(pressed_fill(look)))
                .child("Cancel")
                .on_click(cx.listener(|editor, _, _, _| super::output::cancel(editor))),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compose::Scene;
    use crate::media::probe::Info;
    use denial_markup_kit::doc::{Mark, Shape};

    fn job(kind: Kind) -> Job {
        Job {
            source: "a.mp4".into(),
            target: "b.mp4".into(),
            info: Info { width: 1216, height: 2688, frames: (0..420).map(|n| n as f64 / 30.0).collect(), length: 14.0, sound: true, untagged: false, bytes: 1_500_000 },
            kept: [0.0, 14.0],
            sound: true,
            crop: None,
            scene: Scene { marks: Vec::new(), spans: Default::default(), px_per_lp: 2.0, font: None },
            kind,
        }
    }

    #[test]
    fn the_line_says_the_length_the_sound_the_size_and_the_wait() {
        let mut video = job(Kind::Video);
        assert_eq!(share_line(&video), "0:14 with sound, about 1.5 MB. Saves at once.");
        video.sound = false;
        video.kept = [2.0, 9.0];
        assert_eq!(share_line(&video), "0:07, sound off, about 750 kB. Saves at once.");
        video.info.sound = false;
        video.scene.marks.push(Mark { id: 1, color: 0, shape: Shape::Arrow { a: [0.0, 0.0], b: [9.0, 9.0], width: 4.0 } });
        assert_eq!(share_line(&video), "0:07, no sound, about 750 kB. Takes about 2 s.");
        assert_eq!(share_line(&job(Kind::Gif)), "0:14, no sound, about 2.4 MB. Takes about 1 s.");
    }

    #[test]
    fn sizes_read_in_the_unit_that_fits() {
        assert_eq!(size_words(180_000_000), "about 180 MB");
        assert_eq!(size_words(1_540_000), "about 1.5 MB");
        assert_eq!(size_words(40_000), "about 40 kB");
    }
}
