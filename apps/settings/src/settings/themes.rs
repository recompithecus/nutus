//! The Theme page: the installed themes as rows of one group, each a swatch
//! of its three surfaces, its name, where it comes from, and a check on the
//! one in use; under them, one line that says what stays the user's. A tap
//! writes `appearance.theme` and nothing else. A theme that does not work
//! says why and takes no tap; one that is in use but no longer installed
//! keeps its row, so the check never moves to a theme nobody picked.
//!
//! The folders are looked at off the thread that draws, when the page opens
//! and every [`READ`] while it shows, so a theme put there shows up by itself.
//! A look opens no file unless one changed, and a window nobody sees takes
//! none.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use denial_look::theme::shell_length;
use denial_look::themes::{self, Listed, Source, Stamp, Swatch};
use denial_look::words::{fill, tr};
use denial_look::{Appearance, Look, Metric, Tween};
use denial_look_gpui::{Icon, icon, solid};
use gpui::{
    Bounds, Context, Div, FocusHandle, KeyDownEvent, Pixels, Role, SharedString, Stateful, Task,
    Toggled, Window, canvas, div, prelude::*, px,
};
use serde_json::{Value, json};

use super::surfaces::Reasons;
use super::{Layer, Screen, Settings};
use crate::denial;

/// How often the folders are looked at while a theme's name or row shows.
pub(super) const READ: Duration = Duration::from_secs(2);
/// Denial's own theme: also what a missing `appearance.theme` means.
const DENIAL: &str = "denial";
/// The longest id Denial's settings keep; the shell takes a longer one for
/// none and falls back to its own look.
const LONGEST_ID: usize = 64;
/// The row on Wallpaper and style that opens the page.
pub(super) const DOOR: &str = "style.theme";
/// A swatch's side, a row's leading size; and the row its corner is taken
/// from: a theme's radius belongs to a group at least this high.
const SWATCH: Metric = Metric::shell(34.0, 20.0);
const SWATCH_OF: Metric = Metric::shell(78.0, 78.0);
/// The line around the row the keyboard is on.
const RING: Metric = Metric::shell(2.0, 2.0);
/// Of a theme change's time, the part the old look takes to leave.
const LEAVES: (u64, u64) = (2, 5);

/// A theme as the page shows it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ThemeRow {
    pub(super) id: String,
    pub(super) name: SharedString,
    /// Where it comes from, or why it cannot be used.
    pub(super) detail: SharedString,
    /// Its swatch in the dark and in the light; none where there is no look
    /// to show: a refused theme, or one for the shell only.
    pub(super) swatches: Option<(Swatch, Swatch)>,
    pub(super) usable: bool,
}

impl ThemeRow {
    pub(super) fn of(theme: Listed) -> Self {
        let named = |path: &std::path::Path| {
            path.file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned()
        };
        let from = match &theme.source {
            Source::BuiltIn => tr("Built in, the default").to_owned(),
            Source::Compiled => tr("Built into this system").to_owned(),
            Source::File(path) => fill("From the file {name}", &[("name", &named(path))]),
            Source::Package(path) => fill("From the folder {name}", &[("name", &named(path))]),
        };
        // Whatever the reader makes of it, the page never offers an id that
        // the settings would lose.
        let too_long = (!can_be_kept(&theme.id)).then(|| TOO_LONG.to_owned());
        let problem = theme.problem.clone().or(too_long);
        let detail = match &problem {
            Some(why) => {
                let why = denial_look::words::translate(why).unwrap_or(why);
                fill("Cannot be used: {why}", &[("why", why)])
            }
            None if theme.shell_only => fill("{from}. Apps keep Denial's look", &[("from", &from)]),
            None => from,
        };
        let shown = problem.is_none() && !theme.shell_only;
        Self {
            swatches: shown.then(|| {
                (
                    theme.swatch(Appearance::Dark),
                    theme.swatch(Appearance::Light),
                )
            }),
            usable: problem.is_none(),
            detail: detail.into(),
            name: theme.name.into(),
            id: theme.id,
        }
    }

    /// The theme in use, `id`, once it is no longer installed.
    fn missing(id: &str, name: Option<&SharedString>) -> Self {
        Self {
            name: name.cloned().unwrap_or_else(|| id.to_owned().into()),
            detail: tr("Not installed. Denial's look is used instead").into(),
            swatches: None,
            usable: false,
            id: id.to_owned(),
        }
    }
}

/// Why an id that is too long cannot be used.
const TOO_LONG: &str = "its id is longer than 64 characters";

/// Whether Denial's settings keep `id` as it is.
fn can_be_kept(id: &str) -> bool {
    id.chars().count() <= LONGEST_ID
}

/// The pieces a line may not break inside: between spaces, hyphens and
/// slashes, and none of a script written without spaces.
fn words(text: &str) -> impl Iterator<Item = &str> {
    let ends = |letter: char| {
        letter.is_whitespace() || matches!(letter, '-' | '/') || letter >= '\u{2E80}'
    };
    text.split(ends).filter(|word| !word.is_empty())
}

/// Whether room is to be made for the words: one is too wide for `beside`
/// and fits in `without`. A word too wide for either breaks in both, so it
/// takes nothing from the page.
fn gives_way(mut words: impl Iterator<Item = f32>, beside: f32, without: f32) -> bool {
    words.any(|word| word > beside && word <= without)
}

/// `path` with `~` for the home folder.
fn shown_path(path: &std::path::Path, home: Option<&std::path::Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(inside) => format!("~/{}", inside.display()),
        None => path.display().to_string(),
    }
}

/// `installed` with a row for the theme in use where none is installed by
/// its id: among the others by its name, after Denial's own.
fn with_missing(
    mut installed: Vec<ThemeRow>,
    in_use: Option<&str>,
    names: &HashMap<String, SharedString>,
) -> Vec<ThemeRow> {
    let Some(id) = in_use.filter(|id| installed.iter().all(|row| row.id != **id)) else {
        return installed;
    };
    let row = ThemeRow::missing(id, names.get(id));
    let name = row.name.to_lowercase();
    let after = installed
        .iter()
        .skip(1)
        .position(|other| other.name.to_lowercase() > name)
        .map_or(installed.len(), |at| at + 1);
    installed.insert(after, row);
    installed
}

/// What the page knows, and where the keyboard is on it.
#[derive(Default)]
pub(super) struct Themes {
    /// The installed themes, as last read; none before the first time.
    installed: Option<Vec<ThemeRow>>,
    /// What the page lists: those, and the one in use if it is gone.
    pub(super) rows: Vec<ThemeRow>,
    /// What each theme seen was called, for one that goes.
    names: HashMap<String, SharedString>,
    /// Where a new theme goes, as the page writes it.
    folder: SharedString,
    reading: Option<Task<()>>,
    /// The files as they were when `installed` was read.
    stamp: Option<Stamp>,
    /// The window is not on any screen: minimized, covered, or the display
    /// asleep.
    unseen: bool,
    /// The rows the keyboard stops at, by theme, and [`DOOR`].
    stops: HashMap<String, FocusHandle>,
    /// The stop the keyboard is on, while the keyboard is what is used.
    pub(super) on: Option<String>,
    /// Where each stop was last drawn, in the window.
    drawn: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
    fade: Option<Fade>,
    /// Why the rows the look's theme took over are still (`surfaces`).
    pub(super) reasons: Reasons,
    /// How wide each word of the names and of the lines under them is drawn.
    words: Vec<f32>,
}

/// A change of theme on its way: the old look leaves, then the new arrives.
struct Fade {
    clock: Tween,
    /// The whole of it, in milliseconds, and the part the old look has.
    whole: u64,
    out: u64,
    /// The new look, until the old one has left.
    next: Option<Look>,
    _swap: Task<()>,
}

impl Settings {
    /// The id `appearance.theme` holds; none while Denial has not said.
    pub(super) fn theme_in_use(&self) -> Option<&str> {
        self.denial.document.as_ref()?;
        let kept = self.kept("appearance.theme").and_then(Value::as_str);
        Some(kept.unwrap_or(DENIAL))
    }

    /// The name of the theme in use: nothing until the themes are read.
    pub(super) fn theme_name(&self) -> SharedString {
        let row = self
            .theme_in_use()
            .and_then(|id| self.themes.rows.iter().find(|row| row.id == id));
        row.map(|row| row.name.clone()).unwrap_or_default()
    }

    /// Whether the themes, or the name of the one in use, are on screen.
    fn shows_themes(&self) -> bool {
        let shows = match &self.welcome {
            // Welcome names the theme that picks its surfaces.
            Some(welcome) => welcome.shows_look(),
            None => self.screen == Screen::Themes || self.screen.is_page("style"),
        };
        shows && !self.themes.unseen
    }

    /// The window came on a screen, or left all of them.
    pub(super) fn themes_seen(&mut self, seen: bool, cx: &mut Context<Self>) {
        self.themes.unseen = !seen;
        self.follow_themes(cx);
    }

    /// Reads the themes when a page that shows them opens, and looks for
    /// changes while it shows.
    pub(super) fn follow_themes(&mut self, cx: &mut Context<Self>) {
        if !self.shows_themes() {
            self.themes.reading = None;
            return;
        }
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
        let folder = themes::folder().unwrap_or_default();
        self.themes.folder = shown_path(&folder, home.as_deref()).into();
        self.themes.reading = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(last) = this.update(cx, |view, _| view.themes.stamp.clone()) else {
                    return;
                };
                let read = cx.background_spawn(async move {
                    let (stamp, themes) = themes::list_after(last.as_ref())?;
                    let rows: Vec<_> = themes.into_iter().map(ThemeRow::of).collect();
                    Some((stamp, rows))
                });
                if let Some((stamp, read)) = read.await {
                    let taken = this.update(cx, |view, cx| {
                        view.themes.stamp = Some(stamp);
                        view.take_themes(read, cx);
                    });
                    if taken.is_err() {
                        return;
                    }
                }
                cx.background_executor().timer(READ).await;
            }
        }));
    }

    /// Takes the installed themes as just read.
    pub(super) fn take_themes(&mut self, read: Vec<ThemeRow>, cx: &mut Context<Self>) {
        if self.themes.installed.as_ref() == Some(&read) {
            return;
        }
        let names = read.iter().map(|row| (row.id.clone(), row.name.clone()));
        self.themes.names.extend(names);
        self.themes.installed = Some(read);
        self.list_themes(cx);
    }

    /// Works the page's rows out again: the themes or the one in use changed.
    pub(super) fn list_themes(&mut self, cx: &mut Context<Self>) {
        let Some(installed) = self.themes.installed.clone() else {
            return;
        };
        self.settle_reasons();
        let rows = with_missing(installed, self.theme_in_use(), &self.themes.names);
        for id in rows.iter().filter(|row| row.usable).map(|row| &row.id) {
            self.themes
                .stops
                .entry(id.clone())
                .or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true));
        }
        if self.themes.rows != rows {
            self.themes.rows = rows;
            self.settle_theme(cx);
            cx.notify();
        }
    }

    /// Works out what follows from the look's theme and the themes' names, so
    /// a render only reads it.
    pub(super) fn settle_theme(&mut self, cx: &Context<Self>) {
        self.settle_reasons();
        let system = cx.text_system();
        let widths = |text, weight, size| {
            let mut font = self.font.clone();
            font.weight = weight;
            let font = system.resolve_font(&font);
            let wide = move |letter| {
                let advance = system.advance(font, px(size), letter);
                advance.map_or(size, |advance| f32::from(advance.width))
            };
            words(text).map(move |word| word.chars().map(wide).sum::<f32>())
        };
        let (title, body) = (self.title_size(), self.body_size());
        let words = self.themes.rows.iter().flat_map(|row| {
            widths(&row.name, self.medium(), title).chain(widths(&row.detail, self.regular(), body))
        });
        self.themes.words = words.collect();
    }

    /// The reasons by the name of the look's theme. A theme for the shell
    /// only leaves the apps Denial's look, so there it is the one in use.
    fn settle_reasons(&mut self) {
        let id = match self.look.theme.id {
            DENIAL => self.theme_in_use().unwrap_or(DENIAL),
            id => id,
        };
        self.themes.reasons = Reasons::of(self.themes.names.get(id), self.look.surfaces);
    }

    /// Whether the swatches leave the page to the words: where a word would
    /// break beside them and is whole without.
    fn words_need_the_swatch(&self) -> bool {
        let without = self.plan.content - 2.0 * self.row_pad() - self.icon_size() - self.row_gap();
        let beside = without - self.swatch_side() - self.row_gap();
        gives_way(self.themes.words.iter().copied(), beside, without)
    }

    /// The page's parts: the list with its line under it.
    pub(super) fn themes_screen(&self, layer: Layer, cx: &mut Context<Self>) -> Vec<Div> {
        if self.themes.rows.is_empty() {
            return Vec::new();
        }
        let in_use = self.theme_in_use();
        let swatches = !self.words_need_the_swatch();
        let indent = if swatches {
            self.row_pad() + self.swatch_side() + self.row_gap()
        } else {
            self.row_pad()
        };
        let rows = self.rows_island(self.themes.rows.iter(), indent, |row, _| {
            self.theme_row(row, in_use == Some(row.id.as_str()), swatches, layer, cx)
        });
        let space = &self.theme().space;
        let note = self
            .body_text(self.themes_note(), self.ink3())
            .pt(px(self.m(space.label_below)))
            .px(px(self.m(space.inset)));
        let list = div()
            .id("themes")
            .role(Role::RadioGroup)
            .aria_label(tr("Theme"))
            .child(rows);
        vec![div().flex().flex_col().child(list).child(note)]
    }

    /// The one line under the list: what stays the user's, or, while Denial's
    /// is the only theme there is, where another goes.
    fn themes_note(&self) -> SharedString {
        let installed = self.themes.installed.as_ref().map_or(0, Vec::len);
        if installed > 1 {
            return tr("Your accent, dark or light, roundness and font stay as you set them when the theme changes.").into();
        }
        fill(
            "To add a theme, put its file or folder in {folder}.",
            &[("folder", &self.themes.folder)],
        )
        .into()
    }

    /// One theme's row. One that cannot be used has its name faint and takes
    /// no tap; its reason stays as easy to read as any detail.
    fn theme_row(
        &self,
        theme: &ThemeRow,
        in_use: bool,
        swatches: bool,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let name = self
            .title_text(theme.name.clone())
            .when(!theme.usable, |name| {
                name.opacity(self.theme().states.disabled)
            });
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(self.m(self.theme().space.gap_line)))
            .child(name)
            .child(self.body_text(theme.detail.clone(), self.ink3()));
        let check = icon(Icon::Read, px(self.icon_size()), self.ink())
            .flex_none()
            .when(!in_use, |check| check.opacity(0.0));
        let id = theme.id.clone();
        let selector = format!("theme-{id}");
        let row = self
            .frame_lit(SharedString::from(id.clone()), false)
            .debug_selector(move || selector)
            .role(Role::RadioButton)
            .aria_label(format!("{}. {}", theme.name, theme.detail))
            .aria_toggled(if in_use {
                Toggled::True
            } else {
                Toggled::False
            })
            .aria_disabled(!theme.usable)
            .flex()
            .items_center()
            .gap(px(self.row_gap()))
            .children(swatches.then(|| self.swatch(theme)))
            .child(words)
            .child(check);
        if !theme.usable {
            return row.cursor_default();
        }
        let row = self.stop(row, &theme.id, layer);
        self.live(row, layer.live(), cx, move |this, _, cx| {
            this.pick_theme(&id, cx)
        })
    }

    /// Denial keeps `id` as the theme; no other key changes. The one in use
    /// is not written again.
    fn pick_theme(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.theme_in_use() == Some(id) || !can_be_kept(id) {
            return;
        }
        let id = id.to_owned();
        self.change(
            "Theme",
            move |document| denial::put(document, "appearance.theme", json!(id)),
            cx,
        );
        self.list_themes(cx);
    }

    fn swatch_side(&self) -> f32 {
        self.m(self.theme().spec(SWATCH))
    }

    /// The theme's ground, groups and controls as three bands of a square,
    /// its corner the theme's own at the user's roundness, as large to the
    /// square as it is to a row. An empty place where there is no look.
    fn swatch(&self, theme: &ThemeRow) -> Div {
        let side = self.swatch_side();
        let square = div().relative().flex_none().size(px(side));
        let Some((dark, light)) = theme.swatches else {
            return square;
        };
        let shown = match self.look.appearance {
            Appearance::Dark => dark,
            Appearance::Light => light,
        };
        let own = self.theme().radii.base;
        let roundness = if own > 0.0 {
            self.look.interface_radius / own
        } else {
            1.0
        };
        let radius = shell_length(shown.radius * roundness, self.theme().app_text_ratio);
        let row = self.m(self.theme().spec(SWATCH_OF));
        let corner = (radius * side / row).min(side / 2.0);
        let band = side / 3.0;
        // A band is a window on the whole rounded square in its colour: a
        // clip here is a rectangle, so the square itself has the corner. Each
        // reaches a little under the next, so no seam shows between them.
        let bands = [shown.ground, shown.tier1, shown.tier2]
            .into_iter()
            .enumerate();
        square.children(bands.map(|(ix, rgb)| {
            let top = ix as f32 * band;
            div()
                .absolute()
                .left_0()
                .top(px(top))
                .w(px(side))
                .h(px(if ix < 2 { band * 1.25 } else { band }))
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top(px(-top))
                        .size(px(side))
                        .rounded(px(corner))
                        .bg(solid(rgb)),
                )
        }))
    }
}

/// The keyboard on the page and on the row that opens it: Tab, and on the
/// page Up and Down, move between the rows; Enter or Space picks. Moving
/// changes nothing: a theme changes the whole desktop, so it is picked on
/// purpose.
impl Settings {
    /// `row` as a place the keyboard stops at, with a line around its
    /// highlight's shape while the keyboard is on it.
    pub(super) fn stop(&self, row: Stateful<Div>, id: &str, layer: Layer) -> Stateful<Div> {
        let Some(handle) = self.themes.stops.get(id).filter(|_| layer.live()) else {
            return row;
        };
        let drawn = self.themes.drawn.clone();
        let place = id.to_owned();
        let inset = px(self.m(self.theme().space.highlight));
        let ring = (self.themes.on.as_deref() == Some(id)).then(|| {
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
        row.track_focus(handle)
            .child(
                canvas(
                    move |bounds, _, _| {
                        drawn.borrow_mut().insert(place, bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full()
                .top_0()
                .left_0(),
            )
            .children(ring)
    }

    /// Before each draw: which stop the keyboard is on, and the focus back
    /// on the window from a row that is gone.
    pub(super) fn settle_stops(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let themes = &mut self.themes;
        if self.screen.is_page("style") {
            themes
                .stops
                .entry(DOOR.to_owned())
                .or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true));
        }
        let rows = &themes.rows;
        let mut lost = false;
        themes.stops.retain(|id, stop| {
            let there = id == DOOR || rows.iter().any(|row| row.usable && row.id == *id);
            lost |= !there && stop.is_focused(window);
            there
        });
        if lost {
            window.focus(&self.focus_handle, cx);
        }
        self.themes.on = self
            .focused_stop(window)
            .filter(|_| window.last_input_was_keyboard());
    }

    fn focused_stop(&self, window: &Window) -> Option<String> {
        let mut stops = self.themes.stops.iter();
        let (id, _) = stops.find(|(_, stop)| stop.is_focused(window))?;
        Some(id.clone())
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
        match event.keystroke.key.as_str() {
            "tab" if modifiers.shift => window.focus_prev(cx),
            "tab" => window.focus_next(cx),
            "down" if page => window.focus_next(cx),
            "up" if page => window.focus_prev(cx),
            _ => return,
        }
        cx.stop_propagation();
        self.reveal_stop(window);
        cx.notify();
    }

    /// Scrolls the page as far as it takes to show the whole of the row the
    /// keyboard is on, clear of the bar over it.
    fn reveal_stop(&mut self, window: &Window) {
        let row = self
            .focused_stop(window)
            .and_then(|id| self.themes.drawn.borrow().get(&id).copied());
        let Some(row) = row else { return };
        let screen = self.screen.clone();
        let scroll = self.scroll(&screen);
        let view = scroll.bounds();
        let (above, below) = if self.wide {
            (self.gap(), self.gap())
        } else {
            (self.content_top(&screen), self.list_bottom(Instant::now()))
        };
        let (top, bottom) = (view.top() + px(above), view.bottom() - px(below));
        let by = if row.top() < top {
            top - row.top()
        } else if row.bottom() > bottom {
            bottom - row.bottom()
        } else {
            return;
        };
        let mut offset = scroll.offset();
        offset.y = (offset.y + by).clamp(-scroll.max_offset().y, px(0.));
        scroll.set_offset(offset);
    }
}

/// A theme's change on the screen: the old look fades out, then the new one
/// in, on the same page at the same scroll.
impl Settings {
    /// Takes `look` as Denial's settings now give it, through a fade when
    /// it is another theme's.
    pub(super) fn receive_look(&mut self, look: Look, cx: &mut Context<Self>) {
        // Motion just turned off ends a fade that waits, too: dropped, its
        // timer no longer comes.
        if look.reduced_motion() {
            self.themes.fade = None;
            return self.take_look(look, cx);
        }
        if let Some(next) = self
            .themes
            .fade
            .as_mut()
            .and_then(|fade| fade.next.as_mut())
        {
            // The old look is leaving: what arrives is the newest.
            *next = look;
            return;
        }
        if look.theme.id == self.look.theme.id {
            self.themes.fade = None;
            return self.take_look(look, cx);
        }
        let whole = look.theme.timing.quick;
        let out = whole * LEAVES.0 / LEAVES.1;
        let clock = look.tween(whole);
        let wait = Duration::from_millis(out).mul_f32(look.duration_scale);
        self.themes.fade = Some(Fade {
            clock,
            whole,
            out,
            next: Some(look),
            _swap: cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |view, cx| {
                    let next = view.themes.fade.as_mut().and_then(|fade| fade.next.take());
                    if let Some(look) = next {
                        view.take_look(look, cx);
                    }
                });
            }),
        });
        cx.notify();
    }

    pub(super) fn theme_changing(&self, now: Instant) -> bool {
        self.themes
            .fade
            .as_ref()
            .is_some_and(|fade| fade.next.is_some() || fade.clock.running(now))
    }

    /// How much of the window's contents shows, while a theme changes.
    pub(super) fn theme_fade(&self, now: Instant) -> Option<f32> {
        let fade = self.themes.fade.as_ref()?;
        self.theme_changing(now).then(|| match fade.next {
            Some(_) => 1.0 - fade.clock.segment(0, fade.out).progress(now),
            None => {
                let arrives = fade.clock.segment(fade.out, fade.whole - fade.out);
                arrives.progress(now)
            }
        })
    }
}

#[cfg(test)]
#[path = "themes_tests.rs"]
mod tests;
