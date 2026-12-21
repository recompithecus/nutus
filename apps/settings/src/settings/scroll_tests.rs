//! A finger that scrolls the page from a slider leaves the slider where it
//! was, and the page scrolls. Each test draws Settings in GPUI's test
//! window, puts a finger on a slider, moves it as a scroll or a sideways
//! drag does, lifts it, and checks what Denial would keep. A sideways drag
//! and a tap on a slider still move it.

use gpui::{
    Bounds, Pixels, Point, TestAppContext, TouchEvent, TouchId, TouchPhase, VisualTestContext,
    point, px, size,
};
use serde_json::{Value, json};

use super::{Screen, Settings};
use crate::catalog;

/// What Denial keeps before each test: the style page's roundness, at
/// neither end of its range, so any move shows.
fn document() -> Value {
    json!({
        "appearance": {
            "interfaceCornerRadiusScale": 1.2,
            "windowCornerRadiusScale": 0.5,
            "transparencyMode": "glass",
        },
    })
}

/// Points both D-Bus buses at a socket that is not there, once per test
/// process, so no follower reaches the machine's services.
fn no_buses() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let nowhere = "unix:path=/nonexistent/settings-test-bus";
        // SAFETY: set before the first Settings is built, and read through
        // std::env (by zbus), whose lock orders it with other readers.
        unsafe {
            std::env::set_var("DBUS_SESSION_BUS_ADDRESS", nowhere);
            std::env::set_var("DBUS_SYSTEM_BUS_ADDRESS", nowhere);
        }
    });
}

/// Settings on the style page, `width` by `height`, with `document()`
/// kept, drawn.
fn shown(
    (width, height): (f32, f32),
    cx: &mut TestAppContext,
) -> (gpui::Entity<Settings>, &mut VisualTestContext) {
    no_buses();
    // The followers still do real I/O, which wakes the test scheduler from
    // other threads; GPUI's tests allow that with parking.
    cx.executor().allow_parking();
    let (view, cx) = cx.add_window_view(|window, cx| Settings::new(None, false, None, window, cx));
    cx.simulate_resize(size(px(width), px(height)));
    let style = Screen::Page(catalog::page("style").expect("the style page is listed"));
    view.update_in(cx, |this, window, cx| {
        this.denial.document = Some(document());
        this.open(style, window, cx);
    });
    // Lets the page's arrival finish, so what is drawn stays put.
    settle(cx);
    (view, cx)
}

/// Runs the test scheduler and draws until nothing moves.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..40 {
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(50));
    }
    cx.run_until_parked();
}

/// A tall window: every row of the style page is drawn at once.
const TALL: (f32, f32) = (430.0, 9000.0);

/// A phone's window: the style page runs past its bottom.
const PHONE: (f32, f32) = (430.0, 900.0);

/// One finger's touch at each of `points`: down at the first, moved
/// through the rest, up at the last.
fn touch(points: &[Point<Pixels>], cx: &mut VisualTestContext) {
    let last = points.len() - 1;
    for (ix, &at) in points.iter().enumerate() {
        let phase = match ix {
            0 => TouchPhase::Started,
            ix if ix == last => TouchPhase::Ended,
            _ => TouchPhase::Moved,
        };
        cx.simulate_event(TouchEvent {
            id: TouchId(1),
            phase,
            position: at,
            ..Default::default()
        });
    }
    cx.run_until_parked();
    settle(cx);
}

/// A scroll as a thumb makes it: from `start`, up the page 160 px in
/// steps, drifting 6 px sideways, as a real thumb does.
fn scroll_up_from(start: Point<Pixels>, cx: &mut VisualTestContext) {
    let points: Vec<_> = (0..=16)
        .map(|step| {
            let step = step as f32;
            start + point(px(step * 6.0 / 16.0), px(-10.0 * step))
        })
        .collect();
    touch(&points, cx);
}

/// The bounds of `selector`, which must be drawn.
fn bounds(selector: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is not drawn"))
}

/// What Denial would keep.
fn kept(view: &gpui::Entity<Settings>, cx: &mut VisualTestContext) -> Value {
    view.read_with(cx, |this, _| {
        this.denial.document.clone().expect("a document is kept")
    })
}

/// A point on a row's slider: its lower part, where the slider is, a
/// third of the way along.
fn on_slider(row: Bounds<Pixels>) -> Point<Pixels> {
    point(row.left() + row.size.width * 0.33, row.bottom() - px(20.0))
}

#[gpui::test]
fn a_scroll_from_a_slider_changes_nothing(cx: &mut TestAppContext) {
    let (view, cx) = shown(TALL, cx);
    let before = kept(&view, cx);
    scroll_up_from(on_slider(bounds("row-style.corners", cx)), cx);
    assert_eq!(
        kept(&view, cx),
        before,
        "a scroll that started on a slider moved it"
    );
}

#[gpui::test]
fn a_sideways_drag_on_a_slider_moves_it(cx: &mut TestAppContext) {
    let (view, cx) = shown(TALL, cx);
    let row = bounds("row-style.corners", cx);
    let start = on_slider(row);
    // To the slider's far end; it keeps 2, its most.
    let end = point(row.right() + px(40.0), start.y + px(4.0));
    let points: Vec<_> = (0..=12)
        .map(|step| start + (end - start) * (step as f32 / 12.0))
        .collect();
    touch(&points, cx);
    assert_eq!(
        kept(&view, cx)["appearance"]["interfaceCornerRadiusScale"],
        json!(2.0),
        "a sideways drag did not move the slider to its end"
    );
}

#[gpui::test]
fn a_tap_on_a_slider_sets_it(cx: &mut TestAppContext) {
    let (view, cx) = shown(TALL, cx);
    let row = bounds("row-style.corners", cx);
    // Near the slider's far end, inside the row's padding.
    let at = point(row.right() - px(25.0), on_slider(row).y);
    touch(&[at, at], cx);
    let kept = kept(&view, cx)["appearance"]["interfaceCornerRadiusScale"]
        .as_f64()
        .unwrap_or_default();
    assert!(
        kept > 1.9,
        "a tap at the slider's end set {kept}, not about 2"
    );
}

#[gpui::test]
fn a_scroll_from_a_slider_scrolls_the_page(cx: &mut TestAppContext) {
    let (_, cx) = shown(PHONE, cx);
    let row = bounds("row-style.accent", cx);
    let slider = bounds("row-style.windowCorners", cx);
    assert!(
        slider.bottom() < px(PHONE.1),
        "the slider is not on the first screen: {slider:?}"
    );
    scroll_up_from(on_slider(slider), cx);
    let moved = bounds("row-style.accent", cx);
    assert!(
        moved.top() < row.top() - px(100.0),
        "the page did not scroll: the accent's row went from {:?} to {:?}",
        row.top(),
        moved.top()
    );
}

#[gpui::test]
fn a_sideways_fling_on_a_slider_leaves_the_page_still(cx: &mut TestAppContext) {
    let (_, cx) = shown(PHONE, cx);
    let row = bounds("row-style.accent", cx);
    let slider = bounds("row-style.windowCorners", cx);
    let start = point(slider.right() - px(40.0), on_slider(slider).y);
    // Leftward, which GPUI would give the page as a step up it, and
    // quick, so the page would fling on after the finger lets go.
    let points: Vec<_> = (0..=6)
        .map(|step| start - point(px(40.0 * step as f32), px(0.0)))
        .collect();
    touch(&points, cx);
    assert_eq!(
        bounds("row-style.accent", cx).top(),
        row.top(),
        "a sideways drag on a slider scrolled the page"
    );
}

/// The files whose controls take a touch as it lands, and why each may:
/// a control that moves both ways cannot tell a drag from a scroll.
const CLAIM_TOUCHES: &[&str] = &[
    // The colour pads.
    "color.rs",
    // The displays' tiles, moved only while arranging.
    "output_modes/arrangement.rs",
];

#[test]
fn only_two_way_controls_take_a_touch_as_it_lands() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/settings");
    let mut found = Vec::new();
    let mut dirs = vec![root.clone()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).expect("the settings sources are there") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs")
                && path
                    .file_name()
                    .is_some_and(|name| name != "scroll_tests.rs")
                && std::fs::read_to_string(&path).is_ok_and(|text| text.contains("TouchDragEvent"))
            {
                let name = path.strip_prefix(&root).expect("under src/settings");
                found.push(name.to_string_lossy().into_owned());
            }
        }
    }
    found.sort();
    assert_eq!(
        found, CLAIM_TOUCHES,
        "a control that takes a touch as it lands changes when a scroll starts on it; \
         a one-way control takes a sideways pan instead, as `slider` does"
    );
}
