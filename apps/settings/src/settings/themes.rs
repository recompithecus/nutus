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

use std::collections::HashMap;
use std::time::{Duration, Instant};

use denial_look::theme::shell_length;
use denial_look::themes::{self, Listed, Source, Stamp, Swatch};
use denial_look::words::{fill, tr};
use denial_look::{Appearance, Look, Metric, Tween};
use denial_look_gpui::{Icon, icon, solid};
use gpui::{Context, Div, Role, SharedString, Stateful, Task, Toggled, div, prelude::*, px};
use serde_json::{Value, json};

use super::surfaces::Reasons;
use super::theme_list::ThemeList;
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
            name: match theme.name.trim() {
                "" => theme.id.clone().into(),
                name => name.to_owned().into(),
            },
            id: theme.id,
        }
    }

    /// The theme in use, `id`, once it is no longer installed.
    fn missing(id: &str, name: SharedString) -> Self {
        Self {
            name,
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

/// Whether room is to be made for `words`, the narrowest first: one is too wide for `beside`
/// and fits in `without`. A word too wide for either breaks in both, so it
/// takes nothing from the page.
fn gives_way(words: &[f32], beside: f32, without: f32) -> bool {
    let next = words.partition_point(|&word| word <= beside);
    words.get(next).is_some_and(|&word| word <= without)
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
    name_of: impl Fn(&str) -> SharedString,
) -> Vec<ThemeRow> {
    let Some(id) = in_use.filter(|id| installed.iter().all(|row| row.id != **id)) else {
        return installed;
    };
    let row = ThemeRow::missing(id, name_of(id));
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
    /// The rows as the page draws them, and the keyboard on them.
    pub(super) list: ThemeList,
    /// The one line under the rows.
    note: SharedString,
    fade: Option<Fade>,
    /// Why the rows the look's theme took over are still (`surfaces`).
    pub(super) reasons: Reasons,
    /// How wide each word of the names and of the lines under them is drawn,
    /// the narrowest first.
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

    /// The name of the theme in use, never empty: while Denial does not
    /// answer, the look's theme is the one.
    pub(super) fn theme_name(&self) -> SharedString {
        self.name_of(self.theme_in_use().unwrap_or(self.look.theme.id))
    }

    /// What the theme `id` is called: its id until the list has been read, or
    /// when it was never in it.
    fn name_of(&self, id: &str) -> SharedString {
        match self.themes.names.get(id) {
            Some(name) => name.clone(),
            None if id == DENIAL => "Denial".into(),
            None => id.to_owned().into(),
        }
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
        self.make_door(cx);
        // Once as the window opens, wherever: a page that names a theme then
        // has the name from its first frame.
        let first = self.themes.installed.is_none();
        if !self.shows_themes() && !first {
            self.themes.reading = None;
            return;
        }
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
        let folder = themes::folder().unwrap_or_default();
        self.themes.folder = shown_path(&folder, home.as_deref()).into();
        self.themes.reading = Some(cx.spawn(async move |this, cx| {
            loop {
                let asked = this.update(cx, |view, _| {
                    (view.themes.stamp.clone(), view.shows_themes())
                });
                let Ok((last, follows)) = asked else {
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
                if !follows {
                    return;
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
        let rows = with_missing(installed, self.theme_in_use(), |id| self.name_of(id));
        if self.themes.rows != rows {
            self.themes.list.reconcile(&self.themes.rows, &rows, cx);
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
        let mut words: Vec<_> = words.collect();
        words.sort_by(f32::total_cmp);
        self.themes.words = words;
        self.themes.note = self.themes_note_words();
        // The rows may be of another height now; the place is kept.
        self.themes.list.state.remeasure();
    }

    /// The reasons by the name of the look's theme. A theme for the shell
    /// only leaves the apps Denial's look, so there it is the one in use.
    fn settle_reasons(&mut self) {
        let id = match self.look.theme.id {
            DENIAL => self.theme_in_use().unwrap_or(DENIAL),
            id => id,
        };
        self.themes.reasons = Reasons::of(&self.name_of(id), self.look.surfaces);
    }

    /// Whether the swatches leave the page to the words: where a word would
    /// break beside them and is whole without.
    pub(super) fn words_need_the_swatch(&self) -> bool {
        let without = self.plan.content - 2.0 * self.row_pad() - self.icon_size() - self.row_gap();
        let beside = without - self.swatch_side() - self.row_gap();
        gives_way(&self.themes.words, beside, without)
    }

    /// The one line under the list.
    pub(super) fn themes_note(&self) -> Div {
        let space = &self.theme().space;
        self.body_text(self.themes.note.clone(), self.ink3())
            .pt(px(self.m(space.label_below)))
            .px(px(self.m(space.inset)))
    }

    /// What it says: what stays the user's, or, while Denial's is the only
    /// theme there is, where another goes.
    fn themes_note_words(&self) -> SharedString {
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
    pub(super) fn theme_row(
        &self,
        theme: &ThemeRow,
        swatches: bool,
        layer: Layer,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let in_use = self.theme_in_use() == Some(theme.id.as_str());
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

    pub(super) fn swatch_side(&self) -> f32 {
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
