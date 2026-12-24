//! The Theme page's rows in the shared virtual list, and the keyboard on
//! them and on the row that opens the page. Only the rows near the screen
//! are built, so the keyboard moves by the list and not by what is drawn:
//! Tab, and on the page Up and Down, go from row to row; Enter or Space
//! picks. Moving changes nothing: a theme changes the whole desktop, so it is
//! picked on purpose.
//!
//! The places the keyboard stops at change with the list, never in a draw.

use std::collections::HashMap;
use std::time::Instant;

use denial_look::Metric;
use denial_look::words::tr;
use denial_look_gpui::{Column, Item, Segment, island_column, list_state};
use gpui::{
    App, Context, Div, FocusHandle, KeyDownEvent, ListOffset, ListState, Role, Stateful, Window,
    div, prelude::*, px,
};

use super::themes::ThemeRow;
use super::{Layer, Screen, Settings, parts};

/// The line around the row the keyboard is on.
const RING: Metric = Metric::shell(2.0, 2.0);

/// The list on the page: in two panes the page's bar, then a row for each
/// theme, then the line under them.
pub(super) struct ThemeList {
    pub(super) state: ListState,
    /// The bar scrolls with the rows, as its first item.
    headed: bool,
    /// Where the keyboard stops: each theme that can be picked.
    pub(super) stops: HashMap<String, FocusHandle>,
    /// Stops of rows that went, until the next draw takes the focus back
    /// from them.
    gone: Vec<FocusHandle>,
    /// The row on Wallpaper and style that opens the page, and whether the
    /// keyboard is on it.
    door: Option<FocusHandle>,
    door_on: bool,
}

impl Default for ThemeList {
    fn default() -> Self {
        Self {
            state: list_state(0),
            headed: false,
            stops: HashMap::new(),
            gone: Vec::new(),
            door: None,
            door_on: false,
        }
    }
}

impl ThemeList {
    fn head(&self) -> usize {
        usize::from(self.headed)
    }

    /// The list goes from `old` rows to `new`: a stop for each that can be
    /// picked, kept for one that stays, and the row at the top held there.
    pub(super) fn reconcile(&mut self, old: &[ThemeRow], new: &[ThemeRow], cx: &App) {
        let mut before = std::mem::take(&mut self.stops);
        for row in new.iter().filter(|row| row.usable) {
            let stop = before.remove(&row.id);
            let stop = stop.unwrap_or_else(|| cx.focus_handle());
            self.stops.insert(row.id.clone(), stop);
        }
        self.gone.extend(before.into_values());

        let head = self.head();
        let top = self.state.logical_scroll_top();
        let held = top.item_ix.checked_sub(head).and_then(|ix| old.get(ix));
        let (first, last) = same_ends(old, new);
        let changed = &new[first..new.len() - last];
        let changed = changed.iter().map(|row| self.stops.get(&row.id).cloned());
        // The line under the rows comes with the first of them.
        let line = old.is_empty().then_some(None);
        self.state.splice_focusable(
            head + first..head + old.len() - last,
            changed.chain(line).collect::<Vec<_>>(),
        );
        let held = held.and_then(|held| new.iter().position(|row| row.id == held.id));
        // Rows put in at the anchor push it on: with no row held, as when the
        // first ones come, the top is still the top.
        let at_top = (top.item_ix == 0).then_some(0);
        if let Some(ix) = held.map(|ix| ix + head).or(at_top)
            && self.state.logical_scroll_top().item_ix != ix
        {
            self.state.scroll_to(ListOffset {
                item_ix: ix,
                offset_in_item: top.offset_in_item,
            });
        }
    }

    /// The bar is in the list or over it.
    fn set_headed(&mut self, headed: bool) {
        if self.headed == headed {
            return;
        }
        let top = self.state.logical_scroll_top();
        self.state.splice(0..self.head(), usize::from(headed));
        self.headed = headed;
        if top.item_ix == 0 && top.offset_in_item == px(0.) {
            self.to_top();
        }
    }

    pub(super) fn to_top(&self) {
        self.state.scroll_to(ListOffset::default());
    }

    /// The row after `at` that can be picked, or the one before, round the
    /// ends; from nowhere, the first or the last.
    fn next(rows: &[ThemeRow], at: Option<usize>, back: bool) -> Option<usize> {
        let count = rows.len();
        let from = match (at, back) {
            (Some(at), _) => at,
            (None, false) => count.checked_sub(1)?,
            (None, true) => 0,
        };
        (1..=count)
            .map(|step| match back {
                true => (from + count - step) % count,
                false => (from + step) % count,
            })
            .find(|&ix| rows[ix].usable)
    }
}

/// How many rows at the start and at the end of both are the same to the
/// list: the same theme, and a stop or none.
fn same_ends(old: &[ThemeRow], new: &[ThemeRow]) -> (usize, usize) {
    let same = |(a, b): &(&ThemeRow, &ThemeRow)| a.id == b.id && a.usable == b.usable;
    let first = old.iter().zip(new).take_while(same).count();
    let left = old.len().min(new.len()) - first;
    let ends = old.iter().rev().zip(new.iter().rev());
    (first, ends.take(left).take_while(same).count())
}

impl Settings {
    /// The page under its bar, in one pane: the list from the bar down.
    pub(super) fn themes_pane(
        &mut self,
        layer: Layer,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> Div {
        self.themes.list.set_headed(false);
        let top = self.m(self.theme().space.page_top);
        let bottom = self.list_bottom(now);
        let motion = self.item_motion(layer, 0, now);
        let list = self.themes_list((top, bottom), layer, cx);
        div()
            .absolute()
            .top(px(self.m(self.theme().sizes.bar)))
            .bottom_0()
            .left_0()
            .right_0()
            .child(parts::place(list, motion).size_full())
    }

    /// The page beside the list of pages: its bar scrolls with it.
    pub(super) fn themes_wide(
        &mut self,
        bottom: f32,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.themes.list.set_headed(true);
        self.themes_list((0.0, bottom), layer, cx)
    }

    fn themes_list(
        &self,
        (top, bottom): (f32, f32),
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let column = Column {
            edge: self.plan.edge,
            width: Some(self.plan.content),
            top,
            // Padding, so a row the keyboard goes to stays clear of it.
            bottom: 0.0,
            lifted: true,
        };
        let swatches = !self.words_need_the_swatch();
        let indent = if swatches {
            self.row_pad() + self.swatch_side() + self.row_gap()
        } else {
            self.row_pad()
        };
        let divided = self.theme().elevation.row_dividers.then_some(indent);
        let list = island_column(
            &self.themes.list.state,
            &self.look,
            column,
            cx,
            move |this, ix, window, cx| this.themes_item(ix, divided, swatches, layer, window, cx),
        );
        div()
            .id("themes")
            .role(Role::RadioGroup)
            .aria_label(tr("Theme"))
            .size_full()
            .child(list.pb(px(bottom)))
    }

    /// Item `ix` of the list, built as it comes near the screen.
    fn themes_item(
        &mut self,
        ix: usize,
        divided: Option<f32>,
        swatches: bool,
        layer: Layer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Item {
        let Some(ix) = ix.checked_sub(self.themes.list.head()) else {
            let bar = self.top_contents(&Screen::Themes, layer, true, cx);
            return Item::apart(
                div()
                    .h(px(self.m(self.theme().sizes.bar)))
                    .mx(px(-self.plan.edge))
                    .child(bar),
            );
        };
        let rows = &self.themes.rows;
        let Some(theme) = rows.get(ix) else {
            return Item::under(self.themes_note());
        };
        let stop = self.themes.list.stops.get(&theme.id);
        let row = self
            .theme_row(theme, swatches, layer, cx)
            .aria_position_in_set(ix + 1)
            .aria_size_of_set(rows.len());
        let row = match stop.filter(|_| layer.live()) {
            Some(stop) => {
                let on = stop.is_focused(window) && window.last_input_was_keyboard();
                self.stop(row, stop, on)
            }
            None => row,
        };
        Item::row(Segment::at(ix, rows.len()), divided, row)
    }

    /// `row` as a place the keyboard stops at, with a line around its
    /// highlight's shape while the keyboard is on it.
    fn stop(&self, row: Stateful<Div>, stop: &FocusHandle, on: bool) -> Stateful<Div> {
        let inset = px(self.m(self.theme().space.highlight));
        let ring = on.then(|| {
            div()
                .absolute()
                .top(inset)
                .bottom(inset)
                .left(inset)
                .right(inset)
                .rounded(px(self.nested_corner()))
                .border(px(self.m(self.theme().spec(RING))))
                .border_color(self.ink2())
        });
        row.track_focus(stop).children(ring)
    }

    /// The row on Wallpaper and style that opens the page.
    pub(super) fn door(&self, row: Stateful<Div>, layer: Layer) -> Stateful<Div> {
        match self.themes.list.door.as_ref().filter(|_| layer.live()) {
            Some(door) => self.stop(row, door, self.themes.list.door_on),
            None => row,
        }
    }

    pub(super) fn make_door(&mut self, cx: &App) {
        let list = &mut self.themes.list;
        list.door.get_or_insert_with(|| cx.focus_handle());
    }

    /// Before each draw: the focus back on the window from a row that went,
    /// and whether the keyboard is on the door. It looks at no theme.
    pub(super) fn settle_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let list = &mut self.themes.list;
        list.door_on = self.screen.is_page("style")
            && window.last_input_was_keyboard()
            && list
                .door
                .as_ref()
                .is_some_and(|door| door.is_focused(window));
        let gone = std::mem::take(&mut list.gone);
        if gone.iter().any(|stop| stop.is_focused(window)) {
            window.focus(&self.focus_handle, cx);
        }
    }

    pub(super) fn theme_keys(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page = self.screen == Screen::Themes;
        if self.dialog.is_open() || !(page || self.screen.is_page("style")) {
            return;
        }
        let modifiers = event.keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        let back = match event.keystroke.key.as_str() {
            "tab" => modifiers.shift,
            "down" if page => false,
            "up" if page => true,
            _ => return,
        };
        cx.stop_propagation();
        if page {
            self.move_on_themes(back, window, cx);
        } else if let Some(door) = self.themes.list.door.clone() {
            // The first row of its page: shown whole at the page's top.
            window.focus(&door, cx);
            let screen = self.screen.clone();
            self.scroll(&screen).set_offset(gpui::Point::default());
        }
        cx.notify();
    }

    /// The keyboard to the next row that can be picked, and that row into
    /// view as far as it takes.
    fn move_on_themes(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (list, rows) = (&self.themes.list, &self.themes.rows);
        let at = rows.iter().position(|row| {
            let stop = list.stops.get(&row.id);
            stop.is_some_and(|stop| stop.is_focused(window))
        });
        let Some(ix) = ThemeList::next(rows, at, back) else {
            return;
        };
        if let Some(stop) = list.stops.get(&rows[ix].id) {
            window.focus(stop, cx);
        }
        match ix {
            // With what is over it.
            0 => list.to_top(),
            ix => list.state.scroll_to_reveal_item(ix + list.head()),
        }
    }

    /// What the keyboard is on, for tests: a theme, or the door.
    #[cfg(test)]
    pub(super) fn keyboard_on(&self, window: &Window) -> Option<String> {
        let list = &self.themes.list;
        if !window.last_input_was_keyboard() {
            return None;
        }
        if list
            .door
            .as_ref()
            .is_some_and(|door| door.is_focused(window))
        {
            return Some(super::themes::DOOR.to_owned());
        }
        let mut stops = list.stops.iter();
        let (id, _) = stops.find(|(_, stop)| stop.is_focused(window))?;
        Some(id.clone())
    }
}

#[cfg(test)]
#[path = "theme_list_tests.rs"]
mod tests;
