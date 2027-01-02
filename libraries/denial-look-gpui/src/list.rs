//! A screen's scrolling column of islands, virtual (denial-apps AGENTS.md,
//! "Lists are virtual"): GPUI lays out and paints only the items on screen
//! and [`OVERDRAW`] around them, so a list of a thousand rows costs what a
//! screenful does. An item is an island on its own, or one row of an island
//! that the list draws a row at a time, so a long island is virtual too.

use denial_look::{Look, content_edge, floating, island_gap};
use gpui::{
    AnyElement, BoxShadow, Context, Div, Font, Hsla, List, ListAlignment, ListState, Pixels, Window,
    div, list,
    prelude::*, px,
};

use crate::{island_edge, island_fill};

/// How far past the screen's edges a list lays out its items, so rows
/// don't pop in at the edge while it scrolls.
pub const OVERDRAW: f32 = 400.0;

/// The state of a list that reads from the top; keep it in the view, and
/// `reset` it when what the list shows changes. It remembers the height of
/// every row it has shown: give it to [`remeasure`] when the app takes
/// another look.
pub fn list_state(count: usize) -> ListState {
    ListState::new(count, ListAlignment::Top, px(OVERDRAW))
}

/// Has `lists` measure their rows again, each keeping its place, when `now`,
/// the look an app takes and its font, draws them in another size than `was`
/// did. Settings change often and rarely that: a new colour or a saved switch
/// costs no layout. Says whether it did.
pub fn remeasure<'a>(
    was: (&Look, &Font),
    now: (&Look, &Font),
    lists: impl IntoIterator<Item = &'a ListState>,
) -> bool {
    let same = was.1 == now.1 && was.0.theme.measures_as(now.0.theme);
    if !same {
        lists.into_iter().for_each(ListState::remeasure);
    }
    !same
}

/// Resets `state` to `count` items, back at the top, unless it already has
/// `count`: for a list whose items keep their places.
pub fn keep_count(state: &ListState, count: usize) {
    if state.item_count() != count {
        state.reset(count);
    }
}

/// [`keep_count`] for a list with a scroll bar: its items are about `height`
/// tall, so the bar is right before the list has laid them all out.
pub fn keep_count_of(state: &ListState, count: usize, height: f32) {
    if state.item_count() != count {
        state.reset_with_uniform_height(count, px(height));
    }
}

/// Brings `state` to `count` items by adding or taking them at its end, so
/// what is on screen stays: for a list that grows as its things are found.
pub fn grow_count(state: &ListState, count: usize) {
    let had = state.item_count();
    match count.cmp(&had) {
        std::cmp::Ordering::Equal => {}
        std::cmp::Ordering::Greater => state.splice(had..had, count - had),
        std::cmp::Ordering::Less => state.splice(count..had, 0),
    }
}

/// Where a row sits in its island.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    pub first: bool,
    pub last: bool,
}

impl Segment {
    /// Item `ix` of `count`, whose items fall into islands by `key`.
    pub fn of<K: PartialEq>(ix: usize, count: usize, key: impl Fn(usize) -> K) -> Self {
        Self {
            first: ix == 0 || key(ix - 1) != key(ix),
            last: ix + 1 == count || key(ix + 1) != key(ix),
        }
    }

    /// Row `ix` of an island of `count` rows.
    pub fn at(ix: usize, count: usize) -> Self {
        Self {
            first: ix == 0,
            last: ix + 1 == count,
        }
    }

    pub const ALONE: Segment = Segment {
        first: true,
        last: true,
    };
}

/// One item of an [`island_list`].
pub enum Item {
    /// An island of its own, or anything else that stands apart: the
    /// gutter above it.
    Apart(AnyElement),
    /// A row of an island: the island's smoke, edge and corners around it,
    /// the gutter above its first row, and between rows a separator from
    /// `separator` lp in, where the row's text starts; none without it.
    Row {
        segment: Segment,
        separator: Option<f32>,
        row: AnyElement,
    },
    /// What belongs to the island over it, such as a line about it: no
    /// gutter between.
    Under(AnyElement),
    /// An item on its way in or out, its share of the island with it: moved
    /// by so many lp right and down, and faded.
    Moved {
        item: Box<Item>,
        offset: (f32, f32),
        opacity: f32,
    },
    /// Nothing: an index the list no longer has.
    None,
}

impl Item {
    pub fn apart(element: impl IntoElement) -> Item {
        Item::Apart(element.into_any_element())
    }

    pub fn under(element: impl IntoElement) -> Item {
        Item::Under(element.into_any_element())
    }

    pub fn row(segment: Segment, separator: Option<f32>, row: impl IntoElement) -> Item {
        Item::Row {
            segment,
            separator,
            row: row.into_any_element(),
        }
    }

    /// This item, `offset` from its place and faded; itself at rest.
    pub fn moved(self, offset: (f32, f32), opacity: f32) -> Item {
        if offset == (0.0, 0.0) && opacity >= 1.0 {
            return self;
        }
        Item::Moved {
            item: Box::new(self),
            offset,
            opacity,
        }
    }
}

/// What a row's share of an island is drawn with, taken from the look when
/// the list is built.
#[derive(Clone, Copy)]
struct Smoke {
    fill: Hsla,
    edge: Option<Hsla>,
    radius: Pixels,
    /// None in a theme that tells rows apart by their space.
    separator: Option<Hsla>,
    /// The shadow under a whole island, where its column lifts it.
    lift: bool,
}

impl Smoke {
    fn of(look: &Look, lifted: bool) -> Self {
        Smoke {
            lift: lifted && look.theme.elevation.island_shadow,
            fill: island_fill(look),
            edge: island_edge(look),
            radius: px(look.group_radius()),
            separator: crate::parts::divider_ink(look),
        }
    }

    /// A row's share of the shadow its whole island casts: one that reaches
    /// past the row where the island goes on, cut off at the row's own edge.
    fn shadow(self, segment: Segment, shadow: Vec<BoxShadow>) -> Div {
        let past = px(2.0 * floating::SHADOW_BLUR) + self.radius;
        let out = |outer: bool| if outer { -past } else { px(0.) };
        let on = |outer: bool| if outer { past } else { -past };
        div()
            .absolute()
            .left(-past)
            .right(-past)
            .top(out(segment.first))
            .bottom(out(segment.last))
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .left(past)
                    .right(past)
                    .top(on(segment.first))
                    .bottom(on(segment.last))
                    .rounded(self.radius)
                    .shadow(shadow),
            )
    }

    fn around(self, segment: Segment, separator: Option<f32>, row: AnyElement) -> Div {
        let mut island = div().bg(self.fill);
        if segment.first {
            island = island.rounded_t(self.radius);
        }
        if segment.last {
            island = island.rounded_b(self.radius);
        }
        if let Some(edge) = self.edge {
            let width = px(floating::EDGE_WIDTH);
            island = island
                .border_color(edge)
                .border_l(width)
                .border_r(width)
                .when(segment.first, |island| island.border_t(width))
                .when(segment.last, |island| island.border_b(width));
        }
        let line = separator.filter(|_| !segment.first).zip(self.separator);
        island
            .children(line.map(|(indent, ink)| div().h(px(1.)).ml(px(indent)).bg(ink)))
            .child(row)
    }
}

/// Where the islands of a list stand in its viewport.
#[derive(Clone, Copy, Debug)]
pub struct Column {
    /// From the viewport's sides to the islands.
    pub edge: f32,
    /// The widest the islands get, in the middle of a wider viewport, which
    /// scrolls from side to side all the same. None for as wide as it is.
    pub width: Option<f32>,
    /// Clear over the first item and under the last.
    pub top: f32,
    pub bottom: f32,
    /// The islands have the floating shadow, as one on its own has
    /// ([`crate::island`]); without it they are a run.
    pub lifted: bool,
}

/// Whether `item` starts an island, a gutter above it, and what it draws,
/// with `shadow` under its island.
fn drawn(item: Item, smoke: Smoke, shadow: Option<&Vec<BoxShadow>>) -> Option<(bool, AnyElement)> {
    Some(match item {
        Item::Apart(element) => (true, element),
        Item::Row {
            segment,
            separator,
            row,
        } => {
            let island = smoke.around(segment, separator, row);
            let island = match shadow {
                Some(shadow) => div()
                    .relative()
                    .child(smoke.shadow(segment, shadow.clone()))
                    .child(island.relative()),
                None => island,
            };
            (segment.first, island.into_any_element())
        }
        Item::Under(element) => (false, element),
        Item::Moved {
            item,
            offset: (right, down),
            opacity,
        } => {
            let (gap, element) = drawn(*item, smoke, shadow)?;
            let moved = div()
                .relative()
                .left(px(right))
                .top(px(down))
                .opacity(opacity)
                .child(element);
            (gap, moved.into_any_element())
        }
        Item::None => return None,
    })
}

/// The scrolling column of a screen: `item` builds item `ix` of the
/// state's count when it comes near the screen, and never the others. The
/// list fills its viewport; `top` lp stay clear over the first item (from
/// the top group's upper edge, `content_top`, or more where the viewport
/// starts above it, under a status bar) and `bottom` lp under the last
/// (`content_bottom`).
pub fn island_list<V: 'static>(
    state: &ListState,
    look: &Look,
    top: f32,
    bottom: f32,
    cx: &Context<V>,
    item: impl Fn(&mut V, usize, &mut Window, &mut Context<V>) -> Item + 'static,
) -> List {
    let column = Column {
        edge: content_edge(),
        width: None,
        top,
        bottom,
        lifted: false,
    };
    island_column(state, look, column, cx, item)
}

/// [`island_list`] in a `column` of its own: for a pane wider than its page,
/// or an edge that yields to a narrow window. A list the keyboard moves
/// through takes its `bottom` as padding on the list instead, which
/// `ListState::scroll_to_reveal_item` keeps clear.
pub fn island_column<V: 'static>(
    state: &ListState,
    look: &Look,
    column: Column,
    cx: &Context<V>,
    item: impl Fn(&mut V, usize, &mut Window, &mut Context<V>) -> Item + 'static,
) -> List {
    let count = state.item_count();
    let smoke = Smoke::of(look, column.lifted);
    let shadow = smoke.lift.then(|| crate::shadow(look));
    list(
        state.clone(),
        cx.processor(move |view, ix: usize, window, cx| {
            let Some((gap, element)) = drawn(item(view, ix, window, cx), smoke, shadow.as_ref())
            else {
                return div().into_any_element();
            };
            let top = if ix == 0 {
                column.top
            } else if gap {
                island_gap()
            } else {
                0.0
            };
            let element = match column.width {
                Some(width) => div()
                    .w_full()
                    .max_w(px(width))
                    .mx_auto()
                    .child(element)
                    .into_any_element(),
                None => element,
            };
            div()
                .px(px(column.edge))
                .pt(px(top))
                .when(ix + 1 == count, |item| item.pb(px(column.bottom)))
                .child(element)
                .into_any_element()
        }),
    )
    .size_full()
}

/// How many rows a grid of `count` cells, `columns` to a row, takes.
pub fn grid_rows(count: usize, columns: usize) -> usize {
    count.div_ceil(columns.max(1))
}

/// One row of a grid: `cells` side by side in `columns` equal columns, the
/// row's empty columns left empty.
pub fn grid_row(columns: usize, gap: f32, cells: impl IntoIterator<Item = AnyElement>) -> Div {
    let mut row = div().flex().gap(px(gap));
    let mut placed = 0;
    for cell in cells.into_iter().take(columns) {
        row = row.child(div().flex_1().min_w_0().child(cell));
        placed += 1;
    }
    for _ in placed..columns {
        row = row.child(div().flex_1().min_w_0());
    }
    row
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use denial_look::theme::{DENIAL, Metric, Theme};
    use gpui::{ListOffset, Render, TestAppContext};

    use super::*;

    /// 200 rows as high as the theme's gap, each draw of one counted.
    struct Rows {
        list: ListState,
        theme: &'static Theme,
        drawn: Rc<Cell<usize>>,
    }

    impl Render for Rows {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let row = cx.processor(|this: &mut Self, _: usize, _, _| {
                this.drawn.set(this.drawn.get() + 1);
                let height = px(this.theme.space.group_gap.touch);
                div().h(height).w_full().into_any_element()
            });
            div()
                .size_full()
                .child(list(self.list.clone(), row).size_full())
        }
    }

    fn theme(gap: f32, accent: u32) -> &'static Theme {
        let mut theme = DENIAL;
        theme.space.group_gap = Metric::same(gap);
        theme.dark.error = accent;
        Box::leak(Box::new(theme))
    }

    #[gpui::test]
    fn a_scrolled_list_measures_again_only_for_another_size(cx: &mut TestAppContext) {
        let drawn = Rc::new(Cell::new(0));
        let (view, mut cx) = cx.add_window_view(|_, _| Rows {
            list: ListState::new(200, ListAlignment::Top, px(0.)),
            theme: theme(40.0, 0xFF0000),
            drawn: drawn.clone(),
        });
        let list = view.read_with(&cx, |view, _| view.list.clone());
        cx.run_until_parked_with_frame();
        list.scroll_to(ListOffset {
            item_ix: 100,
            offset_in_item: px(20.),
        });
        view.update(&mut cx, |_, cx| cx.notify());
        cx.run_until_parked_with_frame();
        let at = list.logical_scroll_top();
        assert_eq!((at.item_ix, at.offset_in_item), (100, px(20.)));
        let height = |ix: usize| list.bounds_for_item(ix).map(|bounds| bounds.size.height);
        assert_eq!(height(100), Some(px(40.)));

        let look = |theme| {
            let mut look = Look::from_settings(&Default::default());
            look.theme = theme;
            look
        };
        let (sans, serif) = (gpui::font("Sans"), gpui::font("Serif"));
        let before = look(theme(40.0, 0xFF0000));
        // The same theme with another colour: nothing to do.
        let red = look(theme(40.0, 0x00FF00));
        assert!(!remeasure((&before, &sans), (&red, &sans), [&list]));
        assert_eq!(height(100), Some(px(40.)));
        // Another font may be higher, and another gap is.
        assert!(remeasure((&before, &sans), (&red, &serif), [&list]));
        let wide = look(theme(60.0, 0xFF0000));
        assert!(remeasure((&red, &serif), (&wide, &serif), [&list]));
        view.update(&mut cx, |view, cx| {
            view.theme = wide.theme;
            cx.notify();
        });
        cx.run_until_parked_with_frame();
        // Half way through row 100 still, of its new height.
        let at = list.logical_scroll_top();
        assert_eq!((at.item_ix, at.offset_in_item), (100, px(30.)));
        assert_eq!(height(100), Some(px(60.)));
        assert!(drawn.get() > 0);
    }

    #[test]
    fn segments_follow_their_key() {
        let keys = [1, 1, 2, 3, 3, 3];
        let at = |ix| Segment::of(ix, keys.len(), |ix| keys[ix]);
        assert_eq!(
            at(0),
            Segment {
                first: true,
                last: false
            }
        );
        assert_eq!(
            at(1),
            Segment {
                first: false,
                last: true
            }
        );
        assert_eq!(at(2), Segment::ALONE);
        assert_eq!(
            at(4),
            Segment {
                first: false,
                last: false
            }
        );
        assert_eq!(
            at(5),
            Segment {
                first: false,
                last: true
            }
        );
    }

    #[test]
    fn grids_round_their_rows_up() {
        assert_eq!(grid_rows(0, 4), 0);
        assert_eq!(grid_rows(4, 4), 1);
        assert_eq!(grid_rows(9, 4), 3);
    }
}
