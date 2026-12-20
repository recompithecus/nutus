//! The breadcrumb: the place, then each folder down to the one shown, a
//! strip whose crumbs are the strip's height to hit. Ancestors are the
//! secondary ink, the folder shown the ink; "›" stands between two. On one
//! pane the place crumb opens the places. When they do not fit, the middle
//! folds into "…" and the folder's own name is cut in its middle (`fold`).

use gpui::{ClickEvent, Context, Div, Window, div, prelude::*, px};

use super::FileChooser;
use super::fold::{self, Fold};
use super::glyphs::{Glyph, Mark};
use super::kit::ROW;
use super::measure;
use super::panel::{self, Choice, Pick};
use super::places::{self, Crumb, Location};
use super::plan::{Head, Plan};

/// The crumbs' widths as last shaped, and how they fold in the room the
/// strip had.
#[derive(Default)]
pub struct Crumbs {
    /// What they were worked out for: the folder, the pane's width and
    /// the head, and the order's word.
    key: Option<(Location, i32, Head, &'static str)>,
    shaped: Option<(Location, Vec<f32>)>,
    pub fold: Option<Fold>,
    /// The folder's own name, cut to its room, when it must be.
    pub cut: Option<String>,
    /// Whether the order's word fits beside its glyph.
    pub word: bool,
}

impl FileChooser {
    /// Works out how the crumbs fold, when the folder or the room changed.
    pub(super) fn fold_crumbs(&mut self, plan: &Plan, window: &Window) {
        let key = (
            self.at.clone(),
            plan.main.round() as i32,
            plan.head,
            self.order.word(),
        );
        if self.crumbs.key.as_ref() == Some(&key) {
            return;
        }
        let crumbs = places::crumbs(&self.places, &self.at);
        let kit = &self.kit;
        let half = kit.half();
        let shaped = match &self.crumbs.shaped {
            Some((location, widths)) if *location == self.at && widths.len() == crumbs.len() => {
                widths.clone()
            }
            _ => crumbs
                .iter()
                .map(|crumb| {
                    measure::width(window, &self.font, kit.medium(), kit.title(), &crumb.name)
                        + 2.0 * half
                })
                .collect(),
        };
        let separator = measure::width(window, &self.font, kit.regular(), kit.title(), "\u{203a}");
        let ellipsis = kit.target();
        let pad = 2.0 * (plan.edge - half).max(0.0);
        let mut room = plan.main - pad;
        if plan.head == Head::Strip {
            // The close glyph and the title share the strip.
            let title = self
                .request()
                .map(|request| {
                    measure::width(
                        window,
                        &self.font,
                        kit.medium(),
                        kit.title(),
                        &request.title,
                    )
                })
                .unwrap_or(0.0);
            room -= kit.target() + title.min(plan.main * 0.3) + half;
        }
        let with_word = room - self.tools_width(plan, true, window);
        let mut word = true;
        let mut folded = fold::fold(&shaped, separator, ellipsis, with_word);
        if folded.cut.is_some() {
            // The word yields before the folder's name is cut.
            word = false;
            folded = fold::fold(
                &shaped,
                separator,
                ellipsis,
                room - self.tools_width(plan, false, window),
            );
        }
        let cut = folded.cut.and_then(|room| {
            let name = crumbs.last()?.name.as_str();
            Some(measure::middle(name, room - 2.0 * half, |text| {
                measure::width(window, &self.font, kit.medium(), kit.title(), text)
            }))
        });
        self.crumbs = Crumbs {
            key: Some(key),
            shaped: Some((self.at.clone(), shaped)),
            fold: Some(folded),
            cut,
            word,
        };
    }

    /// The folders "…" stands for, nearest first.
    pub(super) fn folded_choices(&self) -> Vec<Choice> {
        let crumbs = places::crumbs(&self.places, &self.at);
        let range = self
            .crumbs
            .fold
            .as_ref()
            .map_or(0..0, |fold| fold.folded.clone());
        crumbs
            .get(range)
            .unwrap_or_default()
            .iter()
            .rev()
            .map(|crumb| Choice {
                mark: Some(Mark::Glyph(Glyph::Folder)),
                label: crumb.name.clone(),
                value: String::new(),
                on: false,
                switch: None,
                divider: false,
                pick: Pick::Go(crumb.location.clone()),
            })
            .collect()
    }

    fn separator(&self) -> Div {
        let kit = &self.kit;
        div()
            .flex_none()
            .text_size(px(kit.title()))
            .font_weight(kit.regular())
            .text_color(kit.ink3())
            .child("\u{203a}")
    }

    pub(super) fn crumbs(&self, plan: &Plan, cx: &mut Context<Self>) -> Div {
        let crumbs = places::crumbs(&self.places, &self.at);
        let last = crumbs.len().saturating_sub(1);
        let fold = self.crumbs.fold.clone().unwrap_or(Fold {
            folded: 0..0,
            cut: None,
        });
        let mut strip = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .overflow_hidden()
            .whitespace_nowrap();
        let mut first = true;
        for (ix, crumb) in crumbs.into_iter().enumerate() {
            if fold.folded.contains(&ix) {
                if ix == fold.folded.start {
                    strip = strip.child(self.separator()).child(self.ellipsis(cx));
                }
                continue;
            }
            if !first {
                strip = strip.child(self.separator());
            }
            first = false;
            let name = match &self.crumbs.cut {
                Some(cut) if ix == last => cut.clone(),
                _ => crumb.name.clone(),
            };
            strip = strip.child(self.crumb(ix, crumb, name, ix == last, plan, cx));
        }
        strip
    }

    /// "…": the folded folders, one tap away.
    fn ellipsis(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let kit = &self.kit;
        div()
            .id("folded")
            .relative()
            .group(ROW)
            .flex_none()
            .size(px(kit.target()))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_size(px(kit.title()))
            .font_weight(kit.medium())
            .text_color(kit.ink2())
            .child(kit.highlight("highlight", false))
            .child(div().relative().child("\u{2026}"))
            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                this.open_panel(panel::Kind::Folded, event.position(), window, cx);
            }))
            .into_any_element()
    }

    fn crumb(
        &self,
        ix: usize,
        crumb: Crumb,
        name: String,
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
            .child(name);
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
