//! Like Packages' Screens. Only the overlay is dirty during a sheet drag.
use super::*;
use gpui::{AnyView, StyleRefinement, WeakEntity};
pub(super) struct Layer {
    parent: WeakEntity<Tasks>,
    sheet: bool,
    pub y: f32,
}
impl Layer {
    pub fn new(sheet: bool, cx: &mut Cx) -> Entity<Self> {
        let owner = cx.entity();
        cx.new(|cx| {
            cx.observe(&owner, |_, _, cx| cx.notify()).detach();
            Self {
                parent: owner.downgrade(),
                sheet,
                y: 0.,
            }
        })
    }
    pub fn cached(entity: &Entity<Self>) -> impl IntoElement + use<> {
        AnyView::from(entity.clone()).cached(StyleRefinement::default().size_full())
    }
}
impl Render for Layer {
    fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        self.parent
            .update(cx, |v, cx| {
                if self.sheet {
                    div()
                        .relative()
                        .size_full()
                        .children(v.detail.as_ref().and_then(|k| v.sheet(k, self.y, cx)))
                } else {
                    v.content(cx)
                }
            })
            .unwrap_or_else(|_| div())
    }
}
