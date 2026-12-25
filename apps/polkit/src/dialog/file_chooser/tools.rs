//! The strip's tools at the crumbs' end: the order (its glyph and the
//! order's word, which yields first), and on one pane search. The order
//! opens a panel: the orders, then Hidden files, a switch.

use gpui::{ClickEvent, Context, Div, Stateful, Window, div, prelude::*, px};

use super::FileChooser;
use super::fs::Order;
use super::glyphs::{Glyph, Mark};
use super::kit::ROW;
use super::panel::{self, Choice, Pick};
use super::plan::Plan;
use super::store;

impl FileChooser {
    /// The order panel's options: one checked, then the hidden files'
    /// switch.
    pub(super) fn order_choices(&self) -> Vec<Choice> {
        let mut choices: Vec<Choice> = Order::ALL
            .into_iter()
            .map(|order| Choice {
                mark: None,
                label: order.label().to_owned(),
                value: String::new(),
                on: order == self.order,
                switch: None,
                divider: false,
                pick: Pick::Order(order),
            })
            .collect();
        // Saving shows folders as a list, never tiles.
        let saving = self
            .request()
            .is_some_and(|request| request.mode != super::request::Mode::Open);
        if !saving && self.found.is_none() {
            for (ix, view) in [store::View::List, store::View::Grid]
                .into_iter()
                .enumerate()
            {
                choices.push(Choice {
                    mark: None,
                    label: match view {
                        store::View::List => "List",
                        store::View::Grid => "Grid",
                    }
                    .to_owned(),
                    value: String::new(),
                    on: view == self.view,
                    switch: None,
                    divider: ix == 0,
                    pick: Pick::View(view),
                });
            }
        }
        choices.push(Choice {
            mark: None,
            label: "Hidden files".to_owned(),
            value: String::new(),
            on: false,
            switch: Some(self.hidden),
            divider: true,
            pick: Pick::Hidden,
        });
        choices
    }

    /// Takes `order` for the folder shown, and keeps it for next time.
    pub(super) fn set_order(&mut self, order: Order, cx: &mut Context<Self>) {
        self.order = order;
        if let Some(folder) = self.at.folder().map(std::path::Path::to_path_buf) {
            self.store.choose(&folder, Some(order), None);
            self.save_store(cx);
        }
        self.refresh_shown();
        cx.notify();
    }

    /// Takes `view` for the folder shown, and keeps it for next time.
    pub(super) fn set_view(&mut self, view: store::View, cx: &mut Context<Self>) {
        self.chosen_view = Some(view);
        if let Some(folder) = self.at.folder().map(std::path::Path::to_path_buf) {
            self.store.choose(&folder, None, Some(view));
            self.save_store(cx);
        }
        self.refresh_shown();
        cx.notify();
    }

    pub(super) fn toggle_hidden(&mut self, cx: &mut Context<Self>) {
        self.hidden = !self.hidden;
        self.refresh_shown();
        cx.notify();
    }

    /// Writes the store off the main thread.
    pub(super) fn save_store(&self, cx: &mut Context<Self>) {
        let (Some(path), store) = (self.store_path.clone(), self.store.clone()) else {
            return;
        };
        cx.background_spawn(async move {
            if let Err(error) = store::save(&path, &store) {
                eprintln!("denial-polkit-agent: keeping the folder's order: {error}");
            }
        })
        .detach();
    }

    fn tool(&self, id: &'static str) -> Stateful<Div> {
        let kit = &self.kit;
        div()
            .id(id)
            .relative()
            .group(ROW)
            .flex_none()
            .h(px(kit.target()))
            .min_w(px(kit.target()))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(kit.half()))
            .px(px(kit.half()))
            .cursor_pointer()
            .text_size(px(kit.body()))
            .font_weight(kit.medium())
            .text_color(kit.ink2())
            .child(kit.highlight("highlight", false))
    }

    /// The tools; `word` shows the order's word beside its glyph.
    pub(super) fn tools(&self, plan: &Plan, word: bool, cx: &mut Context<Self>) -> Div {
        let kit = &self.kit;
        let glyph = px(kit.glyph());
        let order = self
            .tool("order")
            .child(
                div()
                    .relative()
                    .child(Mark::Glyph(Glyph::Sort).draw(glyph, kit.ink2())),
            )
            .when(word, |tool| {
                tool.child(div().relative().child(self.order.word()))
            })
            .on_click(
                cx.listener(|this, event: &ClickEvent, window: &mut Window, cx| {
                    this.open_panel(panel::Kind::Order, event.position(), window, cx);
                }),
            );
        let mut tools = div()
            .flex_none()
            .h_full()
            .flex()
            .items_center()
            .children(plan.choices_fold.then(|| self.options_tool(word, cx)))
            .child(order);
        if !plan.two_panes {
            tools =
                tools.child(if self.searching {
                    self.tool("done")
                        .child(div().relative().text_color(kit.ink()).child("Done"))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.end_search(cx)))
                } else {
                    self.tool("search")
                        .child(div().relative().child(
                            Mark::Icon(denial_look_gpui::Icon::Search).draw(glyph, kit.ink2()),
                        ))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.start_search(None, window, cx)
                        }))
                });
        }
        tools
    }

    /// The tools' width, for the crumbs' room.
    pub(super) fn tools_width(&self, plan: &Plan, word: bool, window: &Window) -> f32 {
        let kit = &self.kit;
        let words = if word {
            super::measure::width(
                window,
                &self.font,
                kit.medium(),
                kit.body(),
                self.order.word(),
            ) + kit.half()
        } else {
            0.0
        };
        let order = (kit.glyph() + 2.0 * kit.half() + words).max(kit.target());
        let search = if plan.two_panes { 0.0 } else { kit.target() };
        let options = if plan.choices_fold {
            let words = if word {
                super::measure::width(window, &self.font, kit.medium(), kit.body(), "Options")
                    + kit.half()
            } else {
                0.0
            };
            (kit.glyph() + 2.0 * kit.half() + words).max(kit.target())
        } else {
            0.0
        };
        order + search + options
    }
}
