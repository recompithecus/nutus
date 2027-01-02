use denial_ocr::chain::{Event, Read};
use denial_ocr::{AllFailed, EngineError, Line, Page};

use super::*;
use crate::plan::{K, plan};

const NPU: &str = "phone-npu/ppocrv6-small";
const CPU: &str = "phone-cpu/ppocrv6-small";

fn names() -> Vec<(String, String)> {
    vec![(NPU.into(), "This phone (NPU)".into()), (CPU.into(), "This phone (CPU)".into())]
}

/// The phase 1 fake-PII screen as the CPU read it (denial-ocr's fixture).
fn pii_lines() -> Vec<Line> {
    #[derive(serde::Deserialize)]
    struct J {
        lines: Vec<Line>,
    }
    serde_json::from_str::<J>(include_str!("../../denial-ocr/tests/fixtures/pii-sample-cpu.json")).unwrap().lines
}

fn read(lines: Vec<Line>, by: &str, display: &str) -> Read {
    Read { page: Page { lines, timing: None }, served_by: by.into(), served_by_display: display.into(), ms: 100 }
}

fn served_by_npu() -> FindState {
    let o = Outcome { result: Ok(read(pii_lines(), NPU, "This phone (NPU)")), events: Vec::new(), names: names() };
    FindState::from_outcome(&o, 1216, 2688)
}

#[test]
fn a_read_with_details_is_a_review_named_by_its_reader() {
    let s = served_by_npu();
    assert_eq!(s.phase, Phase::Review);
    assert_eq!(s.finds.len(), 7);
    assert_eq!(s.hidden(), 7);
    let (title, body) = s.words();
    assert_eq!(title, "7 found");
    assert_eq!(body, "Read by This phone (NPU). Tap a box to keep it.");
    assert!(s.panel_up());
    // Card number: 4 words, 4 padded boxes, inside the image.
    let card = s.finds.iter().find(|f| f.kind == Kind::Card).unwrap();
    assert_eq!(card.rects.len(), 4);
    assert!(card.rects.iter().all(|r| r.x >= 0.0 && r.right() <= 1216.0 && r.h > 0.0));
}

#[test]
fn a_fallback_says_why_and_who_read_it() {
    let events = vec![
        Event::Failover { from: NPU.into(), to: CPU.into(), error: EngineError::Timeout("npud busy".into()) },
        Event::Served { route: CPU.into(), ms: 1800 },
    ];
    let o = Outcome { result: Ok(read(pii_lines(), CPU, "This phone (CPU)")), events, names: names() };
    let (_, body) = FindState::from_outcome(&o, 1216, 2688).words();
    assert_eq!(body, "Read by This phone (CPU): the NPU was busy. Tap a box to keep it.");
}

#[test]
fn failure_and_nothing_found_have_their_own_words() {
    let failed = AllFailed(vec![
        (NPU.into(), EngineError::Unreachable("no socket".into())),
        (CPU.into(), EngineError::NoModel("no onnxruntime".into())),
    ]);
    let o = Outcome { result: Err(failed), events: Vec::new(), names: names() };
    let s = FindState::from_outcome(&o, 10, 10);
    assert_eq!(s.phase, Phase::Failed);
    assert_eq!(
        s.words(),
        ("Couldn't read the text".to_string(), "Tried This phone (NPU) and This phone (CPU). Draw over what to hide.".to_string())
    );
    let none = Outcome { result: Err(AllFailed(Vec::new())), events: Vec::new(), names: names() };
    assert_eq!(FindState::from_outcome(&none, 10, 10).words().1, "No reader is allowed for this. Draw over what to hide.");
    let empty = Outcome { result: Ok(read(Vec::new(), NPU, "This phone (NPU)")), events: Vec::new(), names: names() };
    let s = FindState::from_outcome(&empty, 10, 10);
    assert_eq!(s.phase, Phase::Nothing);
    assert_eq!(s.words(), ("Nothing found".to_string(), "Read by This phone (NPU). Names and addresses aren't checked.".to_string()));
    assert!(!FindState::reading("This phone (NPU)").panel_up());
}

#[test]
fn a_tap_keeps_one_and_apply_is_one_undo_step() {
    let mut s = served_by_npu();
    let ip = s.finds.iter().position(|f| f.kind == Kind::Ip).unwrap();
    let r = s.finds[ip].rects[0];
    assert!(s.toggle_at(r.centre(), 0.0));
    assert!(!s.finds[ip].on);
    assert_eq!(s.hidden(), 6);
    assert!(!s.toggle_at([-500.0, -500.0], 44.0));
    let mut doc = Doc::new(1216, 2688);
    let added = s.apply(&mut doc, RedactMode::Pixelate, 1);
    assert_eq!(added, 6);
    // Boxes: email 1, phone 2, card 4, IBAN 6, key 1, code 1 = 15 marks.
    assert_eq!(doc.marks.len(), 15);
    assert!(doc.marks.iter().all(Mark::is_redact));
    assert!(doc.step_back());
    assert!(doc.marks.is_empty(), "one undo removes them all");
    assert!(!doc.can_undo());
}

#[test]
fn a_small_box_gets_a_hit_floor() {
    let mut s = served_by_npu();
    let r = s.finds[0].rects[0];
    // Just under the box: missed without slack, hit with a 3x-height floor.
    let below = [r.centre()[0], r.bottom() + r.h * 0.5];
    assert!(!s.toggle_at(below, 0.0));
    assert!(s.toggle_at(below, r.h * 3.0));
}

const SHORT: &str = "Read by This phone (NPU). Tap a box to keep it.";
const LONG: &str = "Read by This phone (CPU): the NPU was busy. Tap a box to keep it.";

fn layout(w: f32, h: f32, body: &str) -> (Plan, PanelLayout) {
    let p = plan(w, h, false, &K::default());
    let l = panel_layout(&p, body, K::default().btn).unwrap();
    (p, l)
}

#[test]
fn bars_take_the_bottom_groups_and_grow_up_only_when_the_words_need_it() {
    // Phone portrait, 540 x 1123 u: options and tools, 528 x 118.
    let (p, l) = layout(540.0, 1123.0, SHORT);
    assert_eq!(l.shape, PanelShape::Bar);
    assert_eq!(l.cut, 0.0);
    let top = p.groups.iter().find(|g| g.id == GroupId::Top).unwrap().rect;
    assert!(l.rect.y > top.bottom());
    assert_eq!(l.canvas(p.canvas), p.canvas);
    // Narrow, 284 x 622 u: the long body takes two lines; the panel grows
    // up and the canvas gives that up at its bottom (the image refits).
    let (p, l) = layout(284.0, 622.0, LONG);
    assert!(l.cut > 10.0 && l.cut < 2.0 * BODY_LINE, "{}", l.cut);
    let c = l.canvas(p.canvas);
    assert_eq!(c.y, p.canvas.y);
    assert!((c.h - (p.canvas.h - l.cut)).abs() < 1e-3);
    assert!(c.bottom() <= l.rect.y);
}

#[test]
fn tall_rails_hold_a_rail_panel_and_short_ones_grow_a_bar_toward_the_canvas() {
    // Landscape 1195 x 469 u: tools and options rails, 124 x 457.
    let (p, l) = layout(1195.0, 469.0, SHORT);
    assert_eq!(l.shape, PanelShape::Rail);
    assert_eq!(l.canvas(p.canvas), p.canvas);
    // A strip, 1067 x 160 u: one 170 x 148 tool rail; the panel grows to a
    // bar 320 wide and the canvas starts after it.
    let (p, l) = layout(1067.0, 160.0, SHORT);
    assert_eq!(l.shape, PanelShape::Bar);
    assert!(l.left && l.rect.w == BAR_GROWN_W);
    assert!(bar_height(SHORT, l.rect.w, 48.0) <= l.rect.h);
    let c = l.canvas(p.canvas);
    assert!((c.x - (p.canvas.x + l.cut)).abs() < 1e-3);
}
