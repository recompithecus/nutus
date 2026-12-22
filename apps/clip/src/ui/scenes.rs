//! Debug builds only: `CLIP_SCENE` names a state the editor takes once the
//! recording is open, so `tools/headless` can take stills of it and run a
//! real save without a finger. Words joined with `+` apply in order.
//!
//! The marks are placed for the mock-up's 1216 × 2688 sample; on another
//! size they scale with the picture.

use denial_markup_kit::doc::{Mark, RedactMode, Shape};
use denial_markup_kit::geom::Rect;
use denial_markup_kit::plan::{GroupId, Item};
use denial_markup_kit::ui::options::Opt;
use denial_markup_kit::style::Tool;
use denial_markup_kit::ui::sheets::Sheet;
use gpui::Context;

use super::app::{Editor, extra};
use super::output::ShareKind;

fn add(editor: &mut Editor, shape: Shape, color: usize, span: Option<[f64; 2]>, select: bool, cx: &mut Context<Editor>) {
    let id = editor.doc.new_id();
    editor.add_mark(Mark { id, color, shape }, select, cx);
    if let Some(span) = span {
        let mut extra = extra(editor);
        extra.spans.insert(id, span);
        extra.put(&mut editor.doc);
    }
}

pub fn apply(editor: &mut Editor, cx: &mut Context<Editor>) {
    let Ok(scene) = std::env::var("CLIP_SCENE") else {
        return;
    };
    let (sx, sy) = (editor.doc.width as f32 / 1216.0, editor.doc.height as f32 / 2688.0);
    let p = |x: f32, y: f32| [x * sx, y * sy];
    let lp = editor.px_per_lp();
    for word in scene.split('+') {
        match word {
            // An arrow that shows from 0:03 to 0:06.
            "arrow" | "arrow-selected" => {
                add(editor, Shape::Arrow { a: p(330.0, 1560.0), b: p(700.0, 1180.0), width: 4.0 * lp }, 0, Some([3.0, 6.0]), word == "arrow-selected", cx);
            }
            // A redaction over the whole clip.
            "redact" => add(
                editor,
                Shape::Redact { rect: Rect::new(70.0 * sx, 615.0 * sy, 560.0 * sx, 130.0 * sy), mode: RedactMode::Pixelate, strength: 1 },
                0,
                None,
                false,
                cx,
            ),
            "many" => {
                for n in 0..8 {
                    let at = n as f64 * 1.4;
                    let shape = Shape::Box { rect: Rect::new((150.0 + 90.0 * n as f32) * sx, (900.0 + 120.0 * n as f32) * sy, 200.0 * sx, 90.0 * sy), width: 4.0 * lp, filled: false };
                    add(editor, shape, n % 6, Some([at, at + 3.2]), false, cx);
                }
            }
            "trim" => {
                let mut extra = extra(editor);
                extra.trim = Some([2.0, 9.0]);
                extra.put(&mut editor.doc);
            }
            "sound-off" => super::playback::toggle_sound(editor, cx),
            "at4" => editor.host.playhead = 4.0,
            "at8" => editor.host.playhead = 8.0,
            "crop" => editor.set_tool(Tool::Crop, cx),
            // Shows, from the options group or, where they are behind it, Style.
            "shows" => match editor.plan.group(GroupId::Options).map(|group| group.rect) {
                Some(r) if !editor.plan.has(Item::Style) => {
                    let at = Rect::new(r.x + 3.0 * 48.0 + 16.0, r.y + editor.status_top + 4.0, 64.0, 48.0);
                    editor.pick(Opt::Shows, Some(at), cx);
                }
                _ => editor.act(Item::Style, cx),
            },
            "share" => editor.open_sheet(Sheet::Share, cx),
            "share-gif" => {
                editor.host.share_kind = ShareKind::Gif;
                editor.open_sheet(Sheet::Share, cx);
            }
            "text" => {
                editor.set_tool(Tool::Text, cx);
                let at = editor.view.to_u(p(300.0, 1500.0));
                editor.start_text(at, cx);
            }
            "timeline-open" => {
                editor.host.timeline_open = true;
                editor.replan();
            }
            "play" => super::playback::play(editor, cx),
            "done" => editor.done(cx),
            "back" => editor.back(cx),
            "gif" => {
                editor.host.share_kind = ShareKind::Gif;
                super::output::share_copy(editor, cx);
            }
            _ => eprintln!("denial-clip: CLIP_SCENE has no {word}"),
        }
    }
    let [a, b] = super::app::kept(editor);
    editor.host.playhead = editor.host.playhead.clamp(a, b);
    super::playback::rest(editor, cx);
    cx.notify();
}
