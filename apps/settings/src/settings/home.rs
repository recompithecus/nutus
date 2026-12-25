//! The home screen: the pages in one group each, the group's name over it,
//! and search over the pages and the settings on them. At rest a row is
//! its glyph and its name, with a value only for live state (the network
//! joined, Bluetooth on); a page's description is left to search, which
//! still finds it.

use denial_look_gpui::say;
use denial_look_gpui::{Icon, icon};
use gpui::{Context, Div, SharedString, Stateful, div, prelude::*, px};

use super::{Layer, Screen, Settings};
use crate::catalog::{self, Content, GROUPS, Page, Sub};

impl Settings {
    /// The home screen's parts, top to bottom: the groups, or what search
    /// finds; in one pane, the tall title and the search field first.
    pub(super) fn home(
        &self,
        selected: Option<&str>,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let mut parts = Vec::new();
        let beside = self.plan.two_panes;
        if !beside {
            if self.plan.large_title && !self.searching {
                parts.push(self.hero());
            }
            parts.push(self.search_field(layer, cx));
        }
        let query = self.search.read(cx).text().trim().to_lowercase();
        if !query.is_empty() {
            parts.extend(self.found(&query, selected, layer, cx));
            return parts;
        }
        let mut first = true;
        for group in GROUPS {
            let pages: Vec<&'static Page> = group
                .pages
                .iter()
                .filter(|page| catalog::shown(page))
                .collect();
            // A group this machine has nothing of is not listed.
            if pages.is_empty() {
                continue;
            }
            let rows = pages.into_iter().map(|page| {
                self.page_row(
                    page,
                    self.live_state(page),
                    selected == Some(page.id),
                    layer,
                    cx,
                )
            });
            parts.push(self.list_group(group.title, first && beside, rows));
            first = false;
        }
        parts
    }

    /// What a page's row says at its end: live state only, such as the
    /// network joined; nothing for a page whose state does not change.
    fn live_state(&self, page: &Page) -> Option<SharedString> {
        match page.content {
            Content::Wifi => self.wifi_summary(),
            Content::Mobile => self.mobile_summary(),
            Content::Bluetooth => self.bluetooth_summary(),
            Content::Battery => self.battery_summary(),
            _ => None,
        }
    }

    /// The tall title of a tall single pane.
    fn hero(&self) -> Div {
        let space = &self.theme().space;
        div()
            .pt(px(self.m(space.label_above)))
            .px(px(self.row_pad() - self.plan.edge.min(self.row_pad())))
            .text_size(px(self.m(self.theme().type_scale.display)))
            .line_height(gpui::relative(1.15))
            .font_weight(self.medium())
            .child(say("Settings"))
    }

    /// The search field: a tap starts searching, and a button clears it
    /// once it holds text.
    pub(super) fn search_field(&self, layer: Layer, cx: &mut Context<Self>) -> Div {
        let live = layer.live();
        let typed = !self.search.read(cx).text().is_empty();
        let glyph = icon(Icon::Search, px(self.icon_size() * 0.86), denial_look_gpui::control(&self.look).mark(self.ink3()));
        let field = self.field(glyph, &self.search).children(typed.then(|| {
            self.icon_button("end-search", Icon::Close, live, cx, |this, window, cx| {
                this.end_search(window, cx)
            })
            .mr(px(
                (self.icon_size() - self.m(self.theme().sizes.target)) / 2.0
            ))
        }));
        let field = div().id("search").flex().child(field);
        let field = if live && !self.searching {
            field.on_click(cx.listener(|this, _, window, cx| this.start_search(window, cx)))
        } else {
            field
        };
        div().child(field)
    }

    /// `rows` in a group named `label`. In the list beside a page the first
    /// group's name sits at the list's top.
    fn list_group(
        &self,
        label: impl Into<SharedString>,
        first: bool,
        rows: impl Iterator<Item = impl IntoElement>,
    ) -> Div {
        let group = rows.fold(self.list_fill(), |group, row| group.child(row));
        self.named(Some(label.into()), first, group)
    }

    /// The group a list's rows sit in: the raised tier, except in the list
    /// beside a page under a pointer, where the rows stand on the ground.
    fn list_fill(&self) -> Div {
        if self.plan.two_panes && !self.touch() {
            div()
        } else {
            self.group()
        }
    }

    /// A row that opens `page`, saying `value` at its end; faint and still
    /// when the page is not on the phone yet. The shown page's row beside
    /// it is lit, the lighter tier, never the accent.
    fn page_row(
        &self,
        page: &'static Page,
        value: Option<SharedString>,
        selected: bool,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let row = self.nav_row_lit(page.id, page.icon, page.title, value, selected);
        if matches!(page.content, Content::Unavailable) {
            row.opacity(self.theme().states.disabled)
        } else {
            self.live(row, layer.live(), cx, move |this, window, cx| {
                this.open(Screen::Page(page), window, cx)
            })
        }
    }

    /// What `query` finds: the pages whose name or summary has it, then the
    /// settings whose name, detail or section has it, each opening its page.
    fn found(
        &self,
        query: &str,
        selected: Option<&str>,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        // In English, and in the language shown.
        let has = |text: &str| {
            text.to_lowercase().contains(query)
                || denial_look::words::translate(text).is_some_and(|shown| shown.contains(query))
        };
        let pages: Vec<&'static Page> = catalog::listed()
            .filter(|page| has(page.title) || has(page.summary))
            .collect();
        // A section's name finds its settings too: "always-on" finds the
        // switches under Always-on display.
        let settings: Vec<_> = catalog::items()
            .filter(|(_, section, item)| {
                self.applies(item)
                    && (has(item.title)
                        || item.detail.is_some_and(has)
                        || section.title.is_some_and(has))
            })
            .collect();
        if pages.is_empty() && settings.is_empty() {
            return vec![self.notice_row("Nothing found")];
        }
        let mut parts = Vec::new();
        let beside = self.plan.two_panes;
        if !pages.is_empty() {
            let rows = pages
                .iter()
                .map(|page| self.page_row(page, None, selected == Some(page.id), layer, cx));
            parts.push(self.list_group("Pages", beside, rows));
        }
        if !settings.is_empty() {
            let rows = settings.iter().map(|(page, section, item)| {
                let place = match section.title {
                    Some(section) => format!("{} › {}", say(page.title), say(section)),
                    None => say(page.title).to_string(),
                };
                let row = self.row(
                    item.key,
                    None,
                    item.title,
                    Some(place.into()),
                    (false, false),
                );
                let page = *page;
                let (disclosure, sub) = (section.disclosure, section.screen);
                self.live(row, layer.live(), cx, move |this, window, cx| {
                    if let Some(title) = disclosure
                        && this.expanded_sections.insert(title)
                    {
                        cx.notify();
                    }
                    let screen = match sub {
                        Some(Sub::Wallpapers) => {
                            this.show_videos();
                            Screen::Wallpapers
                        }
                        Some(Sub::AlwaysOn) => Screen::AlwaysOn { from_lock: false },
                        None => Screen::Page(page),
                    };
                    this.open(screen, window, cx)
                })
            });
            parts.push(self.list_group("Settings", beside && pages.is_empty(), rows));
        }
        parts
    }

    /// The search field over the list beside a page.
    pub(super) fn home_top(&self, layer: Layer, cx: &mut Context<Self>) -> Div {
        self.search_field(layer, cx)
    }
}
