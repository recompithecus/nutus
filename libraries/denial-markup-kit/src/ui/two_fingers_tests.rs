//! Fingers on a real editor, in GPUI's test window and through its own touch
//! recognition: what a second finger does to the first one's drawing, and
//! how two of them carry the picture.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{Entity, TestAppContext, TestBackgroundExecutorExt, TouchEvent, TouchId, TouchPhase, VisualTestContext, point, px, size};
use image::RgbaImage;

use super::super::editor::Editor;
use super::super::host::Host;
use super::super::render::Leave;
use crate::apps::App;
use crate::cli::Args;
use crate::doc::Shape;
use crate::geom::Pt;
use crate::plan::{K, Plan};

struct Still;

type E<'a> = &'a mut Editor<Still>;
type C<'a, 'b> = &'a mut gpui::Context<'b, Editor<Still>>;

impl Host for Still {
    const NAME: &'static str = "Still";
    const STATE: &'static str = "denial-markup-test";
    const DESKTOP_ID: &'static str = "test.desktop";
    type Opened = ();

    fn plan(&self, w: f32, h: f32, editing_text: bool, k: &K) -> Plan {
        crate::plan::plan(w, h, editing_text, k)
    }
    fn decode(_: &Path) -> Result<(RgbaImage, ()), String> {
        Ok((RgbaImage::from_pixel(1000, 1000, image::Rgba([90, 120, 150, 255])), ()))
    }
    fn copy(_: E, _: C) {}
    fn save(_: E, _: C) {}
    fn done(editor: E, cx: C) {
        editor.leave(Leave::Done, cx);
    }
    fn share_to(_: E, _: App, _: C) {}
}

/// An editor on a picture, at its fit, in a phone's window.
fn open(cx: &mut TestAppContext) -> (Entity<Editor<Still>>, VisualTestContext) {
    cx.executor().allow_parking();
    let (editor, mut cx) =
        cx.add_window_view(|window, cx| Editor::new(Still, Args::default(), PathBuf::from("/nonexistent/still.png"), 0.0, false, window, cx));
    cx.simulate_resize(size(px(400.), px(800.)));
    for _ in 0..200 {
        cx.run_until_parked_with_frame();
        if editor.read_with(&cx, |editor, _| editor.ready() && editor.plan.canvas.w > 0.0) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    editor.update(&mut cx, |editor, _| {
        assert!(editor.ready(), "the picture never opened");
        // The picture is there at once, not coming in.
        editor.view_tween = None;
        // No draft of a test.
        editor.left = true;
    });
    cx.run_until_parked_with_frame();
    (editor, cx)
}

fn touch(cx: &mut VisualTestContext, finger: u64, phase: TouchPhase, [x, y]: Pt) {
    cx.simulate_event(TouchEvent { id: TouchId(finger), phase, position: point(px(x), px(y)), ..Default::default() });
    cx.run_until_parked();
}

/// The canvas's middle, window u.
fn middle(editor: &Entity<Editor<Still>>, cx: &VisualTestContext) -> Pt {
    editor.read_with(cx, |editor, _| {
        let c = editor.canvas_rect();
        [c.x + c.w / 2.0, c.y + c.h / 2.0]
    })
}

/// One finger draws from `from`, `steps` times 10 u to the right.
fn draw(cx: &mut VisualTestContext, [x, y]: Pt, steps: usize) {
    touch(cx, 1, TouchPhase::Started, [x, y]);
    for step in 1..=steps {
        touch(cx, 1, TouchPhase::Moved, [x + 10.0 * step as f32, y]);
    }
}

/// The points of each stroke.
fn strokes(editor: &Entity<Editor<Still>>, cx: &VisualTestContext) -> Vec<Vec<Pt>> {
    editor.read_with(cx, |editor, _| {
        let points = |mark: &crate::doc::Mark| match &mark.shape {
            Shape::Pen { pts, .. } => pts.clone(),
            other => panic!("not a stroke: {other:?}"),
        };
        editor.doc.marks.iter().map(points).collect()
    })
}

#[gpui::test]
fn a_second_finger_keeps_the_stroke_and_undo_takes_back_that_stroke(cx: &mut TestAppContext) {
    let (editor, mut cx) = open(cx);
    let [x, y] = middle(&editor, &cx);
    // A stroke from before, which Undo must leave alone.
    draw(&mut cx, [x - 60.0, y - 60.0], 6);
    touch(&mut cx, 1, TouchPhase::Ended, [x, y - 60.0]);
    let first = strokes(&editor, &cx);
    assert_eq!(first.len(), 1);

    draw(&mut cx, [x - 60.0, y], 6);
    std::thread::sleep(super::TOGETHER + Duration::from_millis(20));
    let drawn = editor.read_with(&cx, |editor, _| editor.live.clone()).expect("a stroke under way");
    touch(&mut cx, 2, TouchPhase::Started, [x + 40.0, y + 80.0]);
    let both = strokes(&editor, &cx);
    assert_eq!(both.len(), 2, "the stroke drawn so far is kept");
    assert_eq!(both[0], first[0]);
    let Shape::Pen { pts, .. } = &drawn.shape else { panic!("a pen draws") };
    assert_eq!(&both[1], pts, "as far as it came");
    editor.read_with(&cx, |editor, _| assert!(editor.gesture.is_none() && editor.live.is_none() && editor.fingers.is_some()));

    // The two fingers zoom from there on, and draw nothing.
    let before = editor.read_with(&cx, |editor, _| editor.view.s);
    touch(&mut cx, 2, TouchPhase::Moved, [x + 100.0, y + 200.0]);
    assert!(editor.read_with(&cx, |editor, _| editor.view.s) > before);
    touch(&mut cx, 2, TouchPhase::Ended, [x + 100.0, y + 200.0]);
    touch(&mut cx, 1, TouchPhase::Moved, [x - 80.0, y]);
    touch(&mut cx, 1, TouchPhase::Ended, [x - 80.0, y]);
    assert_eq!(strokes(&editor, &cx), both);

    editor.update(&mut cx, |editor, cx| editor.undo(cx));
    assert_eq!(strokes(&editor, &cx), first, "Undo takes back exactly that stroke");
    editor.update(&mut cx, |editor, cx| editor.redo(cx));
    assert_eq!(strokes(&editor, &cx), both);
}

#[gpui::test]
fn two_fingers_that_land_together_leave_no_stroke(cx: &mut TestAppContext) {
    let (editor, mut cx) = open(cx);
    let [x, y] = middle(&editor, &cx);
    touch(&mut cx, 1, TouchPhase::Started, [x - 50.0, y]);
    touch(&mut cx, 1, TouchPhase::Moved, [x - 46.0, y]);
    touch(&mut cx, 2, TouchPhase::Started, [x + 50.0, y]);
    touch(&mut cx, 2, TouchPhase::Moved, [x + 90.0, y]);
    touch(&mut cx, 2, TouchPhase::Ended, [x + 90.0, y]);
    touch(&mut cx, 1, TouchPhase::Ended, [x - 46.0, y]);
    assert!(strokes(&editor, &cx).is_empty());
    assert!(!editor.read_with(&cx, |editor, _| editor.doc.can_undo()));
}

#[gpui::test]
fn a_stroke_the_system_takes_is_undone(cx: &mut TestAppContext) {
    let (editor, mut cx) = open(cx);
    let [x, y] = middle(&editor, &cx);
    draw(&mut cx, [x - 60.0, y], 6);
    std::thread::sleep(super::TOGETHER + Duration::from_millis(20));
    touch(&mut cx, 1, TouchPhase::Cancelled, [x, y]);
    assert!(strokes(&editor, &cx).is_empty());
    editor.read_with(&cx, |editor, _| assert!(editor.gesture.is_none() && editor.live.is_none() && !editor.doc.can_undo()));
}

#[gpui::test]
fn two_fingers_carry_the_picture_and_it_settles_when_they_lift(cx: &mut TestAppContext) {
    let (editor, mut cx) = open(cx);
    let [x, y] = middle(&editor, &cx);
    let fit = editor.read_with(&cx, |editor, _| editor.view);
    touch(&mut cx, 1, TouchPhase::Started, [x - 50.0, y]);
    touch(&mut cx, 2, TouchPhase::Started, [x + 50.0, y]);
    let under = fit.to_img([x, y]);
    // Both go down by 60 and come 20 apart on each side.
    touch(&mut cx, 1, TouchPhase::Moved, [x - 70.0, y + 60.0]);
    touch(&mut cx, 2, TouchPhase::Moved, [x + 70.0, y + 60.0]);
    let view = editor.read_with(&cx, |editor, _| editor.view);
    assert!((view.s / fit.s - 1.4).abs() < 0.01, "{} from {}", view.s, fit.s);
    let [ux, uy] = view.to_u(under);
    assert!((ux - x).abs() < 0.5 && (uy - (y + 60.0)).abs() < 0.5, "what was between the fingers is at {ux}, {uy}");

    // Back together until it is smaller than the fit: it settles there.
    touch(&mut cx, 2, TouchPhase::Moved, [x - 20.0, y + 60.0]);
    touch(&mut cx, 2, TouchPhase::Ended, [x - 20.0, y + 60.0]);
    editor.read_with(&cx, |editor, _| {
        assert!(editor.fingers.is_none());
        assert_eq!(editor.view, editor.fit());
    });
}
