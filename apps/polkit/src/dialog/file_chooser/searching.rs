//! Search as the picker does it: the field over the places on two panes,
//! in the strip on one, and type-to-search on the desk. What it finds takes
//! the folder's place, each row saying where it is ("Pictures ›
//! Screenshots"); the crumbs come back when search ends.

use std::path::Path;

use denial_look_gpui::{Grounded, Icon};
use gpui::{ClickEvent, Context, Div, Focusable, KeyDownEvent, Window, div, prelude::*, px};

use super::FileChooser;
use super::glyphs::Mark;
use super::places::{self, Location};
use super::search;

impl FileChooser {
    /// Where search looks: the folder shown, or Home from Recent.
    pub(super) fn search_scope(&self) -> Location {
        match &self.at {
            Location::Recent => Location::Folder(self.home()),
            folder => folder.clone(),
        }
    }

    /// Puts the field up, with `text` in it, and the keyboard on it.
    pub(super) fn start_search(
        &mut self,
        text: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_panel(cx);
        self.searching = true;
        if let Some(text) = text {
            self.query.update(cx, |field, cx| field.set_text(text, cx));
        }
        let handle = self.query.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// Takes the field down and the folder back.
    pub(super) fn end_search(&mut self, cx: &mut Context<Self>) {
        if !self.searching && self.found.is_none() && self.query.read(cx).text().is_empty() {
            return;
        }
        self.searching = false;
        self.finding = None;
        self.found = None;
        self.query.update(cx, |field, cx| field.clear(cx));
        self.refresh_shown();
        cx.notify();
    }

    /// Looks again each time the words change, off the main thread; a new
    /// search drops the one before it.
    pub(super) fn query_changed(&mut self, cx: &mut Context<Self>) {
        let query = self.query.read(cx).text().trim().to_owned();
        if query.is_empty() {
            self.finding = None;
            if self.found.take().is_some() {
                self.refresh_shown();
                cx.notify();
            }
            return;
        }
        self.searching = true;
        let Some(root) = self.search_scope().folder().map(Path::to_path_buf) else {
            return;
        };
        let (hidden, clock, places) = (self.hidden, self.clock, self.places.clone());
        self.finding = Some(cx.spawn(async move |this, cx| {
            let found = cx
                .background_spawn(async move {
                    let mut found = search::search(&root, &query, hidden, clock);
                    // Each row says where it is, as Settings' results do.
                    for entry in &mut found {
                        if let Some(parent) = entry.path.parent() {
                            entry.detail =
                                places::crumbs(&places, &Location::Folder(parent.to_path_buf()))
                                    .into_iter()
                                    .map(|crumb| crumb.name)
                                    .collect::<Vec<_>>()
                                    .join(" \u{203a} ");
                        }
                    }
                    found
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.found = Some(found);
                this.refresh_shown();
                cx.notify();
            });
        }));
    }

    /// On the desk, a printable key typed anywhere starts a search with it.
    pub(super) fn type_to_search(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.kit.touch() || self.searching || self.panel.is_some() {
            return;
        }
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
            return;
        }
        let Some(text) = keystroke
            .key_char
            .clone()
            .filter(|text| text.chars().all(|c| !c.is_control()) && !text.trim().is_empty())
        else {
            return;
        };
        // Typing into the name field is not a search.
        if self.name.read(cx).focus_handle(cx).is_focused(window) {
            return;
        }
        cx.stop_propagation();
        self.start_search(Some(text), window, cx);
    }

    /// What the field says when empty: where it looks.
    pub(super) fn name_search_scope(&mut self, cx: &mut Context<Self>) {
        let placeholder = format!(
            "Search {}",
            places::folder_name(&self.places, &self.search_scope())
        );
        self.query
            .update(cx, |field, cx| field.set_placeholder(placeholder, cx));
    }

    /// The search field: the second tier, a pill, the search glyph before
    /// the words and a clear glyph after them while there are some.
    pub(super) fn search_field(&self, cx: &mut Context<Self>) -> Div {
        let kit = &self.kit;
        let height = kit.m(kit.theme().sizes.field);
        let typed = !self.query.read(cx).text().is_empty();
        let clear = typed.then(|| {
            div()
                .id("clear")
                .flex_none()
                .size(px(kit.target().min(height)))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .child(Mark::Icon(Icon::Close).draw(px(kit.glyph()), kit.tier2().secondary()))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.query.update(cx, |field, cx| field.clear(cx));
                }))
        });
        div()
            .w_full()
            .h(px(height))
            .flex()
            .items_center()
            .gap(px(kit.half()))
            .pl(px(kit.gap_glyph()))
            .rounded(px(height / 2.0))
            .grounded(kit.tier2())
            .child(Mark::Icon(Icon::Search).draw(px(kit.glyph()), kit.tier2().mark(kit.ink3())))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(self.query.clone()),
            )
            .children(clear)
    }
}
