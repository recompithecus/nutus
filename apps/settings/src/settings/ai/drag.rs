//! Dragging a route by its grip: the row follows the finger 1:1, lifted,
//! and drops where its middle ended, between the rows it passed. A touch
//! on the grip claims the drag, so the page does not scroll under it, as
//! a slider claims its touch. Every row says where its middle is as it is
//! laid out, so the drop needs no row height guessed.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    Context, DispatchPhase, ElementId, HitboxBehavior, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, TouchDragEvent, TouchPhase, canvas, prelude::*,
};

use super::super::Settings;

/// A drag in progress.
pub(crate) struct Drag {
    pub task: usize,
    pub from: usize,
    pub start: f32,
    pub dy: f32,
}

/// Each route row's middle, by its place, as last laid out.
pub(super) type Middles = Rc<RefCell<Vec<f32>>>;

/// Where a row dragged from `from` by `dy` drops, given the rows' middles.
pub(super) fn target(middles: &[f32], from: usize, dy: f32) -> usize {
    let Some(&start) = middles.get(from) else {
        return from;
    };
    let now = start + dy;
    let mut to = from;
    for (ix, &mid) in middles.iter().enumerate() {
        if ix > from && now > mid {
            to = ix;
        }
        if ix < from && now < mid && to == from {
            to = ix;
        }
    }
    to
}

/// `order` with the item at `from` moved to `to`.
pub(super) fn moved<T: Clone>(order: &[T], from: usize, to: usize) -> Vec<T> {
    let mut order = order.to_vec();
    if from < order.len() && to < order.len() {
        let item = order.remove(from);
        order.insert(to, item);
    }
    order
}

impl Settings {
    /// What records a row's middle as it is laid out.
    pub(super) fn middle_probe(&self, middles: Middles, ix: usize) -> impl IntoElement {
        canvas(
            move |bounds, _, _| {
                let mut middles = middles.borrow_mut();
                if middles.len() <= ix {
                    middles.resize(ix + 1, 0.0);
                }
                middles[ix] = f32::from(bounds.center().y);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// The grip's input: takes the touch or the pointer and moves the row.
    pub(super) fn grip_input(
        &self,
        key: ElementId,
        task: usize,
        ix: usize,
        middles: Middles,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let view = cx.weak_entity();
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |_, hitbox, window, _| {
                let at = |y: Pixels| f32::from(y);
                let (touch_view, touch_hitbox, touch_middles) =
                    (view.clone(), hitbox.clone(), middles.clone());
                let _ = key.clone();
                window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    let started = event.phase == TouchPhase::Started;
                    if started && !touch_hitbox.is_hovered(window) {
                        return;
                    }
                    let done = matches!(event.phase, TouchPhase::Ended | TouchPhase::Cancelled);
                    let y = at(event.position.y);
                    let taken = touch_view.update(cx, |this, cx| {
                        if started {
                            this.drag_start(task, ix, y, cx)
                        } else {
                            this.drag_move(task, ix, y, done, &touch_middles.borrow(), cx)
                        }
                    });
                    if started && taken.unwrap_or(false) {
                        window.prevent_default();
                        cx.stop_propagation();
                    }
                });
                let down_view = view.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase.bubble()
                        && event.button == MouseButton::Left
                        && hitbox.is_hovered(window)
                    {
                        let _ = down_view.update(cx, |this, cx| {
                            this.drag_start(task, ix, at(event.position.y), cx)
                        });
                    }
                });
                let (move_view, move_middles) = (view.clone(), middles.clone());
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() && event.pressed_button == Some(MouseButton::Left) {
                        let _ = move_view.update(cx, |this, cx| {
                            this.drag_move(
                                task,
                                ix,
                                at(event.position.y),
                                false,
                                &move_middles.borrow(),
                                cx,
                            )
                        });
                    }
                });
                let up_view = view.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase.bubble() && event.button == MouseButton::Left {
                        let _ = up_view.update(cx, |this, cx| {
                            this.drag_move(
                                task,
                                ix,
                                at(event.position.y),
                                true,
                                &middles.borrow(),
                                cx,
                            )
                        });
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }

    fn drag_start(&mut self, task: usize, from: usize, y: f32, cx: &mut Context<Self>) -> bool {
        self.ai.drag = Some(Drag {
            task,
            from,
            start: y,
            dy: 0.0,
        });
        cx.notify();
        true
    }

    /// Follows the finger; on release, saves the new order.
    fn drag_move(
        &mut self,
        task: usize,
        from: usize,
        y: f32,
        done: bool,
        middles: &[f32],
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(drag) = self
            .ai
            .drag
            .as_mut()
            .filter(|d| d.task == task && d.from == from)
        else {
            return false;
        };
        drag.dy = y - drag.start;
        if done {
            let to = target(middles, from, drag.dy);
            self.ai.drag = None;
            if to != from {
                self.reorder(task, from, to, cx);
            }
        }
        cx.notify();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_drops_past_the_middles_it_crossed() {
        let middles = [10.0, 30.0, 50.0, 70.0];
        assert_eq!(target(&middles, 1, 0.0), 1);
        assert_eq!(target(&middles, 1, 25.0), 2);
        assert_eq!(target(&middles, 1, 45.0), 3);
        assert_eq!(target(&middles, 2, -25.0), 1);
        assert_eq!(target(&middles, 2, -45.0), 0);
        assert_eq!(moved(&["a", "b", "c"], 0, 2), ["b", "c", "a"]);
    }
}
