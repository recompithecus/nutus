//! The breadcrumb: the place, then each folder down to the one shown, a
//! strip whose crumbs are the strip's height to hit. Ancestors are the
//! secondary ink, the folder shown the ink; "›" stands between two. On one
//! pane the place crumb opens the places.

use gpui::{ClickEvent, Context, Div, div, prelude::*, px};

use super::FileChooser;
use super::kit::ROW;
use super::panel;
use super::places::{self, Crumb};
use super::plan::Plan;

impl FileChooser {
    pub(super) fn crumbs(&self, plan: &Plan, cx: &mut Context<Self>) -> Div {
        let kit = &self.kit;
        let crumbs = places::crumbs(&self.places, &self.at);
        let last = crumbs.len().saturating_sub(1);
        let mut strip = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .overflow_hidden()
            .whitespace_nowrap();
        for (ix, crumb) in crumbs.into_iter().enumerate() {
            if ix > 0 {
                strip = strip.child(
                    div()
                        .flex_none()
                        .text_size(px(kit.title()))
                        .font_weight(kit.regular())
                        .text_color(kit.ink3())
                        .child("\u{203a}"),
                );
            }
            strip = strip.child(self.crumb(ix, crumb, ix == last, plan, cx));
        }
        strip
    }

    fn crumb(
        &self,
        ix: usize,
        crumb: Crumb,
        here: bool,
        plan: &Plan,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let kit = &self.kit;
        let words = div()
            .relative()
            .min_w_0()
            .truncate()
            .text_size(px(kit.title()))
            .font_weight(kit.medium())
            .text_color(if here { kit.ink() } else { kit.ink2() })
            .child(crumb.name.clone());
        let base = div()
            .id(("crumb", ix))
            .relative()
            .group(ROW)
            .h(px(kit.target()))
            .flex()
            .items_center()
            .px(px(kit.half()));
        let base = if here {
            base.flex_shrink(1.).min_w_0()
        } else {
            base.flex_none()
        };
        // The place opens the places where they are not beside the folder.
        let opens_places = crumb.place && !plan.two_panes;
        if here && !opens_places {
            return base.child(words).into_any_element();
        }
        let location = crumb.location;
        base.cursor_pointer()
            .child(kit.highlight("highlight", false))
            .child(words)
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if opens_places {
                    this.open_panel(panel::Kind::Places, event.position(), window, cx);
                } else {
                    this.go(location.clone(), true, cx);
                }
            }))
            .into_any_element()
    }
}
