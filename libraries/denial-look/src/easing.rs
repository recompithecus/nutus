//! One-shot animations on Denial's duration scale and the curves they move on.

use std::time::Instant;

/// A one-shot animation on Denial's duration scale. With reduced motion it
/// is finished on creation, delay included.
#[derive(Clone, Copy)]
pub struct Tween {
    pub(crate) start: Instant,
    pub(crate) scale: f32,
    /// Unscaled milliseconds after `start`.
    pub(crate) delay: f32,
    pub(crate) millis: f32,
}

impl Tween {
    pub fn progress(&self, now: Instant) -> f32 {
        let span = self.millis * self.scale;
        let elapsed = now.saturating_duration_since(self.start).as_secs_f32() * 1000.0;
        if span <= 0.0 {
            // No length: done once its delay is over, at once without motion.
            return if elapsed >= self.delay * self.scale {
                1.0
            } else {
                0.0
            };
        }
        ((elapsed - self.delay * self.scale) / span).clamp(0.0, 1.0)
    }

    pub fn running(&self, now: Instant) -> bool {
        self.progress(now) < 1.0
    }

    /// How long until it ends, its delay included: zero once it has.
    pub fn remaining(&self, now: Instant) -> std::time::Duration {
        let end = (self.delay + self.millis) * self.scale;
        let elapsed = now.saturating_duration_since(self.start).as_secs_f32() * 1000.0;
        std::time::Duration::from_secs_f32((end - elapsed).max(0.0) / 1000.0)
    }

    /// A tween on this one's clock that starts `delay` milliseconds after
    /// this one does and lasts `millis`.
    pub fn segment(&self, delay: u64, millis: u64) -> Tween {
        Tween {
            delay: self.delay + delay as f32,
            millis: millis as f32,
            ..*self
        }
    }
}

/// The delay of item `index` in a stagger that starts after `first`
/// milliseconds and adds `step` per item.
pub fn stagger(first: u64, step: u64, index: usize) -> u64 {
    first + step * index as u64
}

pub fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

pub fn ease_in_cubic(t: f32) -> f32 {
    t * t * t
}

/// cubic-bezier(0.2, 0.8, 0.2, 1): quick to leave, long to settle. Islands
/// arriving on another screen move on it.
pub fn decelerate(t: f32) -> f32 {
    cubic_bezier(0.2, 0.8, 0.2, 1.0, t)
}

/// cubic-bezier(0.42, 0, 1, 1): starts slowly, leaves at full speed. Things
/// that go away go on it.
pub fn ease_in(t: f32) -> f32 {
    cubic_bezier(0.42, 0.0, 1.0, 1.0, t)
}

/// Overshoots its end by about a tenth, then settles back: things that
/// appear pop in on it.
pub fn ease_out_back(t: f32) -> f32 {
    const C1: f32 = 1.70158;
    const C3: f32 = C1 + 1.0;
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + C3 * t * t * t + C1 * t * t
}

/// The CSS curve cubic-bezier(x1, y1, x2, y2) at `t`.
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let bezier = |a: f32, b: f32, s: f32| {
        let r = 1.0 - s;
        3.0 * r * r * s * a + 3.0 * r * s * s * b + s * s * s
    };
    let t = t.clamp(0.0, 1.0);
    // x(s) rises monotonically, so halving finds the s with x(s) = t.
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..24 {
        let mid = (low + high) / 2.0;
        if bezier(x1, x2, mid) < t {
            low = mid;
        } else {
            high = mid;
        }
    }
    bezier(y1, y2, (low + high) / 2.0)
}
