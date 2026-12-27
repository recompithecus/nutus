//! Which touches are taps. The shell takes a swipe or a long press for
//! itself and says so with `cancel_touch`; this leaves out the rest of what
//! is no tap.

use std::collections::HashMap;

/// How far a finger may stray, in logical pixels, and how long it may stay,
/// in milliseconds.
const STRAY: f64 = 12.0;
const HELD: u32 = 500;

struct Contact<S> {
    surface: S,
    at: (f64, f64),
    since: u32,
    /// The serial of the press, which lets Settings come forward.
    serial: u32,
    strayed: bool,
}

/// The fingers on the tiles, by their id. `S` names a tile.
pub struct Taps<S> {
    down: HashMap<i32, Contact<S>>,
}

impl<S: PartialEq> Taps<S> {
    pub fn new() -> Self {
        Self {
            down: HashMap::new(),
        }
    }

    pub fn press(&mut self, id: i32, surface: S, at: (f64, f64), time: u32, serial: u32) {
        let contact = Contact {
            surface,
            at,
            since: time,
            serial,
            strayed: false,
        };
        self.down.insert(id, contact);
    }

    pub fn moved(&mut self, id: i32, to: (f64, f64)) {
        if let Some(contact) = self.down.get_mut(&id) {
            let (dx, dy) = (to.0 - contact.at.0, to.1 - contact.at.1);
            contact.strayed |= dx.hypot(dy) > STRAY;
        }
    }

    /// The tile and the press's serial, when this ends a tap.
    pub fn release(&mut self, id: i32, time: u32) -> Option<(S, u32)> {
        let contact = self.down.remove(&id)?;
        let tap = !contact.strayed && time.wrapping_sub(contact.since) <= HELD;
        tap.then_some((contact.surface, contact.serial))
    }

    /// The shell took the touches on one tile.
    pub fn cancel(&mut self, surface: &S) {
        self.down.retain(|_, contact| contact.surface != *surface);
    }

    pub fn cancel_all(&mut self) {
        self.down.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pressed() -> Taps<&'static str> {
        let mut taps = Taps::new();
        taps.press(1, "tile", (50.0, 50.0), 1000, 7);
        taps
    }

    #[test]
    fn a_short_still_touch_is_a_tap_and_ends_once() {
        let mut taps = pressed();
        taps.moved(1, (55.0, 54.0));
        assert_eq!(taps.release(1, 1200), Some(("tile", 7)));
        assert_eq!(taps.release(1, 1210), None);
    }

    #[test]
    fn a_swipe_a_long_press_and_a_taken_touch_are_none() {
        let mut taps = pressed();
        taps.moved(1, (90.0, 50.0));
        taps.moved(1, (50.0, 50.0));
        assert_eq!(taps.release(1, 1200), None);

        assert_eq!(pressed().release(1, 1501), None);

        let mut taps = pressed();
        taps.press(2, "other", (0.0, 0.0), 1000, 8);
        taps.cancel(&"tile");
        assert_eq!(taps.release(1, 1100), None);
        assert_eq!(taps.release(2, 1100), Some(("other", 8)));
    }
}
