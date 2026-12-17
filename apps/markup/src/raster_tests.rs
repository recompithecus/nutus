use super::*;
use crate::doc::RedactMode;

fn canvas(width: u32, height: u32) -> Canvas {
    let base = RgbaImage::from_fn(width, height, |x, y| image::Rgba([(x * 7 % 256) as u8, (y * 11 % 256) as u8, 128, 255]));
    Canvas { base: Arc::new(base), font: None, px_per_lp: 1.0 }
}

fn mark(id: u64, color: usize, shape: Shape) -> Mark {
    Mark { id, color, shape }
}

#[test]
fn the_output_is_the_capture_at_its_own_size() {
    let c = canvas(40, 30);
    let out = to_rgba(&render(&c, &[], (0, 0, 40, 30)));
    assert_eq!(out.dimensions(), (40, 30));
    assert_eq!(&out, c.base.as_ref());
}

#[test]
fn a_crop_renders_only_its_pixels() {
    let c = canvas(40, 30);
    let out = to_rgba(&render(&c, &[], (10, 5, 20, 10)));
    assert_eq!(out.dimensions(), (20, 10));
    assert_eq!(out.get_pixel(0, 0), c.base.get_pixel(10, 5));
    assert_eq!(out.get_pixel(19, 9), c.base.get_pixel(29, 14));
}

#[test]
fn a_redaction_replaces_every_pixel_under_it_and_nothing_else() {
    let c = canvas(60, 40);
    let redact = mark(1, 0, Shape::Redact { rect: Rect::new(10.0, 10.0, 30.0, 18.0), mode: RedactMode::Pixelate, strength: 1 });
    let out = to_rgba(&render(&c, &[redact], (0, 0, 60, 40)));
    let mut same_inside = 0;
    for y in 0..40 {
        for x in 0..60 {
            let inside = (10..40).contains(&x) && (10..28).contains(&y);
            let same = out.get_pixel(x, y) == c.base.get_pixel(x, y);
            if inside && same {
                same_inside += 1;
            }
            if !inside {
                assert!(same, "changed outside at {x},{y}");
            }
        }
    }
    // A cell average can equal one of its pixels by chance, never most.
    assert!(same_inside < 30 * 18 / 10, "{same_inside} original pixels left");
}

#[test]
fn a_blur_reads_past_the_tile_edge() {
    let c = canvas(64, 64);
    let blur = mark(1, 0, Shape::Redact { rect: Rect::new(8.0, 8.0, 48.0, 48.0), mode: RedactMode::Blur, strength: 0 });
    let whole = render(&c, std::slice::from_ref(&blur), (0, 0, 64, 64));
    let tile = render_tile(&c, std::slice::from_ref(&blur), (32, 0, 32, 64));
    assert_eq!(to_rgba(&tile), image::imageops::crop_imm(&to_rgba(&whole), 32, 0, 32, 64).to_image());
}

#[test]
fn tiles_stitch_into_the_whole_image() {
    let c = canvas(64, 48);
    let marks = vec![
        mark(1, 0, Shape::Pen { pts: vec![[2.0, 2.0], [30.0, 40.0], [60.0, 10.0]], width: 4.0, straight: false }),
        mark(2, 3, Shape::Box { rect: Rect::new(20.0, 5.0, 30.0, 30.0), width: 3.0, filled: false }),
        mark(3, 1, Shape::Arrow { a: [5.0, 40.0], b: [50.0, 30.0], width: 3.0 }),
    ];
    let whole = to_rgba(&render(&c, &marks, (0, 0, 64, 48)));
    for (x, y) in [(0, 0), (32, 0), (0, 24), (32, 24)] {
        let tile = to_rgba(&render_tile(&c, &marks, (x, y, 32, 24)));
        let expected = image::imageops::crop_imm(&whole, x, y, 32, 24).to_image();
        // tiny-skia clips paths at a pixmap's edge, which can move an edge
        // pixel's anti-aliasing by a few levels in 255; a misplaced tile
        // would differ by far more.
        let worst = tile
            .pixels()
            .zip(expected.pixels())
            .flat_map(|(a, b)| a.0.iter().zip(b.0).map(|(p, q)| p.abs_diff(q)).collect::<Vec<_>>())
            .max()
            .unwrap_or(0);
        assert!(worst <= 8, "tile at {x},{y} differs by {worst}");
    }
}

#[test]
fn a_marker_crossing_itself_never_darkens() {
    let c = Canvas { base: Arc::new(RgbaImage::from_pixel(40, 40, image::Rgba([255, 255, 255, 255]))), ..canvas(1, 1) };
    // Right along y = 20 and back over itself.
    let cross = mark(1, 5, Shape::Marker { pts: vec![[5.0, 20.0], [35.0, 20.0], [5.0, 20.0]], width: 6.0, straight: false });
    let single = mark(1, 5, Shape::Marker { pts: vec![[5.0, 30.0], [35.0, 30.0]], width: 6.0, straight: true });
    let crossed = to_rgba(&render(&c, &[cross], (0, 0, 40, 40)));
    let alone = to_rgba(&render(&c, &[single], (0, 0, 40, 40)));
    let line = alone.get_pixel(20, 30).0;
    assert!(line[0] < 200, "the marker shows: {line:?}");
    assert_eq!(crossed.get_pixel(20, 20).0, line);
}

#[test]
fn a_pen_draws_its_ink_with_a_halo_under_it() {
    let c = Canvas { base: Arc::new(RgbaImage::from_pixel(40, 40, image::Rgba([255, 255, 255, 255]))), ..canvas(1, 1) };
    let pen = mark(1, 0, Shape::Pen { pts: vec![[5.0, 20.0], [35.0, 20.0]], width: 4.0, straight: false });
    let out = to_rgba(&render(&c, &[pen], (0, 0, 40, 40)));
    assert_eq!(out.get_pixel(20, 20).0, [0xFF, 0x45, 0x3A, 255]);
    // Below the stroke the halo greys the white; far away nothing changes.
    let under = out.get_pixel(20, 24).0;
    assert!(under[0] < 255 && under[1] < 255, "{under:?}");
    assert_eq!(out.get_pixel(20, 35).0, [255, 255, 255, 255]);
}

#[test]
fn half_averages_two_by_two_and_keeps_an_odd_edge() {
    let image = RgbaImage::from_fn(3, 2, |x, y| image::Rgba([(x * 100) as u8, (y * 100) as u8, 0, 255]));
    let small = half(&image);
    assert_eq!(small.dimensions(), (2, 1));
    assert_eq!(small.get_pixel(0, 0).0, [50, 50, 0, 255]);
    assert_eq!(small.get_pixel(1, 0).0, [200, 50, 0, 255]);
}

#[test]
fn nearest_upscaling_keeps_pixels_square() {
    let c = canvas(3, 2);
    let big = to_bgra(&render(&c, &[], (0, 0, 3, 2)), 4);
    assert_eq!(big.dimensions(), (12, 8));
    let [r, g, b, _] = c.base.get_pixel(2, 1).0;
    assert_eq!(big.get_pixel(8, 4).0, [b, g, r, 255]);
    assert_eq!(big.get_pixel(11, 7).0, [b, g, r, 255]);
}

#[test]
fn a_label_box_holds_the_text_drawn_in_it() {
    // The system's font, as the app finds it; a machine without one skips.
    let Some(font) = crate::font::Font::load(None) else {
        eprintln!("no font installed: skipped");
        return;
    };
    let white = RgbaImage::from_pixel(1216, 160, image::Rgba([255, 255, 255, 255]));
    let c = Canvas { base: Arc::new(white), font: Some(font), px_per_lp: 3.0 };
    for text in ["Too bright at night", "WWWW mmmm", "jiffy fjord"] {
        let label = mark(1, 0, Shape::Text { x: 40.0, y: 40.0, text: text.into(), size: 72.0, label: true, fixed_w: None });
        let b = text_of(&label, 1216.0, c.glyphs()).expect("a text box");
        let out = to_rgba(&render(&c, std::slice::from_ref(&label), (0, 0, 1216, 160)));
        // The glyphs are the dark ink on the red label.
        let ink: Vec<u32> = (0..1216).filter(|&x| (0..160).any(|y| out.get_pixel(x, y).0[0] < 128)).collect();
        let (first, last) = (*ink.first().expect("ink") as f32, *ink.last().expect("ink") as f32 + 1.0);
        assert!(first >= b.x + b.pad_x / 2.0, "{text}: ink from {first}, box from {}", b.x);
        assert!(last <= b.x + b.w - b.pad_x / 2.0, "{text}: ink to {last}, box to {}", b.x + b.w);
    }
}
