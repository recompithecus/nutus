use super::*;
const STATUS: f32 = 34. / 1.125;
fn phone() -> Tune<'static> {
    Tune {
        top: STATUS,
        bottom: GESTURE_INSET,
        ..Tune::default()
    }
}
fn desk() -> Tune<'static> {
    Tune {
        desk: true,
        mouse: true,
        ..Tune::default()
    }
}
fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.001, "{a} != {b}")
}
#[test]
fn thresholds() {
    for d in [-1., 0., 1.] {
        let at = d >= 0.;
        let below = d <= 0.;
        assert_eq!(plan(600. + d, 192., phone()).shape == Shape::Strip, at);
        assert_eq!(plan(1280., 260. + d, phone()).shape == Shape::Strip, below);
        assert_eq!(plan(240. + d, 900., phone()).shape == Shape::Tiny, below);
        assert_eq!(plan(599., 240. + d, phone()).shape == Shape::Tiny, below);
        assert_eq!(plan(796., 560. + d, phone()).meters, at);
        assert_eq!(
            plan(380. + d, 900., phone()).measure == Measure::Segments,
            at
        );
        assert_eq!(plan(720. + d, 900., phone()).table, at);
        assert_eq!(plan(1100. + d, 600., phone()).inline, at);
        assert_eq!(plan(1100., 600. + d, phone()).inline, at);
        assert_eq!(plan(800. + d, 700., desk()).wide, at);
        assert_eq!(plan(1052. + d, 700., desk()).table, at);
        assert_eq!(plan(1292. + d, 700., desk()).content_w == 960., at);
        for (t, w) in [(desk(), 1200.), (phone(), 880.)] {
            assert_eq!(plan(w + d, 360., Tune { detail: true, ..t }).side, at);
        }
        for (tree, w) in [(false, 324.), (true, 444.)] {
            assert_eq!(plan(w + d, 796., phone()).meter(tree), at);
        }
        let k = 1000. - (72. + 6. + 160. + d);
        assert_eq!(
            plan(
                996.,
                1000.,
                Tune {
                    keyboard: k,
                    ..Tune::default()
                }
            )
            .grid
            .is_none(),
            at
        );
        assert_eq!(
            plan(
                594. + d,
                360.,
                Tune {
                    keyboard: 169.,
                    ..phone()
                }
            )
            .grid
            .unwrap()
            .0 == 2,
            at
        );
    }
    assert!(
        plan(
            700.,
            900.,
            Tune {
                table_min: 680.,
                ..phone()
            }
        )
        .table
    );
}
#[test]
fn phone_zones() {
    let p = plan(360., 796., phone());
    assert_eq!(p.shape, Shape::Full);
    near(p.top, STATUS + 6.);
    near(p.content_top, STATUS + 72.);
    near(p.content_x(), 12.);
    near(p.bars, 796. - GESTURE_INSET - 52.);
    near(p.pad_bottom, GESTURE_INSET + 58.);
    near(p.zone, GESTURE_INSET);
    assert_eq!(p.row, 60.);
    assert_eq!(p.measure, Measure::Chip);
    assert!(p.meters);
    assert_eq!(EDGE_LP, 32.);
    assert_eq!(plan(796., 360., phone()).row, 48.);
}
#[test]
fn desk_page() {
    let p = plan(1280., 800., desk());
    assert!(p.wide && p.table && p.meters && !p.inline);
    assert_eq!(p.main_x, 320.);
    assert_eq!(p.row, 30.);
    assert_eq!(p.content_w, 948.);
    near(p.content_x(), 326.);
    near(p.content_top, 6.);
    near(plan(1600., 800., desk()).content_x(), 480.);
    let q = plan(
        1280.,
        800.,
        Tune {
            detail: true,
            mouse: false,
            ..desk()
        },
    );
    assert!(q.side && q.table);
    near(q.content_w, 542.);
    near(q.row, 48.);
    assert!(q.apps.len() < p.apps.len());
    near(reveal_gap(700., 0.), 252.);
    near(reveal_gap(400., 150.), 56.);
    near(
        plan(
            1280.,
            800.,
            Tune {
                contract_gap: true,
                ..desk()
            },
        )
        .content_top,
        286.,
    );
}
#[test]
fn footer() {
    for (w, h, t, f, b) in [
        (1280., 800., desk(), 60., 740.),
        (1280., 800., desk(), 9999., 400.),
        (760., 700., desk(), 50., 598.),
        (360., 796., phone(), 60., 796. - GESTURE_INSET - 52.),
    ] {
        near(plan(w, h, Tune { footer: f, ..t }).bars, b)
    }
}
#[test]
fn yield_order() {
    for order in [APPS, PROCS] {
        let mut w = NAME + Cpu.width();
        for i in 1..6 {
            w += order[i].width();
            for d in [-1., 0., 1.] {
                assert_eq!(
                    fit_columns(&order, w + d, &[]),
                    order[..i + usize::from(d >= 0.)]
                );
            }
        }
        assert_eq!(fit_columns(&order, 100., &[]), [Cpu]);
    }
    assert!(!fit_columns(&APPS, 9999., &[Gpu]).contains(&Gpu));
}
#[test]
fn keys() {
    let p = plan(
        360.,
        796.,
        Tune {
            keyboard: 304.,
            ..phone()
        },
    );
    assert!(p.grid.is_none());
    near(p.pad_bottom, 310.);
    near(p.bars, 796. - GESTURE_INSET - 52.);
    assert_eq!(
        plan(
            796.,
            360.,
            Tune {
                keyboard: 169.,
                ..phone()
            }
        )
        .grid,
        Some((2, 1))
    );
}
