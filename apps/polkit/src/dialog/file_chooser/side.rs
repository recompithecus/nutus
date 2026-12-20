//! The places: beside the folder where two panes fit, as the list beside a
//! Settings page; on one pane, a panel from the first crumb. Three groups:
//! Places, Bookmarks (when there are some) and Drives. The place shown
//! takes the selected pill: the bookmark when the folder is that very one,
//! else the place that holds it.

use denial_look_gpui::Icon;
use gpui::{ClickEvent, Context, Div, Stateful, div, prelude::*, px, relative};

use super::FileChooser;
use super::glyphs::{Glyph, Mark};
use super::kit::ROW;
use super::panel::{Choice, Pick};
use super::places::{self, Group, Location, Place, Symbol};
use super::plan::Plan;

/// The mark a place leads with.
pub fn place_mark(symbol: Symbol, phone: bool) -> Mark {
    match symbol {
        Symbol::Recent => Mark::Icon(Icon::Recent),
        Symbol::Home => Mark::Glyph(Glyph::Home),
        Symbol::Documents => Mark::Glyph(Glyph::Document),
        Symbol::Downloads => Mark::Glyph(Glyph::Download),
        Symbol::Music => Mark::Glyph(Glyph::Music),
        Symbol::Pictures => Mark::Glyph(Glyph::Image),
        Symbol::Videos => Mark::Glyph(Glyph::Video),
        Symbol::Folder => Mark::Glyph(Glyph::Folder),
        Symbol::Device if phone => Mark::Icon(Icon::Phone),
        Symbol::Device => Mark::Icon(Icon::Computer),
        Symbol::Drive => Mark::Glyph(Glyph::Usb),
    }
}

/// Which place shows as the one the picker is in.
pub fn selected<'a>(places: &'a [Place], at: &Location) -> Option<&'a Place> {
    places
        .iter()
        .find(|place| place.location == *at)
        .or_else(|| at.folder().and_then(|path| places::place_of(places, path)))
}

fn group_name(group: Group) -> &'static str {
    match group {
        Group::Places => "Places",
        Group::Bookmarks => "Bookmarks",
        Group::Drives => "Drives",
    }
}

impl FileChooser {
    /// The places as a panel's options, the one shown checked.
    pub(super) fn place_choices(&self) -> Vec<Choice> {
        let on = selected(&self.places, &self.at).map(|place| place.location.clone());
        let mut last = None;
        self.places
            .iter()
            .map(|place| {
                let divider = last.is_some_and(|group| group != place.group);
                last = Some(place.group);
                Choice {
                    mark: Some(place_mark(place.symbol, self.phone)),
                    label: place.name.clone(),
                    value: place.value.clone(),
                    on: on.as_ref() == Some(&place.location),
                    switch: None,
                    divider,
                    pick: Pick::Go(place.location.clone()),
                }
            })
            .collect()
    }

    fn place_row(
        &self,
        ix: usize,
        place: &Place,
        on: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let kit = &self.kit;
        let location = place.location.clone();
        div()
            .id(("place", ix))
            .relative()
            .group(ROW)
            .min_h(px(kit.row()))
            .flex()
            .items_center()
            .gap(px(kit.gap_glyph()))
            .px(px(kit.inset()))
            .py(px(kit.inset_y()))
            .cursor_pointer()
            .child(kit.highlight("highlight", on))
            .child(
                div()
                    .relative()
                    .child(place_mark(place.symbol, self.phone).draw(px(kit.glyph()), kit.ink2())),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(kit.title()))
                    .font_weight(kit.medium())
                    .line_height(relative(1.25))
                    .child(place.name.clone()),
            )
            .when(!place.value.is_empty(), |row| {
                row.child(
                    div()
                        .relative()
                        .flex_none()
                        .text_size(px(kit.body()))
                        .text_color(kit.ink2())
                        .child(place.value.clone()),
                )
            })
            .on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| this.go(location.clone(), true, cx)),
            )
    }

    /// The side list: a group of rows for each kind of place, its name
    /// over it. On the desk the groups lose their fill.
    pub(super) fn side(&self, plan: &Plan, cx: &mut Context<Self>) -> Div {
        let kit = &self.kit;
        let on = selected(&self.places, &self.at).map(|place| place.location.clone());
        let space = &kit.theme().space;
        let mut column = div()
            .id("places")
            .size_full()
            .overflow_y_scroll()
            .px(px(if kit.touch() { plan.edge } else { kit.half() }))
            .pb(px(kit.inset()));
        for group in [Group::Places, Group::Bookmarks, Group::Drives] {
            let rows: Vec<_> = self
                .places
                .iter()
                .enumerate()
                .filter(|(_, place)| place.group == group)
                .map(|(ix, place)| {
                    self.place_row(ix, place, on.as_ref() == Some(&place.location), cx)
                })
                .collect();
            if rows.is_empty() {
                continue;
            }
            let label = div()
                .px(px(kit.inset()))
                .pt(px(kit.m(space.label_above) - kit.m(space.group_gap)))
                .pb(px(kit.m(space.label_below)))
                .text_size(px(kit.body()))
                .text_color(kit.ink3())
                .child(group_name(group));
            let fill = kit.touch().then(|| kit.tier1());
            let mut rows_group = div().flex().flex_col().children(rows);
            if let Some(fill) = fill {
                rows_group = rows_group
                    .bg(fill)
                    .rounded(px(kit.radius()))
                    .overflow_hidden();
            }
            column = column.child(label).child(rows_group);
        }
        // The search field over the places, as over Settings' list.
        let search = div()
            .flex_none()
            .pt(px(kit.page_top()))
            .px(px(if kit.touch() { plan.edge } else { kit.half() }))
            .child(self.search_field(cx));
        div()
            .flex_none()
            .w(px(plan.side))
            .h_full()
            .flex()
            .flex_col()
            .child(search)
            .child(div().flex_1().min_h_0().child(column))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn folder(path: &str, group: Group) -> Place {
        Place {
            location: Location::Folder(PathBuf::from(path)),
            name: path.rsplit('/').next().unwrap().to_owned(),
            symbol: Symbol::Folder,
            group,
            value: String::new(),
        }
    }

    #[test]
    fn the_bookmark_shows_only_in_its_own_folder() {
        let places = [
            folder("/home/simon", Group::Places),
            folder("/home/simon/Pictures", Group::Places),
            folder("/home/simon/Pictures/Screenshots", Group::Bookmarks),
            folder("/", Group::Drives),
        ];
        let at = |path: &str| {
            selected(&places, &Location::Folder(PathBuf::from(path)))
                .map(|place| place.name.as_str())
        };
        assert_eq!(at("/home/simon/Pictures/Screenshots"), Some("Screenshots"));
        assert_eq!(at("/home/simon/Pictures/Screenshots/old"), Some("Pictures"));
        assert_eq!(at("/home/simon/spikes"), Some("simon"));
        assert_eq!(at("/etc"), Some(""));
        assert_eq!(selected(&places, &Location::Recent), None);
    }
}
