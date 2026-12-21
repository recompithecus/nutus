use super::*;

fn find(kind: Detail, boxes: &[(f32, f32, f32, f32)]) -> Find {
    Find { kind, label: kind.label().into(), boxes: boxes.iter().map(|&(x, y, w, h)| BoxPx { x, y, w, h }).collect() }
}

fn found(finds: Vec<Find>) -> Checked {
    Checked { status: Status::Found, finds, route: None, read_by: Some("This phone (NPU)".into()), read_ms: Some(180), skip: None }
}

#[test]
fn the_chip_folds_into_the_count_after_six_seconds() {
    let t0 = Instant::now();
    let mut s = AutoState { result: Some((Origin::Open, found(vec![find(Detail::Email, &[(1.0, 1.0, 5.0, 5.0)])]))), chip_since: Some(t0), ..Default::default() };
    assert!(s.chip_up(t0));
    assert_eq!(s.badge(t0), None);
    let later = t0 + FOLD_AFTER;
    assert!(s.chip_up(later - Duration::from_millis(1)));
    assert!(!s.chip_up(later));
    assert_eq!(s.badge(later), Some(1));
    // Review dismisses the chip at once; the count stays until they are hidden.
    s.chip_gone = true;
    assert_eq!(s.badge(t0), Some(1));
    s.clear_finds();
    assert_eq!(s.badge(later), None);
}

#[test]
fn nothing_found_shows_nothing() {
    let t0 = Instant::now();
    let mut nothing = found(vec![]);
    nothing.status = Status::Nothing;
    let s = AutoState { result: Some((Origin::Open, nothing)), chip_since: Some(t0), ..Default::default() };
    assert!(!s.chip_up(t0));
    assert_eq!(s.badge(t0 + FOLD_AFTER), None);
    let skipped = Checked { status: Status::Skipped, finds: vec![], route: None, read_by: None, read_ms: None, skip: None };
    let s = AutoState { result: Some((Origin::Open, skipped)), chip_since: Some(t0), ..Default::default() };
    assert!(!s.chip_up(t0), "a skip is silent in Markup");
}

#[test]
fn the_hidden_chip_goes_after_its_time() {
    let t0 = Instant::now();
    let s = AutoState { hidden: Some((3, t0)), ..Default::default() };
    assert_eq!(s.hidden_up(t0), Some(3));
    assert_eq!(s.hidden_up(t0 + HIDDEN_FOR), None);
}

#[test]
fn finds_under_a_redact_mark_are_not_counted_again() {
    let finds = vec![find(Detail::Email, &[(10.0, 10.0, 50.0, 10.0)]), find(Detail::Phone, &[(10.0, 40.0, 20.0, 10.0), (40.0, 40.0, 20.0, 10.0)])];
    let mut next = 0;
    let marks = marks_for(&finds[0].boxes, RedactMode::Pixelate, 1, || {
        next += 1;
        next
    });
    assert_eq!(marks.len(), 1);
    assert_eq!(uncovered(&finds, &marks), finds[1..].to_vec());
    // Half a phone number covered is still a find.
    let half = marks_for(&find(Detail::Phone, &[(10.0, 40.0, 20.0, 10.0)]).boxes, RedactMode::Blur, 1, || 9);
    assert_eq!(uncovered(&finds, &half).len(), 2);
}

#[test]
fn kinds_map_back_for_review() {
    assert_eq!(kind_of(Detail::Key), Kind::Token);
    assert_eq!(kind_of(Detail::Code), Kind::OneTimeCode);
}

#[test]
fn the_phone_sheet_matches_the_mock() {
    // asama: 408 x 906.67 lp, a phone screenshot (1224 x 2720).
    let p = sheet_plan(408.0, 906.67, 1224.0 / 2720.0);
    assert!(!p.side && !p.stacked && !p.seg_stack && !p.compact);
    assert_eq!(p.sheet_w, 408.0);
    assert_eq!(p.preview_h, 245.0);
    assert_eq!(p.preview_w, 110.0);
}

#[test]
fn the_sheet_ladder_at_its_thresholds() {
    let a = 0.45;
    // One lp either side of the side-by-side width.
    assert!(sheet_plan(SHEET_SIDE_MIN_W, 500.0, a).side);
    assert!(!sheet_plan(SHEET_SIDE_MIN_W - 1.0, 500.0, a).side);
    assert!(!sheet_plan(SHEET_SIDE_MIN_W, SIDE_MAX_H, a).side, "tall stays one column");
    assert_eq!(sheet_plan(1600.0, 500.0, a).sheet_w, SIDE_SHEET_MAX_W);
    assert_eq!(sheet_plan(700.0, 1200.0, a).sheet_w, SHEET_MAX_W);
    // Segments stack under 360 lp of inner width.
    assert!(!sheet_plan(SEGMENTS_MIN_W + 2.0 * SHEET_SIDE, 800.0, a).seg_stack);
    assert!(sheet_plan(SEGMENTS_MIN_W + 2.0 * SHEET_SIDE - 1.0, 800.0, a).seg_stack);
    // A wide picture shrinks before the words go thin, then stacks.
    let wide = sheet_plan(408.0, 906.67, 2720.0 / 1224.0);
    assert!(!wide.stacked);
    assert_eq!(wide.preview_w, 408.0 - 2.0 * SHEET_SIDE - PREVIEW_WORDS_MIN - PREVIEW_GAP);
    let narrow = sheet_plan(280.0, 700.0, 2.2);
    assert!(narrow.stacked && narrow.compact);
    assert!(narrow.preview_w <= 280.0 - 2.0 * SHEET_SIDE);
    // The preview keeps its bounds.
    assert_eq!(sheet_plan(408.0, 300.0, a).preview_h, PREVIEW_MIN);
    assert_eq!(sheet_plan(600.0, 2000.0, a).preview_h, PREVIEW_MAX);
}
