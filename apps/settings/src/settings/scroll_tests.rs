//! A finger that scrolls the page changes no setting, wherever it starts:
//! on a slider, a switch's row, a choice's row, a segmented choice, or an
//! option of a menu. Each test draws Settings in GPUI's test window, puts a
//! finger on one control, moves it up the page past the touch slop as a
//! scroll does, lifts it, and checks what Denial would keep. A sideways
//! drag and a tap on a slider still move it.

use gpui::{
    Bounds, Pixels, Point, TestAppContext, TestBackgroundExecutorExt, TouchEvent, TouchId, TouchPhase,
    VisualTestContext, point, px, size,
};
use serde_json::{Value, json};

use super::{Screen, Settings};
use crate::catalog;

/// What Denial keeps before each test: a value for every control tested,
/// none of them at an end of its range, so any move shows.
fn document() -> Value {
    json!({
        "appearance": {
            "accentSource": "custom",
            "customAccentColor": 0xFFD0BCFF_u32,
            "interfaceCornerRadiusScale": 1.2,
            "windowCornerRadiusScale": 0.5,
            "liquidAnimations": true,
            "transparencyMode": "glass",
        },
        "animations": { "durationScale": 1.0, "panelTravel": 32.0 },
    })
}

/// Points both D-Bus buses at a socket that is not there, as
/// `dialog_tests` does, so no follower reaches the machine's services,
/// and Denial's socket at a fake that answers with `document()`: without
/// one, Settings drops what it keeps every two seconds while it retries.
fn no_buses() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let nowhere = "unix:path=/nonexistent/settings-test-bus";
        let denial = super::fake_denial::start(document);
        // SAFETY: set before the first Settings is built, and read through
        // std::env (by zbus), whose lock orders it with other readers.
        unsafe {
            std::env::set_var("DBUS_SESSION_BUS_ADDRESS", nowhere);
            std::env::set_var("DBUS_SYSTEM_BUS_ADDRESS", nowhere);
            std::env::set_var("DENIAL_SOCKET", denial);
        }
    });
}

/// Whether the journal heard a line holding every one of `words`.
fn noted(words: &[&str]) -> bool {
    crate::written::heard::lines()
        .iter()
        .any(|line| words.iter().all(|word| line.contains(word)))
}

/// Settings on `screen`, `width` by `height`, with `document()` kept, drawn.
fn shown(
    screen: Screen,
    (width, height): (f32, f32),
    cx: &mut TestAppContext,
) -> (gpui::Entity<Settings>, VisualTestContext) {
    no_buses();
    let (view, mut cx) = super::test_window::open(cx);
    cx.simulate_resize(size(px(width), px(height)));
    view.update_in(&mut cx, |this, window, cx| {
        this.device_input = denial_look::Input::Touch;
        this.denial.document = Some(document());
        // Liquid animations is under the Motion disclosure.
        this.expanded_sections.insert("Motion");
        this.open(screen, window, cx);
    });
    // Lets the page's arrival finish, so what is drawn stays put.
    settle(&mut cx);
    (view, cx)
}

/// Runs the test scheduler and draws until nothing moves.
fn settle(cx: &mut VisualTestContext) {
    for _ in 0..40 {
        super::test_window::frame(cx);
        cx.update(|window, _| window.refresh());
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(50));
    }
    super::test_window::frame(cx);
}

fn style() -> Screen {
    Screen::Page(catalog::page("style").expect("the style page is listed"))
}

/// A tall window: every row of the style page is drawn at once.
const TALL: (f32, f32) = (430.0, 9000.0);

/// Between two samples of a finger, as a touchscreen takes them.
const SAMPLED: std::time::Duration = std::time::Duration::from_millis(8);

/// One finger's touch at each of `points`: down at the first, moved
/// through the rest, up at the last. Each says when it was sampled, as a
/// touchscreen's do: without, GPUI takes the speed of the fling from when the
/// host got to each, and a pause between two can turn the fling around.
fn touch(points: &[Point<Pixels>], cx: &mut VisualTestContext) {
    let last = points.len() - 1;
    // Sampled before now: GPUI takes a later time as now.
    let first = std::time::Instant::now() - SAMPLED * points.len() as u32;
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
            timestamp: Some(first + SAMPLED * ix as u32),
            ..Default::default()
        });
    }
    cx.run_until_parked();
}

/// A scroll as a thumb makes it: from `start`, up the page 160 lp in
/// steps, drifting 6 lp sideways, as a real thumb does.
fn scroll_up_from(start: Point<Pixels>, cx: &mut VisualTestContext) {
    let points: Vec<_> = (0..=16)
        .map(|step| {
            let step = step as f32;
            start + point(px(step * 6.0 / 16.0), px(-10.0 * step))
        })
        .collect();
    touch(&points, cx);
    settle(cx);
}

/// The bounds of `selector`, which must be drawn.
fn bounds(selector: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is not drawn"))
}

/// What Denial would keep, and the accent the app shows.
fn kept(view: &gpui::Entity<Settings>, cx: &mut VisualTestContext) -> (Value, u32) {
    view.read_with(cx, |this, _| {
        (
            this.denial.document.clone().expect("a document is kept"),
            this.look.chosen_accent,
        )
    })
}

/// A scroll that starts at `at` within `selector`'s row changes nothing.
fn scroll_changes_nothing(
    screen: Screen,
    selector: &'static str,
    at: impl Fn(Bounds<Pixels>) -> Point<Pixels>,
    cx: &mut TestAppContext,
) {
    let (view, ref mut cx) = shown(screen, TALL, cx);
    let before = kept(&view, cx);
    let start = at(bounds(selector, cx));
    scroll_up_from(start, cx);
    assert_eq!(
        kept(&view, cx),
        before,
        "a scroll that started on {selector} changed a setting"
    );
}

/// A point on a row's slider: its lower part, where the slider is, a
/// third of the way along.
fn on_slider(row: Bounds<Pixels>) -> Point<Pixels> {
    point(row.left() + row.size.width * 0.33, row.bottom() - px(20.0))
}

/// A point on a row: its middle, toward the end where its switch or
/// value is.
fn on_row(row: Bounds<Pixels>) -> Point<Pixels> {
    point(row.right() - px(40.0), row.center().y)
}

#[gpui::test]
fn a_scroll_from_a_slider_changes_nothing(cx: &mut TestAppContext) {
    scroll_changes_nothing(style(), "row-style.corners", on_slider, cx);
}

#[gpui::test]
fn a_scroll_from_a_colour_rail_changes_nothing(cx: &mut TestAppContext) {
    scroll_changes_nothing(Screen::AccentCustom, "row-accent.hue", on_slider, cx);
}

#[gpui::test]
fn a_scroll_from_a_switch_changes_nothing(cx: &mut TestAppContext) {
    scroll_changes_nothing(style(), "row-style.liquid", on_row, cx);
}

#[gpui::test]
fn a_scroll_from_a_choice_changes_nothing(cx: &mut TestAppContext) {
    scroll_changes_nothing(style(), "row-style.accent", on_row, cx);
}

#[gpui::test]
fn a_scroll_from_a_segmented_choice_changes_nothing(cx: &mut TestAppContext) {
    // On "Solid", which is not the one picked.
    scroll_changes_nothing(
        style(),
        "row-style.material",
        |row| point(row.right() - px(50.0), row.bottom() - px(24.0)),
        cx,
    );
}

#[gpui::test]
fn a_scroll_on_the_accent_menu_picks_nothing(cx: &mut TestAppContext) {
    let (view, ref mut cx) = shown(style(), TALL, cx);
    let before = kept(&view, cx);
    // A tap on the accent's row opens its menu there.
    let row = bounds("row-style.accent", cx);
    touch(&[on_row(row), on_row(row)], cx);
    settle(cx);
    assert!(
        view.read_with(cx, |this, _| this.dialog_is_menu()),
        "the tap did not open the accent's menu"
    );
    // A scroll that starts on the option under the finger, and one
    // that starts on the option below it.
    scroll_up_from(on_row(row), cx);
    scroll_up_from(on_row(row) + point(px(0.0), px(56.0)), cx);
    assert_eq!(
        kept(&view, cx),
        before,
        "a scroll on the menu picked a colour"
    );
}

#[gpui::test]
fn a_sideways_drag_on_a_slider_moves_it(cx: &mut TestAppContext) {
    let (view, ref mut cx) = shown(style(), TALL, cx);
    let row = bounds("row-style.corners", cx);
    let start = on_slider(row);
    // To the slider's far end; it keeps 2, its most.
    let end = point(row.right() + px(40.0), start.y + px(4.0));
    let points: Vec<_> = (0..=12)
        .map(|step| start + (end - start) * (step as f32 / 12.0))
        .collect();
    touch(&points, cx);
    settle(cx);
    let (document, _) = kept(&view, cx);
    assert_eq!(
        document["appearance"]["interfaceCornerRadiusScale"],
        json!(2.0),
        "a sideways drag did not move the slider to its end"
    );
}

#[gpui::test]
fn a_tap_on_a_slider_sets_it(cx: &mut TestAppContext) {
    let (view, ref mut cx) = shown(style(), TALL, cx);
    let row = bounds("row-style.corners", cx);
    // Past the thumb's last place, inside the row's padding: the end.
    let at = point(row.right() - px(25.0), on_slider(row).y);
    touch(&[at, at], cx);
    settle(cx);
    let (document, _) = kept(&view, cx);
    let kept = document["appearance"]["interfaceCornerRadiusScale"]
        .as_f64()
        .unwrap_or_default();
    assert!(
        kept > 1.9,
        "a tap at the slider's end set {kept}, not about 2"
    );
}

#[gpui::test]
fn a_scroll_from_a_slider_scrolls_the_page(cx: &mut TestAppContext) {
    // A phone's window: the style page runs past its bottom.
    let (_, ref mut cx) = shown(style(), (430.0, 900.0), cx);
    let row = bounds("row-style.accent", cx);
    let slider = bounds("row-style.windowCorners", cx);
    assert!(
        slider.bottom() < px(900.0),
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

/// Replay GPUI's release followed by distinct momentum events. This keeps
/// the tests independent of how fast the host samples a simulated finger.
fn pan(cx: &mut VisualTestContext, at: Point<Pixels>, phase: TouchPhase, x: f32, y: f32) {
    cx.simulate_event(gpui::ScrollEvent {
        position: at,
        delta: gpui::ScrollDelta::Pixels(point(px(x), px(y))),
        modifiers: Default::default(),
        touch_phase: phase,
        source: gpui::ScrollSource::Touch,
    });
}

fn release_slider(cx: &mut VisualTestContext) -> Point<Pixels> {
    let at = on_slider(bounds("row-style.windowCorners", cx));
    pan(cx, at, TouchPhase::Started, 40., 0.);
    pan(cx, at, TouchPhase::Ended, 10., 0.);
    at
}

#[gpui::test]
fn slider_momentum_ends_on_end_cancel_or_next_down(cx: &mut TestAppContext) {
    let (view, ref mut cx) = shown(style(), (430., 900.), cx);
    let owns = |cx: &mut VisualTestContext| view.read_with(cx, |this, _| this.slider_momentum.get());
    for phase in [TouchPhase::Ended, TouchPhase::Cancelled] {
        let at = release_slider(cx);
        assert!(owns(cx));
        pan(cx, at, phase, -10., 0.);
        assert!(!owns(cx));
    }
    let at = release_slider(cx);
    assert!(owns(cx));
    cx.simulate_event(TouchEvent {
        id: TouchId(1),
        phase: TouchPhase::Started,
        position: at,
        ..Default::default()
    });
    assert!(!owns(cx));
}

#[gpui::test]
fn a_vertical_fling_from_a_slider_keeps_scrolling_after_release(cx: &mut TestAppContext) {
    let (_, ref mut cx) = shown(style(), (430., 900.), cx);
    let at = release_slider(cx);
    pan(cx, at, TouchPhase::Started, 0., -30.);
    pan(cx, at, TouchPhase::Ended, 0., 0.);
    settle(cx);
    let before = bounds("row-style.accent", cx).top();
    pan(cx, at, TouchPhase::Moved, 0., -80.);
    settle(cx);
    assert!(bounds("row-style.accent", cx).top() < before);
}

#[gpui::test]
fn momentum_does_not_edit_a_released_slider(cx: &mut TestAppContext) {
    let (view, ref mut cx) = shown(style(), (430., 900.), cx);
    let at = release_slider(cx);
    let released = kept(&view, cx);
    pan(cx, at, TouchPhase::Moved, 100., 0.);
    pan(cx, at, TouchPhase::Ended, 40., 0.);
    settle(cx);
    assert_eq!(kept(&view, cx), released);
}

#[gpui::test]
fn a_sideways_fling_on_a_slider_leaves_the_page_still(cx: &mut TestAppContext) {
    let (_, ref mut cx) = shown(style(), (430.0, 900.0), cx);
    let row = bounds("row-style.accent", cx);
    let slider = bounds("row-style.windowCorners", cx);
    let start = point(slider.right() - px(40.0), on_slider(slider).y);
    // Leftward, which GPUI would give the page as a step up it, and
    // quick, so the page would fling on after the finger lets go.
    let points: Vec<_> = (0..=6)
        .map(|step| start - point(px(40.0 * step as f32), px(0.0)))
        .collect();
    touch(&points, cx);
    settle(cx);
    assert_eq!(
        bounds("row-style.accent", cx).top(),
        row.top(),
        "a sideways drag on a slider scrolled the page"
    );
}

/// The files whose controls take a touch as it lands, and why each may:
/// a control that moves both ways cannot tell a drag from a scroll.
const CLAIM_TOUCHES: &[&str] = &[
    // A route's grip: it moves the route up and down the order, along the
    // page's own scroll, and only from the grip.
    "ai/drag.rs",
    // The pad: the colour wheels from their pucks, and Hold to compare.
    "controls.rs",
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
         a one-way control takes a sideways pan instead, as `slider_input` does"
    );
}

/// The Colour page with a neutral grade, as Denial would give it.
fn colour_page(cx: &mut TestAppContext) -> (gpui::Entity<Settings>, VisualTestContext) {
    let page = catalog::page("color").expect("the colour page is listed");
    let (view, mut cx) = shown(Screen::Page(page), TALL, cx);
    view.update(&mut cx, |this, cx| {
        this.color.target = Some(crate::color::Target::default());
        cx.notify();
    });
    settle(&mut cx);
    (view, cx)
}

/// The grade the Colour page shows.
fn grade(view: &gpui::Entity<Settings>, cx: &mut VisualTestContext) -> crate::color::Grade {
    view.read_with(cx, |this, _| {
        this.color.target.as_ref().expect("a grade is shown").grade
    })
}

/// A point on a wheel well away from its puck, which a neutral grade
/// keeps in the middle.
fn off_the_puck(wheel: Bounds<Pixels>) -> Point<Pixels> {
    point(wheel.left() + wheel.size.width * 0.12, wheel.center().y)
}

#[gpui::test]
fn a_scroll_from_a_colour_wheel_changes_nothing(cx: &mut TestAppContext) {
    let (view, ref mut cx) = colour_page(cx);
    let before = grade(&view, cx);
    for selector in ["wheel-Lift", "wheel-Gamma", "wheel-Gain"] {
        let start = off_the_puck(bounds(selector, cx));
        scroll_up_from(start, cx);
        assert_eq!(
            grade(&view, cx),
            before,
            "a scroll that started on {selector} changed the grade"
        );
    }
}

#[gpui::test]
fn a_drag_from_the_puck_moves_it(cx: &mut TestAppContext) {
    let (view, ref mut cx) = colour_page(cx);
    let before = grade(&view, cx);
    let start = bounds("wheel-Gamma", cx).center();
    let points: Vec<_> = (0..=8)
        .map(|step| start + point(px(0.0), px(4.0 * step as f32)))
        .collect();
    touch(&points, cx);
    settle(cx);
    assert_ne!(
        grade(&view, cx),
        before,
        "a drag from the puck did not move it"
    );
}

#[gpui::test]
fn a_tap_on_a_colour_wheel_puts_the_puck_there(cx: &mut TestAppContext) {
    let (view, ref mut cx) = colour_page(cx);
    let before = grade(&view, cx);
    let at = off_the_puck(bounds("wheel-Gain", cx));
    touch(&[at, at], cx);
    settle(cx);
    assert_ne!(
        grade(&view, cx),
        before,
        "a tap on the wheel did not move the puck"
    );
}

/// Waits, in real time, for the journal to hear a line holding `words`:
/// the write goes to the fake deniald and back first.
fn wait_for_note(words: &[&str], cx: &mut VisualTestContext) -> bool {
    for _ in 0..100 {
        if noted(words) {
            return true;
        }
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    noted(words)
}

#[gpui::test]
fn a_slid_setting_is_noted_with_its_control(cx: &mut TestAppContext) {
    let (_, ref mut cx) = shown(style(), TALL, cx);
    let row = bounds("row-style.corners", cx);
    let start = on_slider(row);
    let end = point(row.right() + px(40.0), start.y);
    let points: Vec<_> = (0..=12)
        .map(|step| start + (end - start) * (step as f32 / 12.0))
        .collect();
    touch(&points, cx);
    settle(cx);
    let words = [
        "wrote appearance.interfaceCornerRadiusScale 1.2 → 2.0",
        "by \"Interface roundness\" on style",
    ];
    assert!(
        wait_for_note(&words, cx),
        "the journal did not hear the slide: {:?}",
        crate::written::heard::lines()
    );
}

#[gpui::test]
fn a_flipped_switch_is_noted_with_its_control(cx: &mut TestAppContext) {
    let (_, ref mut cx) = shown(style(), TALL, cx);
    let at = on_row(bounds("row-style.liquid", cx));
    touch(&[at, at], cx);
    settle(cx);
    let words = [
        "wrote appearance.liquidAnimations true → false",
        "by \"Liquid animations\" on style",
    ];
    assert!(
        wait_for_note(&words, cx),
        "the journal did not hear the switch: {:?}",
        crate::written::heard::lines()
    );
}
