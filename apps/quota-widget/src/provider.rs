//! The provider: one process that supplies every placed tile, as Denial's
//! `docs/protocol/widget-v1.md` describes.
//!
//! One thread draws and talks to the compositor. A thread for each answer
//! reads the router ([`crate::fetch`]), and one follows Denial's settings.
//! While every tile is frozen nothing is drawn and nobody is asked.

mod events;
mod picture;
mod polls;
mod previews;
mod protocol;
mod taps;
mod tile;

use std::error::Error;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use calloop::channel::{self, Channel, Sender};
use calloop::timer::{TimeoutAction, Timer};
use calloop::{EventLoop, LoopHandle, RegistrationToken};
use calloop_wayland_source::WaylandSource;
use denial_look::{Look, SettingsWatch};
use jiff::Timestamp;
use wayland_client::globals::{GlobalList, registry_queue_init};
use wayland_client::protocol::{wl_compositor, wl_pointer, wl_seat, wl_shm, wl_touch};
use wayland_client::{Connection, QueueHandle};
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1;
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;

use crate::board::{Face, Trouble};
use crate::canvas::Fonts;
use crate::quota::Reading;
use crate::style::Style;
use crate::{fetch, settings};
pub use polls::Pace;
use polls::Polls;
use protocol::DenialWidgetManagerV1;
use taps::Taps;
use tile::Tile;

/// The provider's folder under `denial/widget-providers`.
pub const PROVIDER_ID: &str = "denial-quota";

const ROUTER: &str = "https://cliproxyapi.hummingbird-lake.ts.net/quota";
/// The plugin's page, as Settings is asked for it.
const PAGE: &str = "--page=plugin:denial_quota.settings";
const EVERY: Duration = Duration::from_secs(120);
const RETRY: Duration = Duration::from_secs(30);
const TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Debug)]
pub struct Options {
    /// Where the router answers with its quota.
    pub url: String,
    /// What a tap starts.
    pub settings: Vec<String>,
    pub pace: Pace,
    pub timeout: Duration,
    /// `$XDG_CACHE_HOME`.
    pub cache: Option<PathBuf>,
}

impl Options {
    /// `DENIAL_QUOTA_URL` names another router, and `DENIAL_SETTINGS_BINARY`
    /// another Settings, as it does for the shell.
    pub fn from_env() -> Self {
        let var = |name| std::env::var(name).ok().filter(|value| !value.is_empty());
        let binary = var("DENIAL_SETTINGS_BINARY").unwrap_or_else(|| "denial-settings".into());
        Self {
            url: var("DENIAL_QUOTA_URL").unwrap_or_else(|| ROUTER.into()),
            settings: vec![binary, PAGE.into()],
            pace: Pace {
                every: EVERY,
                retry: RETRY,
            },
            timeout: TIMEOUT,
            cache: var("XDG_CACHE_HOME")
                .map(PathBuf::from)
                .filter(|dir| dir.is_absolute())
                .or_else(|| var("HOME").map(|home| PathBuf::from(home).join(".cache"))),
        }
    }
}

/// Why the provider ended without an error.
#[derive(Debug)]
pub enum End {
    /// The compositor has no widgets, or will not take this provider.
    NotWanted(&'static str),
}

/// What the other threads say.
enum News {
    Answer(Result<Reading, Trouble>),
    Look(Look),
}

struct Globals {
    compositor: wl_compositor::WlCompositor,
    shm: wl_shm::WlShm,
    viewporter: WpViewporter,
    scales: Option<WpFractionalScaleManagerV1>,
    activation: Option<XdgActivationV1>,
}

struct Provider {
    options: Options,
    queue: QueueHandle<Provider>,
    globals: Globals,
    seat: Option<wl_seat::WlSeat>,
    touch: Option<wl_touch::WlTouch>,
    mouse: Option<wl_pointer::WlPointer>,
    tiles: Vec<Tile>,
    taps: Taps<wayland_client::backend::ObjectId>,
    /// Where the pointer is: its tile and the place on it.
    pointer: Option<(wayland_client::backend::ObjectId, (f64, f64))>,
    fonts: Fonts,
    style: Style,
    reading: Option<Reading>,
    trouble: Option<Trouble>,
    polls: Polls,
    timers: LoopHandle<'static, Provider>,
    timer: Option<RegistrationToken>,
    news: Sender<News>,
    end: Option<End>,
}

/// Runs until the compositor goes, which is an error, or does not want it.
pub fn run(options: Options) -> Result<End, Box<dyn Error>> {
    serve(Connection::connect_to_env()?, options)
}

/// [`run`] on a connection already made.
pub fn serve(connection: Connection, options: Options) -> Result<End, Box<dyn Error>> {
    let (list, events) = registry_queue_init::<Provider>(&connection)?;
    let queue = events.handle();
    let Ok(manager) = list.bind::<DenialWidgetManagerV1, _, _>(&queue, 1..=1, ()) else {
        return Ok(End::NotWanted("this compositor has no home widgets"));
    };
    let globals = Globals::bind(&list, &queue)?;
    let seat = list.bind(&queue, 1..=5, ()).ok();
    manager.register_source(PROVIDER_ID.to_owned(), &queue, ());
    manager.destroy();

    let mut events_loop = EventLoop::<'static, Provider>::try_new()?;
    let handle = events_loop.handle();
    WaylandSource::new(connection, events).insert(handle.clone())?;
    let (news, incoming) = channel::channel();
    listen(&handle, incoming)?;
    follow_look(news.clone());

    let mut provider = Provider {
        queue,
        globals,
        seat,
        touch: None,
        mouse: None,
        tiles: Vec::new(),
        taps: Taps::new(),
        pointer: None,
        fonts: Fonts::default(),
        style: Style::of(&Look::load()),
        reading: None,
        trouble: None,
        polls: Polls::new(options.pace),
        timers: handle,
        timer: None,
        news,
        end: None,
        options,
    };
    loop {
        events_loop.dispatch(None, &mut provider)?;
        if let Some(end) = provider.end.take() {
            return Ok(end);
        }
    }
}

impl Globals {
    fn bind(list: &GlobalList, queue: &QueueHandle<Provider>) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            compositor: list.bind(queue, 4..=6, ())?,
            shm: list.bind(queue, 1..=1, ())?,
            viewporter: list.bind(queue, 1..=1, ())?,
            scales: list.bind(queue, 1..=1, ()).ok(),
            activation: list.bind(queue, 1..=1, ()).ok(),
        })
    }
}

fn listen(
    handle: &LoopHandle<'static, Provider>,
    incoming: Channel<News>,
) -> Result<(), Box<dyn Error>> {
    handle
        .insert_source(incoming, |event, (), provider| match event {
            channel::Event::Msg(News::Answer(answer)) => provider.answered(answer),
            channel::Event::Msg(News::Look(look)) => provider.restyle(&look),
            channel::Event::Closed => {}
        })
        .map_err(|error| error.error)?;
    Ok(())
}

/// Follows Denial's settings on a thread of its own, for as long as they can
/// be followed: without it a new theme shows on the next start.
fn follow_look(news: Sender<News>) {
    std::thread::spawn(move || {
        let mut watch = match SettingsWatch::new() {
            Ok(watch) => watch,
            Err(error) => {
                eprintln!("quota widget: Denial's settings are not followed: {error}");
                return;
            }
        };
        while async_io::block_on(watch.changed()).is_ok() {
            if news.send(News::Look(Look::load())).is_err() {
                return;
            }
        }
    });
}

impl Provider {
    /// Asks the router now, or sets the timer for when to.
    fn plan(&mut self) {
        if let Some(timer) = self.timer.take() {
            self.timers.remove(timer);
        }
        let live = self.tiles.iter().any(|tile| tile.live);
        match self.polls.next(SystemTime::now(), live) {
            None => {}
            Some(Duration::ZERO) => self.ask(),
            Some(wait) => {
                let timer = self.timers.insert_source(
                    Timer::from_duration(wait),
                    |_, (), provider: &mut Provider| {
                        provider.timer = None;
                        provider.plan();
                        TimeoutAction::Drop
                    },
                );
                match timer {
                    Ok(timer) => self.timer = Some(timer),
                    Err(error) => eprintln!("quota widget: no timer: {error}"),
                }
            }
        }
    }

    fn ask(&mut self) {
        self.polls.asked();
        let news = self.news.clone();
        fetch::read(
            self.options.url.clone(),
            self.options.timeout,
            move |answer| {
                // The provider is gone, and with it who asked.
                let _ = news.send(News::Answer(answer));
            },
        );
    }

    fn answered(&mut self, answer: Result<Reading, Trouble>) {
        self.polls.answered(SystemTime::now(), answer.is_ok());
        match answer {
            Ok(reading) => {
                self.reading = Some(reading);
                self.trouble = None;
            }
            Err(trouble) => self.trouble = Some(trouble),
        }
        self.draw_all();
        self.plan();
    }

    fn restyle(&mut self, look: &Look) {
        self.style = Style::of(look);
        for tile in &mut self.tiles {
            tile.forget_shown();
        }
        if let Some(cache) = &self.options.cache {
            // They show the look from before. The picker asks again.
            previews::forget(cache);
        }
        self.draw_all();
    }

    fn draw_all(&mut self) {
        for index in 0..self.tiles.len() {
            self.draw(index);
        }
    }

    /// Draws a live tile when it would show something else than it does.
    fn draw(&mut self, index: usize) {
        let now = Timestamp::now();
        let Some(tile) = self.tiles.get_mut(index).filter(|tile| tile.live) else {
            return;
        };
        // Until the first answer the shell shows its own placeholder.
        let Some(face) = Face::new(self.reading.as_ref(), self.trouble, now) else {
            return;
        };
        tile.show(
            face,
            &mut self.fonts,
            &self.style,
            &self.globals,
            &self.queue,
        );
    }

    /// Opens Settings on the Quota page. The press's serial earns a token
    /// that lets its window come forward.
    fn tapped(&mut self, surface: &wayland_client::backend::ObjectId, serial: u32) {
        let tile = self.tiles.iter().find(|tile| tile.is(surface));
        let (Some(activation), Some(seat), Some(tile)) =
            (&self.globals.activation, &self.seat, tile)
        else {
            settings::open(&self.options.settings, None);
            return;
        };
        let token = activation.get_activation_token(&self.queue, ());
        token.set_serial(serial, seat);
        token.set_surface(tile.surface());
        token.set_app_id(settings::APP_ID.to_owned());
        token.commit();
    }
}
