use super::*;
use std::time::Duration;

fn look(scale: f32) -> Look {
    let mut look = Look::from_settings(&Default::default());
    look.duration_scale = scale;
    look
}
fn after(millis: u64) -> Instant {
    Instant::now() + Duration::from_millis(millis)
}
fn task(pid: u32) -> Row {
    Row::Task(Key::Process(pid), 0, false)
}
fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.02, "{a} != {b}")
}
fn screen(tab: Tab) -> Screen {
    Screen {
        tab,
        rows: vec![],
        targets: vec![],
        islands: vec![],
        sort: Col::Cpu,
        ascending: false,
        tree: true,
        query: String::new(),
        list: ui::list_state(0),
    }
}

#[test]
fn islands_count_from_the_top() {
    let rows = [
        Row::Summary,
        Row::Header,
        Row::Label("Open apps".into(), Values::default()),
        task(1),
        Row::Gone(Key::Process(2)),
        task(3),
        Row::Label("System".into(), Values::default()),
        task(4),
        Row::More(3, 5),
        Row::Footer,
    ];
    // The header comes with the summary, the last line with the island
    // over it; a row that is going still belongs to its island.
    assert_eq!(islands(&rows), [0, 0, 1, 1, 1, 1, 2, 2, 2, 2]);
    assert!(starts_island(&rows, 2) && starts_island(&rows, 6));
    assert!(!starts_island(&rows, 5) && !starts_island(&rows, 8));
}

#[test]
fn launch_rises_in_order_and_ends() {
    let launch = look(1.).tween(0);
    // Before its turn an island waits under its place, unseen.
    let waits = launch_rise(&launch, 3, after(100));
    near(waits.offset, motion::LAUNCH_RISE);
    near(waits.opacity, 0.);
    // The first is on its way while the fourth still waits.
    let first = launch_rise(&launch, 0, after(300));
    assert!(first.opacity > 0.5 && first.offset < motion::LAUNCH_RISE / 2.);
    let end = motion::LAUNCH_DELAY + 12 * motion::LAUNCH_STEP + motion::LAUNCH;
    assert!(launching(&launch, after(end - 20)));
    assert!(!launching(&launch, after(end + 20)));
    assert!(launch_rise(&launch, 40, after(end + 20)) == STILL);
}

#[test]
fn tabs_slide_in_their_order_and_the_pill_goes_along() {
    let turn = Turn::new(&look(1.), Tab::Graphs, false, screen(Tab::Apps));
    let (gone, come) = turn.places(after(0)).unwrap();
    near(gone, 0.);
    near(come, 1.);
    let (gone, come) = turn.places(after(motion::SLIDE - 1)).unwrap();
    near(gone, -1.);
    near(come, 0.);
    assert!(turn.places(after(motion::SLIDE + 1)).is_none());
    near(turn.pill(after(0)), 0.);
    near(turn.pill(after(motion::SLIDE)), 2.);
    assert!(turn.fading(after(10)).is_none());
    // Back the other way the screens come from the other side.
    let back = Turn::new(&look(1.), Tab::Apps, false, screen(Tab::Processes));
    let (gone, come) = back.places(after(0)).unwrap();
    near(gone, 0.);
    near(come, -1.);
}

#[test]
fn a_desk_page_fades_out_then_its_islands_rise() {
    let turn = Turn::new(&look(1.), Tab::Processes, true, screen(Tab::Apps));
    assert!(turn.places(after(10)).is_none());
    near(turn.fading(after(motion::OUT / 2)).unwrap(), 0.5);
    assert!(turn.fading(after(motion::OUT + 1)).is_none());
    near(turn.rising(0, after(motion::OUT)).opacity, 0.);
    assert!(turn.rising(0, after(motion::OUT + motion::IN + 1)) == STILL);
    // The second island comes `IN_STEP` after the first.
    assert!(
        turn.rising(1, after(motion::OUT + 60)).opacity
            < turn.rising(0, after(motion::OUT + 60)).opacity
    );
    assert!(turn.running(after(motion::OUT + motion::IN)));
}

#[test]
fn reduced_motion_ends_every_move_as_it_starts() {
    let look = look(0.);
    let now = Instant::now();
    assert!(!launching(&look.tween(0), now));
    let turn = Turn::new(&look, Tab::Graphs, false, screen(Tab::Apps));
    assert!(turn.places(now).is_none() && !turn.running(now));
    near(turn.pill(now), 2.);
    assert_eq!(turn.group(now), (0., 1.));
    assert!(Moves::sheet(Some(&look.tween(0)), now) == STILL);
}

#[test]
fn a_row_under_its_place_is_painted_by_the_row_it_is_over() {
    let from = HashMap::from([
        // Row 2 was two and a half rows under its place; row 7 one row over.
        (Key::Process(2), (150., 2)),
        (Key::Process(7), (-60., 7)),
    ]);
    let mut shift = Shift {
        clock: look(1.).tween(motion::SLIDE),
        from,
        guests: HashMap::new(),
    };
    let now = Instant::now();
    shift.host(60., now);
    // Row 5 is the first whose place is wholly under it: it paints it,
    // 30 over its own top.
    let guests = shift.guests(5);
    assert_eq!(guests.len(), 1);
    assert_eq!(guests[0].0, 2);
    near(guests[0].1, -30.);
    // A row over its place paints itself.
    assert!(shift.guests(7).is_empty() && shift.guests(8).is_empty());
    near(shift.offset(&Key::Process(7), now), -60.);
    // At the end every row is in its place and paints itself.
    let end = after(motion::SLIDE + 1);
    shift.host(60., end);
    assert!(shift.guests(5).is_empty());
    near(shift.offset(&Key::Process(2), end), 0.);
}

#[test]
fn rubber_gives_less_the_further_it_is_pulled() {
    near(rubber(0.), 0.);
    assert!(rubber(60.) > rubber(30.) && rubber(600.) > rubber(60.));
    near(rubber(60.), 14.);
    assert!(rubber(1e6) < 28.);
}

#[test]
fn a_sheet_rises_by_the_bottom_travel_and_fades_in() {
    let shown = look(1.).tween(0);
    let start = Moves::sheet(Some(&shown), after(0));
    near(start.offset, motion::BOTTOM_TRAVEL);
    near(start.opacity, 0.);
    assert!(Moves::sheet(Some(&shown), after(motion::DIM + 1)) == STILL);
    assert!(Moves::sheet(None, Instant::now()) == STILL);
}
