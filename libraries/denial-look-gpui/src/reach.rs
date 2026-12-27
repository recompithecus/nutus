//! For the tests of what a theme's lengths do to a dialog: whether what
//! answers it and what is typed into can still be hit.

use denial_look::{Input, session_input};
use gpui::{Bounds, Pixels};

/// The least a finger or a pointer hits.
#[doc(hidden)]
pub fn least_hit() -> f32 {
    match session_input() {
        Input::Touch => 48.0,
        Input::Pointer => 24.0,
    }
}

/// What is wrong with the controls of `what`, each with its name, as drawn in
/// `window`: one too small to hit, not whole in the window, or over another.
#[doc(hidden)]
pub fn out_of_reach(
    what: &str,
    drawn: &[(&str, Bounds<Pixels>)],
    window: (f32, f32),
) -> Vec<String> {
    // Layout rounds: a hair does not count.
    let hair = Pixels::from(0.01);
    let least = Pixels::from(least_hit()) - hair;
    let (right, bottom) = (Pixels::from(window.0) + hair, Pixels::from(window.1) + hair);
    let mut wrong = Vec::new();
    for (ix, (name, bounds)) in drawn.iter().enumerate() {
        let mut say = |fault: &str| {
            wrong.push(format!("{what} in {window:?}: {name} is {fault}, {bounds:?}"));
        };
        if bounds.size.height < least {
            say("too low");
        }
        if bounds.size.width < least {
            say("too narrow");
        }
        let left_and_top = bounds.left() >= -hair && bounds.top() >= -hair;
        if !left_and_top || bounds.right() > right || bounds.bottom() > bottom {
            say("out of the window");
        }
        for (other, beside) in &drawn[ix + 1..] {
            if bounds.intersects(beside) {
                say(&format!("over {other}"));
            }
        }
    }
    wrong
}

#[cfg(test)]
mod tests {
    use gpui::{point, px, size};

    use super::*;

    #[test]
    fn each_fault_is_told() {
        let at = |x: f32, y: f32, width: f32, height: f32| {
            Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
        };
        let faults = |drawn: &[(&str, Bounds<Pixels>)]| out_of_reach("a dialog", drawn, (360., 640.));
        let good = ("cancel", at(0., 592., 100., 48.));
        assert!(faults(&[good, ("answer", at(100., 592., 260., 48.))]).is_empty());
        for (fault, bounds) in [
            ("too low", at(100., 592., 100., 10.)),
            ("too narrow", at(100., 592., 10., 48.)),
            ("out of the window", at(300., 592., 100., 48.)),
            ("out of the window", at(100., -5., 100., 48.)),
        ] {
            let told = faults(&[good, ("answer", bounds)]);
            assert!(told.len() == 1 && told[0].contains(fault), "{fault}: {told:?}");
        }
        let told = faults(&[good, ("answer", at(90., 592., 100., 48.))]);
        assert!(told.len() == 1 && told[0].contains("cancel is over answer"), "{told:?}");
    }
}
