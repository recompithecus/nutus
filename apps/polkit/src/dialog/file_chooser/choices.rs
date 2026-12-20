//! The app's choices and the filter, as one group over the action row:
//! the filter first ("Show" when opening, "File type" when saving), then
//! the app's choices in its order. A yes-or-no choice is a check row, its
//! check at the end while it is on; a choice with options is a choice row,
//! its value in the secondary ink, opening a choice list. Past their share
//! of the height they fold into the strip's Options.

use gpui::{ClickEvent, Context, Div, Stateful, Window, div, prelude::*, px, relative};

use super::FileChooser;
use super::glyphs::Mark;
use super::kit::ROW;
use super::panel::{self, Choice, Pick};
use super::request::{Mode, Pattern, Request};
use denial_look_gpui::Icon;

/// One row of the group.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Filter {
        title: &'static str,
        value: String,
    },
    Check {
        index: usize,
        title: String,
        on: bool,
    },
    Options {
        index: usize,
        title: String,
        value: String,
    },
}

/// The rows `request` shows, with the filter and the values as they are.
pub fn rows(request: &Request, filter: Option<usize>, values: &[String]) -> Vec<Row> {
    let mut rows = Vec::new();
    if !request.filters.is_empty() {
        let title = if request.mode == Mode::Save {
            "File type"
        } else {
            "Show"
        };
        let value = filter
            .and_then(|index| request.filters.get(index))
            .map_or_else(|| "All files".to_owned(), |filter| filter.name.clone());
        rows.push(Row::Filter { title, value });
    }
    for (index, choice) in request.choices.iter().enumerate() {
        let value = values.get(index).cloned().unwrap_or_default();
        if choice.options.is_empty() {
            rows.push(Row::Check {
                index,
                title: choice.label.clone(),
                on: value == "true",
            });
        } else {
            let label = choice
                .options
                .iter()
                .find(|(id, _)| *id == value)
                .map(|(_, label)| label.clone())
                .unwrap_or(value);
            rows.push(Row::Options {
                index,
                title: choice.label.clone(),
                value: label,
            });
        }
    }
    rows
}

/// The extension a filter writes: its first `*.ext` glob.
pub fn extension(patterns: &[Pattern]) -> Option<&str> {
    patterns.iter().find_map(|pattern| match pattern {
        Pattern::Glob(glob) => glob
            .strip_prefix("*.")
            .filter(|extension| !extension.is_empty() && !extension.contains(['*', '?', '['])),
        Pattern::Mime(_) => None,
    })
}

/// `name` with its extension made `extension`, or given it.
pub fn with_extension(name: &str, extension: &str) -> String {
    let stem = match name.rfind('.') {
        Some(dot) if dot > 0 => &name[..dot],
        _ => name,
    };
    format!("{stem}.{extension}")
}

impl FileChooser {
    pub(super) fn choice_rows(&self) -> Vec<Row> {
        self.request()
            .map(|request| rows(request, self.filter, &self.values))
            .unwrap_or_default()
    }

    /// A filter's or a choice's options, for its panel.
    pub(super) fn options_of(&self, kind: panel::Kind) -> Vec<Choice> {
        let Some(request) = self.request() else {
            return Vec::new();
        };
        let plain = |label: String, on: bool, pick: Pick| Choice {
            mark: None,
            label,
            value: String::new(),
            on,
            switch: None,
            divider: false,
            pick,
        };
        match kind {
            panel::Kind::Filter => request
                .filters
                .iter()
                .enumerate()
                .map(|(ix, filter)| {
                    plain(
                        filter.name.clone(),
                        self.filter == Some(ix),
                        Pick::Filter(ix),
                    )
                })
                .collect(),
            panel::Kind::Choice(index) => request
                .choices
                .get(index)
                .map(|choice| {
                    choice
                        .options
                        .iter()
                        .map(|(id, label)| {
                            let on = self.values.get(index) == Some(id);
                            plain(label.clone(), on, Pick::Value(index, id.clone()))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            // Options: every row, a check for yes or no, the value after
            // the others, which open their own list.
            _ => self
                .choice_rows()
                .into_iter()
                .map(|row| match row {
                    Row::Filter { title, value } => Choice {
                        value,
                        ..plain(title.to_owned(), false, Pick::Open(panel::Kind::Filter))
                    },
                    Row::Check { index, title, on } => Choice {
                        mark: None,
                        ..plain(title, on, Pick::Toggle(index))
                    },
                    Row::Options {
                        index,
                        title,
                        value,
                    } => Choice {
                        value,
                        ..plain(title, false, Pick::Open(panel::Kind::Choice(index)))
                    },
                })
                .collect(),
        }
    }

    /// Shows filter `index`: the folder through it, and on Save the name's
    /// extension its own.
    pub(super) fn set_filter(&mut self, index: usize, cx: &mut Context<Self>) {
        self.filter = Some(index);
        let extension = self
            .request()
            .filter(|request| request.mode == Mode::Save)
            .and_then(|request| request.filters.get(index))
            .and_then(|filter| extension(&filter.patterns))
            .map(str::to_owned);
        if let Some(extension) = extension {
            let name = with_extension(self.name.read(cx).text(), &extension);
            self.name.update(cx, |field, cx| field.set_text(name, cx));
        }
        self.refresh_shown();
        cx.notify();
    }

    pub(super) fn set_value(&mut self, index: usize, value: String, cx: &mut Context<Self>) {
        if let Some(slot) = self.values.get_mut(index) {
            *slot = value;
        }
        cx.notify();
    }

    pub(super) fn toggle(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(slot) = self.values.get_mut(index) {
            *slot = if slot == "true" { "false" } else { "true" }.to_owned();
        }
        cx.notify();
    }

    fn choice_row(&self, ix: usize, row: Row, cx: &mut Context<Self>) -> Stateful<Div> {
        let kit = &self.kit;
        let title = |text: String| {
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(kit.title()))
                .font_weight(kit.medium())
                .line_height(relative(1.25))
                .child(text)
        };
        let value = |text: String| {
            div()
                .relative()
                .flex_none()
                .max_w(relative(0.45))
                .truncate()
                .text_size(px(kit.body()))
                .text_color(kit.ink2())
                .child(text)
        };
        let base = div()
            .id(("choice", ix))
            .relative()
            .group(ROW)
            .min_h(px(kit.row()))
            .flex()
            .items_center()
            .gap(px(kit.gap_glyph()))
            .px(px(kit.inset()))
            .py(px(kit.inset_y()))
            .cursor_pointer()
            .child(kit.highlight("highlight", false));
        match row {
            Row::Filter {
                title: name,
                value: shown,
            } => base
                .child(title(name.to_owned()))
                .child(value(shown))
                .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                    this.open_panel(panel::Kind::Filter, event.position(), window, cx)
                })),
            Row::Check {
                index,
                title: name,
                on,
            } => {
                let check = Mark::Icon(Icon::Read).draw(px(kit.glyph()), kit.ink());
                base.child(title(name))
                    .child(
                        div()
                            .relative()
                            .child(if on { check } else { check.opacity(0.) }),
                    )
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle(index, cx)),
                    )
            }
            Row::Options {
                index,
                title: name,
                value: shown,
            } => base
                .child(title(name))
                .child(value(shown))
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    this.open_panel(panel::Kind::Choice(index), event.position(), window, cx)
                })),
        }
    }

    /// The group over the action row, while it has its room.
    pub(super) fn choices_group(&self, cx: &mut Context<Self>) -> Option<Div> {
        let rows = self.choice_rows();
        if rows.is_empty() {
            return None;
        }
        let kit = &self.kit;
        let rows: Vec<_> = rows
            .into_iter()
            .enumerate()
            .map(|(ix, row)| self.choice_row(ix, row, cx))
            .collect();
        Some(
            div()
                .flex()
                .flex_col()
                .bg(kit.tier1())
                .rounded(px(kit.radius()))
                .overflow_hidden()
                .children(rows),
        )
    }

    /// Options, in the strip, when the choices folded: its glyph and word.
    pub(super) fn options_tool(&self, word: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let kit = &self.kit;
        div()
            .id("options")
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
            .child(div().relative().child(
                Mark::Glyph(super::glyphs::Glyph::Sliders).draw(px(kit.glyph()), kit.ink2()),
            ))
            .when(word, |tool| tool.child(div().relative().child("Options")))
            .on_click(
                cx.listener(|this, event: &ClickEvent, window: &mut Window, cx| {
                    this.open_panel(panel::Kind::Options, event.position(), window, cx)
                }),
            )
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn request() -> Request {
        Request::parse(&json!({
            "type": "request", "mode": "save",
            "filters": [
                {"name": "PNG image", "patterns": [{"kind": "glob", "value": "*.png"}, {"kind": "mime", "value": "image/png"}]},
                {"name": "JPEG image", "patterns": [{"kind": "mime", "value": "image/jpeg"}, {"kind": "glob", "value": "*.jpg"}]}
            ],
            "currentFilter": 0,
            "choices": [
                {"id": "scale", "label": "Size", "options": [{"id": "1", "label": "Full size"}, {"id": "0.5", "label": "Half size"}], "initial": "1"},
                {"id": "flatten", "label": "Flatten layers", "options": [], "initial": "true"}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn the_group_is_the_filter_then_the_app_s_choices() {
        let values = vec!["0.5".to_owned(), "true".to_owned()];
        assert_eq!(
            rows(&request(), Some(1), &values),
            [
                Row::Filter {
                    title: "File type",
                    value: "JPEG image".into()
                },
                Row::Options {
                    index: 0,
                    title: "Size".into(),
                    value: "Half size".into()
                },
                Row::Check {
                    index: 1,
                    title: "Flatten layers".into(),
                    on: true
                },
            ]
        );
    }

    #[test]
    fn the_filter_s_extension_replaces_the_name_s() {
        let request = request();
        assert_eq!(extension(&request.filters[0].patterns), Some("png"));
        assert_eq!(extension(&request.filters[1].patterns), Some("jpg"));
        assert_eq!(extension(&[Pattern::Glob("*".into())]), None);
        assert_eq!(with_extension("shot-marked.png", "jpg"), "shot-marked.jpg");
        assert_eq!(with_extension("notes", "txt"), "notes.txt");
        assert_eq!(with_extension(".hidden", "txt"), ".hidden.txt");
    }
}
