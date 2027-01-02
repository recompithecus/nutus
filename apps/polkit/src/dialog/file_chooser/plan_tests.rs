use denial_look::theme::DENIAL;

use super::*;

const OPEN: Need = Need {
    choice_rows: 0,
    save: false,
    act: true,
};

/// Shell lp in app units, as the theme converts them.
fn lp(value: f32) -> f32 {
    denial_look::Metric::shell(value, value).touch
}

fn at(width: f32, height: f32, input: Input) -> Plan {
    plan(lp(width), lp(height), input, OPEN, &DENIAL)
}

#[test]
fn places_stand_beside_the_folder_from_the_two_pane_width_and_height() {
    assert!(at(760.0, 1000.0, Input::Touch).two_panes);
    assert!(!at(759.0, 1000.0, Input::Touch).two_panes);
    assert!(at(760.0, 420.0, Input::Touch).two_panes);
    assert!(!at(760.0, 419.0, Input::Touch).two_panes);
    assert!(at(632.0, 300.0, Input::Pointer).two_panes);
    assert!(!at(631.0, 300.0, Input::Pointer).two_panes);
    assert!(!at(632.0, 299.0, Input::Pointer).two_panes);
    // The side list takes its share, between its least and most.
    let turned = at(1344.0, 531.0, Input::Touch);
    assert!((turned.side - lp(403.0)).abs() < 1.0);
    let desk = at(880.0, 600.0, Input::Pointer);
    assert!((desk.side - lp(232.0)).abs() < 0.01);
    assert!((desk.main + desk.side - lp(880.0)).abs() < 0.01);
}

#[test]
fn a_short_surface_puts_the_head_in_the_strip() {
    assert_eq!(at(608.0, 560.0, Input::Touch).head, Head::Bar);
    assert_eq!(at(608.0, 559.0, Input::Touch).head, Head::Strip);
    assert_eq!(at(880.0, 360.0, Input::Pointer).head, Head::Bar);
    assert_eq!(at(880.0, 359.0, Input::Pointer).head, Head::Strip);
}

#[test]
fn the_action_row_joins_a_strip_head_only_when_wide() {
    assert!(at(1100.0, 300.0, Input::Touch).foot_inline);
    assert!(!at(1099.0, 300.0, Input::Touch).foot_inline);
    assert!(!at(1344.0, 600.0, Input::Touch).foot_inline);
    assert!(at(900.0, 320.0, Input::Pointer).foot_inline);
    assert!(!at(899.0, 320.0, Input::Pointer).foot_inline);
    let none = plan(
        lp(1344.0),
        lp(236.0),
        Input::Touch,
        Need::default(),
        &DENIAL,
    );
    assert!(!none.foot_inline);
}

/// The plan whose folder content is `content` lp wide, on one pane (too
/// short for two), at whichever edge that width takes.
fn with_content(content: f32, height: f32, input: Input) -> Plan {
    [at(1000.0, height, input).edge, at(10.0, height, input).edge]
        .into_iter()
        .map(|edge| plan(lp(content) + 2.0 * edge, lp(height), input, OPEN, &DENIAL))
        .find(|plan| (plan.content - lp(content)).abs() < 0.01)
        .expect("a width with that content")
}

#[test]
fn rows_grow_columns_from_a_wide_content() {
    assert!(with_content(720.0, 400.0, Input::Touch).columns);
    assert!(!with_content(719.0, 400.0, Input::Touch).columns);
    assert!(with_content(520.0, 200.0, Input::Pointer).columns);
    assert!(!with_content(519.0, 200.0, Input::Pointer).columns);
}

#[test]
fn tiles_share_the_width_at_their_least_size() {
    let content_at = |content: f32| with_content(content, 400.0, Input::Touch);
    assert_eq!(content_at(528.0).tile_columns, 4);
    assert_eq!(content_at(527.0).tile_columns, 3);
    // Never fewer than two.
    assert_eq!(content_at(100.0).tile_columns, 2);
    let plan = content_at(564.0);
    assert!((plan.tile * plan.tile_columns as f32 - plan.content).abs() < 0.01);
}

#[test]
fn choices_fold_past_their_share_of_the_height() {
    let row = row_height(&DENIAL, Input::Touch);
    let need = |rows| Need {
        choice_rows: rows,
        save: true,
        act: true,
    };
    // Three rows fit in a height of 3 rows / 0.4, not in one a little less.
    let height = 3.0 * row / CHOICES_SHARE.touch;
    assert!(!plan(lp(608.0), height, Input::Touch, need(3), &DENIAL).choices_fold);
    assert!(plan(lp(608.0), height - 1.0, Input::Touch, need(3), &DENIAL).choices_fold);
    assert!(!plan(lp(608.0), 10.0, Input::Touch, need(0), &DENIAL).choices_fold);
}
