//! denial-portal's file chooser: which files an app opens, where it saves
//! one, or which folder it saves several into. Schema 1 of its dialog
//! socket (denial-portal `compositor/denial-portal/src/file_chooser.rs`).
//! The portal turns the answer into URIs; this dialog reads folders itself
//! and never writes a file.
//!
//! A drawer on the phone (`drawer`), a window on the desk. Its layout
//! is [`plan::plan`] of the surface's size; the parts are in `view`,
//! `crumbs`, `rows` and `foot`, the state here.

mod choices;
mod crumbs;
mod drawer;
mod drives;
mod fold;
mod follow;
mod foot;
mod fs;
mod glyphs;
mod kit;
mod layout;
mod measure;
mod mime;
mod panel;
mod places;
mod plan;
mod recent;
mod request;
mod rows;
mod search;
mod searching;
mod side;
mod store;
mod thumbs;
mod tiles;
mod tools;
mod view;
mod watch;

use std::path::{Path, PathBuf};

use denial_look_gpui::input::{Submitted, TextInput};
use gpui::{
    App, AppContext, Context, Entity, FocusHandle, Focusable, ListState, Subscription, Task, Window,
};
use serde_json::{Value, json};

use super::link::Link;
use super::{Frame, Receive};
use fs::{Clock, Entry, Listing, Order};
use kit::Kit;
use places::{Location, Place};
use request::{Mode, Request};

pub use glyphs::Assets;
pub use view::{bind_keys, window_options};

/// What the dialog is doing.
enum Phase {
    /// The request has not come yet.
    Waiting,
    Asking(Box<Request>),
    /// The answer or the cancel is sent; the portal ends the dialog.
    Answered,
}

pub struct FileChooser {
    kit: Kit,
    font: gpui::Font,
    phone: bool,
    link: Link,
    focus: FocusHandle,
    phase: Phase,
    /// The places shown: those from the files, then the drives.
    places: Vec<Place>,
    base_places: Vec<Place>,
    drives: Vec<drives::Drive>,
    /// One line over the folder until the next move: a drive was removed.
    notice: Option<String>,
    mounting: Option<Task<()>>,
    at: Location,
    /// The folders visited before this one, for Back.
    history: Vec<Location>,
    /// What the folder holds, as read.
    listing: Listing,
    /// What it shows: the listing without hidden files, through the
    /// filter, in order. Worked out when either changes, never in render.
    shown: Vec<Entry>,
    order: Order,
    hidden: bool,
    filter: Option<usize>,
    /// The app's choices as the user has them, in the request's order.
    values: Vec<String>,
    picked: Vec<PathBuf>,
    list: ListState,
    /// Save: the name field, and whether Save is armed to replace.
    name: Entity<TextInput>,
    armed: bool,
    /// Save many: the names the files take in this folder.
    saved_as: Vec<String>,
    clock: Clock,
    reading: Option<Task<()>>,
    /// The floating panel that is open, if one is.
    panel: Option<panel::Panel>,
    /// Each folder's order, kept across calls.
    store: store::Store,
    store_path: Option<PathBuf>,
    /// Search: the field, whether it is up, and what it found.
    query: Entity<TextInput>,
    searching: bool,
    found: Option<Vec<Entry>>,
    finding: Option<Task<()>>,
    /// The view the folder is in, and the one the user chose for it.
    view: store::View,
    chosen_view: Option<store::View>,
    /// The virtual list's items, and what they were worked out for.
    items: Vec<layout::Item>,
    items_key: Option<(u64, store::View, usize)>,
    shown_generation: u64,
    /// Thumbnails, and the task decoding them.
    pictures: tiles::Pictures,
    thumbing: Option<Task<()>>,
    want_pictures_later: bool,
    /// How the crumbs fold, kept while the folder and the room stay.
    crumbs: crumbs::Crumbs,
    /// Names cut in their middle to their rows, by the room they had.
    cuts: std::collections::HashMap<PathBuf, (i32, String)>,
    /// The phone's sheet on its way in and out, and the answer that
    /// waits for it to leave.
    slide: denial_look_gpui::sheet::SheetSlide,
    leaving: Option<Task<()>>,
    /// The MIME database, once read off the main thread, for filters by
    /// type; until then those match nothing.
    mimes: Option<std::sync::Arc<mime::Mimes>>,
    reading_mimes: Option<Task<()>>,
    _places: Vec<Option<Task<()>>>,
    _subscriptions: Vec<Subscription>,
}

impl FileChooser {
    pub fn new(frame: Frame, link: Link, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let Frame {
            look, phone, font, ..
        } = frame;
        let kit = Kit::new(look, phone);
        let name = cx.new(|cx| {
            let mut field = TextInput::new(denial_look_gpui::say("File name"), &kit.look, 1, cx);
            field.set_text_size(kit.title(), cx);
            field
        });
        let query = cx.new(|cx| {
            let mut field = TextInput::new(denial_look_gpui::say("Search"), &kit.look, 1, cx);
            field.set_text_size(kit.title(), cx);
            field
        });
        let subscriptions = vec![
            cx.observe(&name, |this, _, cx| this.name_changed(cx)),
            cx.observe(&query, |this, _, cx| this.query_changed(cx)),
            cx.subscribe(&name, |this, _, _: &Submitted, cx| this.accept(cx)),
            cx.observe_keyboard_inset(window, |_, _, cx| cx.notify()),
        ];
        // Laid out around the keyboard where the phone has one.
        window.handle_keyboard_inset();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        if !phone {
            // The window frame's close cancels, as Esc does; the portal then
            // ends the dialog.
            let this = cx.weak_entity();
            window.on_window_should_close(cx, move |_, cx| {
                let _ = this.update(cx, |this, cx| this.cancel(cx));
                false
            });
        }
        let device = if phone { "Phone storage" } else { "Computer" };
        // Two small files, read once before the first frame; again off the
        // main thread whenever either changes.
        let sources = places::read(device);
        let places = places::places(&sources, Path::is_dir);
        let followed = vec![
            Self::follow_places(&sources, device, cx),
            Self::follow_drives(cx),
        ];
        let store_path = store::path();
        let store = store_path.as_deref().map(store::load).unwrap_or_default();
        Self {
            kit,
            font,
            phone,
            link,
            focus,
            phase: Phase::Waiting,
            places: places.clone(),
            base_places: places,
            drives: Vec::new(),
            notice: None,
            mounting: None,
            at: Location::Recent,
            history: Vec::new(),
            listing: Listing::Loading,
            shown: Vec::new(),
            order: Order::Newest,
            hidden: false,
            filter: None,
            values: Vec::new(),
            picked: Vec::new(),
            list: denial_look_gpui::list_state(0),
            name,
            armed: false,
            saved_as: Vec::new(),
            clock: Clock::system(),
            reading: None,
            panel: None,
            store,
            store_path,
            query,
            searching: false,
            found: None,
            finding: None,
            view: store::View::List,
            chosen_view: None,
            items: Vec::new(),
            items_key: None,
            shown_generation: 0,
            pictures: tiles::Pictures::default(),
            thumbing: None,
            want_pictures_later: false,
            crumbs: crumbs::Crumbs::default(),
            cuts: std::collections::HashMap::new(),
            slide: Default::default(),
            leaving: None,
            mimes: None,
            reading_mimes: None,
            _places: followed,
            _subscriptions: subscriptions,
        }
    }

    fn request(&self) -> Option<&Request> {
        match &self.phase {
            Phase::Asking(request) => Some(request),
            _ => None,
        }
    }

    fn home(&self) -> PathBuf {
        self.places
            .iter()
            .find(|place| place.symbol == places::Symbol::Home)
            .and_then(|place| place.location.folder())
            .map_or_else(|| PathBuf::from("/"), Path::to_path_buf)
    }

    fn begin(&mut self, request: Request, window: &mut Window, cx: &mut Context<Self>) {
        let start = match request.folder.clone() {
            Some(folder) if folder.is_dir() => Location::Folder(folder),
            _ if request.starts_at_recent() => Location::Recent,
            _ => Location::Folder(self.home()),
        };
        self.filter = request.filter;
        // Each choice starts where the portal says (it gives every one a
        // value); one without is off, or on its first option.
        self.values = request
            .choices
            .iter()
            .map(|choice| match (&choice.value, choice.options.first()) {
                (value, _) if !value.is_empty() => value.clone(),
                (_, Some((id, _))) => id.clone(),
                (_, None) => "false".to_owned(),
            })
            .collect();
        if request.mode == Mode::Save {
            let name = request.name.clone();
            let stem = stem_length(&name);
            self.name.update(cx, |field, cx| {
                field.set_text(name, cx);
                field.select(0..stem, cx);
            });
            let handle = self.name.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
        }
        let by_type = request.filters.iter().any(|filter| {
            filter
                .patterns
                .iter()
                .any(|pattern| matches!(pattern, request::Pattern::Mime(_)))
        });
        if by_type {
            self.read_mimes(cx);
        }
        self.phase = Phase::Asking(Box::new(request));
        self.go(start, false, cx);
    }

    /// Reads the MIME database off the main thread, then shows the folder
    /// through it.
    fn read_mimes(&mut self, cx: &mut Context<Self>) {
        self.reading_mimes = Some(cx.spawn(async move |this, cx| {
            let mimes = cx
                .background_spawn(async { std::sync::Arc::new(mime::Mimes::load()) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.mimes = Some(mimes);
                this.refresh_shown();
                cx.notify();
            });
        }));
    }

    /// Shows `location`; `remember` keeps where the picker was for Back.
    fn go(&mut self, location: Location, remember: bool, cx: &mut Context<Self>) {
        if let Location::Unmounted(object) = location {
            return self.mount(object, cx);
        }
        self.notice = None;
        if remember && location != self.at {
            self.history.push(self.at.clone());
        }
        self.at = location;
        self.armed = false;
        self.end_search(cx);
        self.name_search_scope(cx);
        // The order the user chose for this folder, else newest first.
        let chosen = self.at.folder().and_then(|folder| self.store.get(folder));
        self.order = chosen
            .and_then(|chosen| chosen.order)
            .unwrap_or(Order::Newest);
        self.chosen_view = chosen.and_then(|chosen| chosen.view);
        self.listing = Listing::Loading;
        self.refresh_shown();
        let folder = self.at.folder().map(Path::to_path_buf);
        let clock = self.clock;
        self.reading = Some(cx.spawn(async move |this, cx| {
            let listing = cx
                .background_spawn(async move {
                    match folder {
                        Some(folder) => fs::read_folder(&folder, clock),
                        None => recent::read(clock),
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.listing = listing;
                this.refresh_shown();
                this.reading = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Works out what the folder shows and what Save many's files are
    /// called in it: whenever the listing, the filter or the order changes.
    fn refresh_shown(&mut self) {
        let filter = self
            .filter
            .and_then(|index| self.request()?.filters.get(index));
        let mimes = self.mimes.as_deref();
        self.shown = match (&self.found, &self.listing) {
            (Some(found), _) => fs::shown(found, true, filter, mimes, self.order),
            (None, Listing::Ready(entries)) => {
                fs::shown(entries, self.hidden, filter, mimes, self.order)
            }
            (None, _) => Vec::new(),
        };
        self.saved_as = self.unique_names();
        let saving = self
            .request()
            .is_some_and(|request| request.mode != Mode::Open);
        // Search results are rows with where they are; else the folder's
        // own view, or the one its pictures suggest.
        self.view = match (&self.found, self.chosen_view) {
            (Some(_), _) => store::View::List,
            (None, Some(view)) => view,
            (None, None) => layout::default_view(&self.shown, saving),
        };
        self.shown_generation += 1;
        self.want_pictures_later = true;
    }

    /// The list's items for the columns `plan` gives, worked out when what
    /// the folder shows, its view or the columns changed.
    fn refresh_items(&mut self, plan: &plan::Plan, cx: &mut Context<Self>) {
        let key = (self.shown_generation, self.view, plan.tile_columns);
        if self.items_key == Some(key) {
            return;
        }
        let same_folder = self
            .items_key
            .is_some_and(|(generation, ..)| generation == key.0);
        self.items = layout::items(&self.shown, self.view, plan.tile_columns);
        self.items_key = Some(key);
        if same_folder {
            // The columns changed: the same place, as near as the items allow.
            denial_look_gpui::keep_count(&self.list, self.items.len());
        } else {
            // What it shows changed: from its top again.
            self.list.reset(self.items.len());
        }
        if std::mem::take(&mut self.want_pictures_later) {
            self.want_pictures(cx);
        }
    }

    /// Save many: each file's name in this folder, " (1)" and on where it
    /// is taken, by a file there or by an earlier file of the same call.
    fn unique_names(&self) -> Vec<String> {
        let (Some(request), Listing::Ready(entries)) = (self.request(), &self.listing) else {
            return Vec::new();
        };
        if request.mode != Mode::SaveFiles {
            return Vec::new();
        }
        // Every name there, hidden ones too, whatever the folder shows.
        request::unique_names(
            &request.files,
            entries.iter().map(|entry| entry.name.as_str()),
        )
    }

    fn back(&mut self, cx: &mut Context<Self>) {
        if self.close_panel(cx) {
            return;
        }
        if self.searching {
            return self.end_search(cx);
        }
        if self.armed {
            self.armed = false;
            return cx.notify();
        }
        match self.history.pop() {
            Some(location) => self.go(location, false, cx),
            None => self.cancel(cx),
        }
    }

    fn up(&mut self, cx: &mut Context<Self>) {
        let parent = self
            .at
            .folder()
            .and_then(Path::parent)
            .map(Path::to_path_buf);
        if let Some(parent) = parent {
            self.go(Location::Folder(parent), true, cx);
        }
    }

    /// A tap on entry `ix`.
    fn tap(&mut self, ix: usize, double: bool, cx: &mut Context<Self>) {
        let Some(entry) = self.shown.get(ix).cloned() else {
            return;
        };
        if entry.is_folder() {
            return self.go(Location::Folder(entry.path), true, cx);
        }
        let Some(request) = self.request() else {
            return;
        };
        match request.mode {
            Mode::Save => {
                self.name
                    .update(cx, |field, cx| field.set_text(entry.name.clone(), cx));
                self.armed = false;
            }
            Mode::SaveFiles => {}
            Mode::Open if request.directory => {}
            Mode::Open if request.multiple => {
                match self.picked.iter().position(|path| *path == entry.path) {
                    Some(at) => {
                        self.picked.remove(at);
                    }
                    None => self.picked.push(entry.path),
                }
            }
            Mode::Open => {
                self.picked = vec![entry.path];
                // A tap answers at once on the phone; a double click on the desk.
                if self.kit.touch() || double {
                    return self.accept(cx);
                }
            }
        }
        cx.notify();
    }

    /// What Save would write: the folder shown and the name in the field.
    fn save_target(&self, cx: &App) -> Option<PathBuf> {
        let name = self.name.read(cx).text().trim().to_owned();
        let folder = self.at.folder()?;
        request::plain_name(&name).then(|| folder.join(name))
    }

    fn name_changed(&mut self, cx: &mut Context<Self>) {
        if self.armed {
            self.armed = false;
        }
        cx.notify();
    }

    /// The one button, Enter in the name field, or a tap that answers.
    fn accept(&mut self, cx: &mut Context<Self>) {
        let Some(request) = self.request() else {
            return;
        };
        let paths: Vec<PathBuf> = match request.mode {
            Mode::Open if request.directory => self
                .at
                .folder()
                .map(Path::to_path_buf)
                .into_iter()
                .collect(),
            Mode::Open => self.picked.clone(),
            Mode::Save => {
                let Some(target) = self.save_target(cx) else {
                    return;
                };
                // Over a file that is there: the first press arms, the second replaces.
                if request::save_press(target.exists(), self.armed) == request::SavePress::Arm {
                    self.armed = true;
                    return cx.notify();
                }
                vec![target]
            }
            Mode::SaveFiles => match self.at.folder() {
                Some(folder) if matches!(self.listing, Listing::Ready(_)) => {
                    self.saved_as.iter().map(|name| folder.join(name)).collect()
                }
                _ => return,
            },
        };
        if paths.is_empty() {
            return;
        }
        let choices: Vec<(String, String)> = request
            .choices
            .iter()
            .zip(&self.values)
            .map(|(choice, value)| (choice.id.clone(), value.clone()))
            .collect();
        let message = request::answer(&paths, &choices, self.filter);
        self.send(&message, cx);
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        match self.phase {
            Phase::Answered => {}
            Phase::Waiting => cx.quit(),
            Phase::Asking(_) => self.send(&json!({"type": "cancel"}), cx),
        }
    }

    /// Answers, on the phone once the sheet has left.
    fn send(&mut self, message: &Value, cx: &mut Context<Self>) {
        self.phase = Phase::Answered;
        if self.phone {
            return self.send_after_leaving(message.clone(), cx);
        }
        self.send_now(message, cx);
    }

    fn send_now(&mut self, message: &Value, cx: &mut Context<Self>) {
        // The portal ends this process once it has the answer.
        if self.link.send(message).is_err() {
            cx.quit();
        }
        cx.notify();
    }
}

/// The length of a name's stem: what the field selects, leaving the
/// extension ("shot.png" selects "shot").
fn stem_length(name: &str) -> usize {
    match name.rfind('.') {
        Some(dot) if dot > 0 => dot,
        _ => name.len(),
    }
}

impl Receive for FileChooser {
    fn receive(&mut self, message: Value, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.phase, Phase::Waiting) {
            return;
        }
        if let Some(request) = Request::parse(&message) {
            self.begin(request, window, cx);
        }
    }
}

impl Focusable for FileChooser {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
