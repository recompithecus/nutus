use super::*;
const STATUS: f32 = STATUS_STRIP / PREVIEW_SCALE;
fn phone() -> Tune {
    Tune {
        top: STATUS,
        bottom: GESTURE_INSET,
        gesture: GESTURE_INSET / PREVIEW_SCALE,
        ..Tune::default()
    }
}
fn desk() -> Tune {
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
    assert_eq!(crate::tuning::Settings::default().edge, 32);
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
                    *Widths::new(&order, &[]).at(w + d),
                    order[..i + usize::from(d >= 0.)]
                );
            }
        }
        assert_eq!(*Widths::new(&order, &[]).at(100.), [Cpu]);
    }
    assert!(!Widths::new(&APPS, &[Gpu]).at(9999.).contains(&Gpu));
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
#[test]
fn nothing_unreachable() {
    use Command::{Apps, CloseTop, Filter, Graphs, Processes, Sort, Tree};
    for (w, h, opts) in [
        (360., 796., phone()),
        (796., 360., phone()),
        (288., 800., phone()),
        (1280., 800., desk()),
        (676., 622., desk()),
        (373., 622., desk()),
        (1280., 192., phone()),
        (178., 178., phone()),
        (540., 1195., phone()),
        (1195., 540., phone()),
        (1100., 600., phone()),
    ] {
        let p = plan(w, h, opts);
        // The tree's switch shows with the tree and nowhere else.
        assert!(!p.more(false).any(|cmd| cmd == Tree), "Tree at {w}×{h}");
        let more = p.more(true).collect::<Vec<_>>();
        for cmd in [Tree, Command::Tune, Sort] {
            assert!(more.contains(&cmd), "{cmd:?} unavailable at {w}×{h}");
        }
        for view in [Apps, Processes, Graphs] {
            assert!(
                p.tabs().contains(&view) || more.contains(&view) || (view == Graphs && p.inline),
                "{view:?} at {w}×{h}"
            );
        }
        if p.shape == Shape::Tiny {
            assert!(more.contains(&Filter) && more.contains(&CloseTop));
        }
        if p.shape != Shape::Full {
            for cmd in [Apps, Processes, Graphs, Sort] {
                assert!(more.contains(&cmd));
            }
        }
    }
}
#[test]
fn strip_cells_and_key_grid_boundaries() {
    for d in [-1., 0., 1.] {
        for (width, cells) in [(826., 2), (1140., 3), (1438., 4), (1658., 5)] {
            assert_eq!(
                plan(width + d, 200., phone()).strip.unwrap().1 >= cells,
                d >= 0.,
                "{width} {d}"
            );
        }
        for (avail, rows) in [(102., 2), (156., 3)] {
            let p = plan(
                900.,
                500.,
                Tune {
                    keyboard: 500. - 72. - 6. - avail - d,
                    ..Tune::default()
                },
            );
            assert_eq!(p.grid.unwrap().1 >= rows, d >= 0.);
        }
        for (width, n) in [(594., 2), (884., 3), (1174., 4)] {
            let p = plan(
                width + d,
                360.,
                Tune {
                    keyboard: 169.,
                    ..phone()
                },
            );
            assert_eq!(p.grid.unwrap().0 >= n, d >= 0.);
        }
    }
}

fn plan(w: f32, h: f32, t: Tune) -> Plan {
    super::plan(w, h, t, &Columns::new(&[]))
}
#[test]
fn capped_rows_reuse_columns_across_resizes() {
    let cols = Columns::new(&[Gpu]);
    let a = super::plan(1195., 540., phone(), &cols);
    let b = super::plan(1200., 540., phone(), &cols);
    assert_eq!(a.row_width(), 960.);
    assert!(!a.apps.contains(&Gpu));
    assert!(Rc::ptr_eq(&a.apps, &b.apps));
}
#[test]
fn tabs_stand_on_the_shells_gesture_zone() {
    // At apps scale 1 the bar is Packages': nothing moves.
    let same = Tune {
        gesture: GESTURE_INSET,
        ..phone()
    };
    near(plan(540., 1195., same).tab_lift, 0.);
    // At 1.25 Denial draws the window a quarter larger, so 37 lp of the
    // screen are GESTURE_INSET / 1.25 of the window: the tabs come down by
    // the rest, and the bar keeps Packages' height and top edge.
    let p = plan(540., 1195., phone());
    near(p.tab_lift, GESTURE_INSET - GESTURE_INSET / PREVIEW_SCALE);
    near(p.bars, 1195. - GESTURE_INSET - TAB_BAR);
    near(p.bars, plan(540., 1195., same).bars);
    // A zone reported larger than the token never lifts the tabs.
    let more = Tune {
        gesture: 2. * GESTURE_INSET,
        ..phone()
    };
    near(plan(540., 1195., more).tab_lift, 0.);
    // No tab bar, no lift: a desk, a strip, a tiny window.
    for (w, h, t) in [
        (1280., 800., desk()),
        (1280., 192., phone()),
        (178., 178., phone()),
    ] {
        near(plan(w, h, t).tab_lift, 0.);
    }
}
