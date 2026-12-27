use denial_look::Look;

use super::*;
use crate::board::Trouble;
use crate::quota::Reading;

fn lane(remaining: u8, standing: Standing) -> Lane {
    Lane {
        id: "seven_day".into(),
        label: "7d".into(),
        remaining,
        standing,
        heat: 0.0,
        clock: "2d".into(),
        tone: Tone::Plain,
    }
}

fn s(from: f32, to: f32) -> Stretch {
    Stretch { from, to }
}

#[test]
fn a_lane_is_cut_at_an_even_spend() {
    let parts = |remaining, standing| lane_parts(&lane(remaining, standing), 2.0);
    let track = vec![s(0.0, 49.0), s(51.0, 100.0)];

    let loss = parts(81, Standing::Loss { pace: 50.0 });
    assert_eq!(loss.track, track);
    assert_eq!(loss.fill, [s(0.0, 49.0)]);
    assert_eq!((loss.surplus, loss.missing), (Some(s(51.0, 81.0)), None));

    let dry = parts(20, Standing::Dry { pace: 50.0 });
    assert_eq!(dry.fill, [s(0.0, 20.0)]);
    assert_eq!((dry.surplus, dry.missing), (None, Some(s(20.0, 49.0))));

    // A little past pace is drawn, and is no news.
    let even = parts(55, Standing::Even { pace: 50.0 });
    assert_eq!(even.fill, [s(0.0, 49.0), s(51.0, 55.0)]);
    assert_eq!((even.surplus, even.missing), (None, None));

    let unpaced = parts(30, Standing::Unpaced);
    assert_eq!(unpaced.track, [s(0.0, 100.0)]);
    assert_eq!(unpaced.fill, [s(0.0, 30.0)]);
}

#[test]
fn a_tile_s_picture_is_rounded_to_whole_pixels() {
    let tile = |width, height, scale| {
        Tile {
            width,
            height,
            scale,
        }
        .pixels()
    };
    assert_eq!(tile(496, 298, 2.0), (992, 596));
    assert_eq!(tile(237, 298, 2.25), (533, 671));
}

/// How far each picture's ink reaches: nothing may touch the inset.
#[test]
fn nothing_leaves_the_tile_at_any_size() {
    let look = Look::from_settings(&serde_json::json!({
        "appearance": { "transparencyMode": "opaque" }
    }));
    let style = Style::of(&look);
    let mut fonts = Fonts::default();
    let now = "2026-10-09T04:45:00Z".parse().unwrap();
    let much_later = "2026-10-09T07:45:00Z".parse().unwrap();
    let example = Reading::parse(include_str!("example.json")).unwrap();
    let live = Reading::parse(include_str!("../tests/fixtures/live.json")).unwrap();
    let faces = [
        Face::new(Some(&example), None, now),
        Face::new(Some(&example), Some(Trouble::Unreachable), much_later),
        Face::new(Some(&live), None, "2026-12-25T16:25:00Z".parse().unwrap()),
        Face::new(None, Some(Trouble::Unreadable), now),
    ];
    let ground = style.colours.ground.0;
    for face in faces.into_iter().flatten() {
        for (width, height) in [
            (496, 298),
            (237, 298),
            (496, 138),
            (237, 138),
            (360, 220),
            (700, 200),
        ] {
            let tile = Tile {
                width,
                height,
                scale: 1.0,
            };
            let picture = draw(&mut fonts, &style, &face, tile).unwrap();
            let edge = 3;
            for (index, pixel) in picture.pixels().iter().enumerate() {
                let (x, y) = (index as u32 % width, index as u32 / width);
                let inside =
                    (edge..width - edge).contains(&x) && (edge..height - edge).contains(&y);
                let colour = u32::from_be_bytes([0, pixel.red(), pixel.green(), pixel.blue()]);
                assert!(
                    inside || colour == ground,
                    "ink at {x},{y} of {width}x{height}: {face:?}"
                );
            }
        }
    }
}
