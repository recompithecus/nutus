use super::*;

#[test]
fn curves_start_and_end_in_place() {
    for curve in [decelerate, ease_in, ease_out_back, ease_out_cubic] {
        assert!(curve(0.0).abs() < 1e-3);
        assert!((curve(1.0) - 1.0).abs() < 1e-3);
    }
}

#[test]
fn ease_out_back_overshoots_and_ease_in_lags() {
    assert!((0.5..1.0).any_above(ease_out_back, 1.05));
    assert!(ease_in(0.3) < 0.15);
}

#[test]
fn a_shake_dies_away() {
    assert_eq!(motion::shake(0.0), 0.0);
    assert!(motion::shake(1.0).abs() < 1e-6);
    assert!(motion::shake(1.0 / 12.0) > 0.8);
}

#[test]
fn a_pulse_stays_between_its_floor_and_full_size() {
    for step in 0..100 {
        let size = motion::pulse(step as f32 * 0.05, step % 7);
        assert!((motion::PULSE_FLOOR - 1e-6..=1.0 + 1e-6).contains(&size));
    }
}

#[test]
fn a_sheet_goes_the_way_it_is_flung_else_stays_while_most_shows() {
    assert!(!motion::sheet_stays(0.9, motion::SHEET_FLICK + 1.0));
    assert!(motion::sheet_stays(0.1, -motion::SHEET_FLICK - 1.0));
    assert!(motion::sheet_stays(motion::SHEET_KEEP + 0.01, 0.0));
    assert!(!motion::sheet_stays(motion::SHEET_KEEP - 0.01, 0.0));
}

#[test]
fn a_tween_says_how_long_it_has_left() {
    let mut look = crate::Look::from_settings(&Default::default());
    look.duration_scale = 1.0;
    let tween = look.tween(300);
    let left = tween.remaining(tween.start + std::time::Duration::from_millis(100));
    assert!((left.as_secs_f32() - 0.2).abs() < 1e-3);
    assert_eq!(
        tween.remaining(tween.start + std::time::Duration::from_millis(400)),
        std::time::Duration::ZERO
    );
    look.duration_scale = 0.0;
    let still = look.tween(300);
    assert_eq!(still.remaining(still.start), std::time::Duration::ZERO);
}

trait AnyAbove {
    fn any_above(self, curve: fn(f32) -> f32, above: f32) -> bool;
}

impl AnyAbove for std::ops::Range<f32> {
    fn any_above(self, curve: fn(f32) -> f32, above: f32) -> bool {
        (0..=50)
            .any(|step| curve(self.start + (self.end - self.start) * step as f32 / 50.0) > above)
    }
}
