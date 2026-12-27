//! Every text field there is, so that each takes the look when it changes.
//! A field keeps the colours it was made with until it is told of others;
//! GPUI says when one is made, so none has to be named here, and a new one
//! cannot be left out.

use std::cell::RefCell;
use std::rc::Rc;

use denial_look::Look;
use denial_look_gpui::input::TextInput;
use gpui::{App, Subscription, WeakEntity};

pub(super) struct Fields {
    made: Rc<RefCell<Vec<WeakEntity<TextInput>>>>,
    _watch: Subscription,
}

impl Fields {
    /// Knows every field made from here on: call it before the first.
    pub(super) fn gather(cx: &mut App) -> Self {
        let made = Rc::<RefCell<Vec<_>>>::default();
        let into = made.clone();
        let watch = cx.observe_new::<TextInput>(move |_, _, cx| {
            into.borrow_mut().push(cx.weak_entity());
        });
        Self {
            made,
            _watch: watch,
        }
    }

    /// Gives every field that is still there the colours of `look`.
    pub(super) fn restyle(&self, look: &Look, cx: &mut App) {
        self.made
            .borrow_mut()
            .retain(|field| field.upgrade().is_some());
        let fields: Vec<_> = self.made.borrow().clone();
        for field in fields.iter().filter_map(WeakEntity::upgrade) {
            field.update(cx, |field, cx| field.restyle(look, cx));
        }
    }
}

#[cfg(test)]
#[path = "fields_tests.rs"]
mod tests;
