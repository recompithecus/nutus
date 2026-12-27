//! A compositor with no screen: the globals the provider needs, one seat and
//! `denial-widget-v1` as deniald speaks it. Tests place tiles on it and read
//! what is committed.

mod protocol;
mod requests;

use std::collections::HashMap;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use quota_widget::provider::{self, End, Options};
use wayland_protocols::wp::fractional_scale::v1::server::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1;
use wayland_protocols::wp::viewporter::server::wp_viewporter::WpViewporter;
use wayland_protocols::xdg::activation::v1::server::xdg_activation_v1::XdgActivationV1;
use wayland_server::backend::{ClientData, ObjectId};
use wayland_server::protocol::{
    wl_compositor::WlCompositor, wl_seat::WlSeat, wl_shm::WlShm, wl_surface::WlSurface,
    wl_touch::WlTouch,
};
use wayland_server::{Client, Display, Resource};

use protocol::denial_widget_manager_v1::DenialWidgetManagerV1;
use protocol::denial_widget_source_v1::{DenialWidgetSourceV1, RejectReason};
use protocol::denial_widget_v1::{DenialWidgetV1, State as WidgetState};

/// 2.25 in the protocol's 120ths.
const SCALE_120: u32 = 270;
const PATIENCE: Duration = Duration::from_secs(20);

/// A committed picture.
#[derive(Clone, Debug)]
pub struct Picture {
    pub pixels: (u32, u32),
    pub logical: (i32, i32),
    /// The newest configure was acknowledged before the commit.
    pub acknowledged: bool,
    /// How many of its pixels are far from grey: marks and news, not text.
    pub coloured: usize,
}

struct Placed {
    widget: DenialWidgetV1,
    surface: Option<WlSurface>,
    size: (u32, u32),
    serial: u32,
    acknowledged: u32,
    status: Option<(u32, u32)>,
}

struct Shell {
    registered: Option<(DenialWidgetSourceV1, String)>,
    placed: HashMap<String, Placed>,
    alive: usize,
    pictures: Vec<(String, Picture)>,
    logical: HashMap<ObjectId, (i32, i32)>,
    touch: Option<WlTouch>,
    /// The serial and the app of each activation token asked for.
    tokens: Vec<(u32, String)>,
    serial: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Ended {
    NotWanted,
    Error,
}

pub struct Compositor {
    display: Option<Display<Shell>>,
    client: Client,
    shell: Shell,
    provider: Option<JoinHandle<Ended>>,
    /// The pictures already given to the test.
    seen: usize,
}

struct Anyone;
impl ClientData for Anyone {}

impl Compositor {
    /// Starts a provider on a thread, connected to this compositor.
    pub fn start(options: Options) -> Self {
        let display = Display::<Shell>::new().unwrap();
        let mut handle = display.handle();
        handle.create_global::<Shell, WlCompositor, ()>(5, ());
        handle.create_global::<Shell, WlShm, ()>(1, ());
        handle.create_global::<Shell, WlSeat, ()>(5, ());
        handle.create_global::<Shell, WpViewporter, ()>(1, ());
        handle.create_global::<Shell, WpFractionalScaleManagerV1, ()>(1, ());
        handle.create_global::<Shell, XdgActivationV1, ()>(1, ());
        handle.create_global::<Shell, DenialWidgetManagerV1, ()>(1, ());
        let (ours, theirs) = UnixStream::pair().unwrap();
        let client = handle.insert_client(ours, Arc::new(Anyone)).unwrap();
        let provider = std::thread::spawn(move || {
            let connection = wayland_client::Connection::from_socket(theirs).unwrap();
            match provider::serve(connection, options) {
                Ok(End::NotWanted(_)) => Ended::NotWanted,
                Err(_) => Ended::Error,
            }
        });
        Self {
            display: Some(display),
            client,
            shell: Shell {
                registered: None,
                placed: HashMap::new(),
                alive: 0,
                pictures: Vec::new(),
                logical: HashMap::new(),
                touch: None,
                tokens: Vec::new(),
                serial: 100,
            },
            provider: Some(provider),
            seen: 0,
        }
    }

    fn turn(&mut self) {
        if let Some(display) = &mut self.display {
            display.dispatch_clients(&mut self.shell).unwrap();
            // A provider that has ended is no client any more.
            let _ = display.flush_clients();
        }
        std::thread::sleep(Duration::from_millis(2));
    }

    pub fn run_for(&mut self, time: Duration) {
        let until = Instant::now() + time;
        while Instant::now() < until {
            self.turn();
        }
    }

    #[track_caller]
    pub fn wait_until(&mut self, done: impl Fn(&Self) -> bool) {
        let until = Instant::now() + PATIENCE;
        while !done(self) {
            assert!(Instant::now() < until, "waited in vain");
            self.turn();
        }
    }

    /// The name the provider registered under.
    #[track_caller]
    pub fn registered(&mut self) -> String {
        self.wait_until(|this| this.shell.registered.is_some());
        self.shell.registered.as_ref().unwrap().1.clone()
    }

    fn source(&self) -> DenialWidgetSourceV1 {
        self.shell.registered.as_ref().unwrap().0.clone()
    }

    pub fn place(&mut self, instance: &str, kind: &str, size: (u32, u32)) {
        let handle = self.display.as_ref().unwrap().handle();
        let widget = self
            .client
            .create_resource::<DenialWidgetV1, String, Shell>(&handle, 1, instance.to_owned())
            .unwrap();
        self.shell.alive += 1;
        let sizes = [size.0, size.1].map(u32::to_ne_bytes).concat();
        self.source().instance(
            &widget,
            instance.to_owned(),
            kind.to_owned(),
            sizes,
            0,
            String::new(),
        );
        self.shell.placed.insert(
            instance.to_owned(),
            Placed {
                widget,
                surface: None,
                size,
                serial: 0,
                acknowledged: 0,
                status: None,
            },
        );
        self.source().instances_done(1);
    }

    pub fn set_live(&mut self, instance: &str, live: bool) {
        self.shell.placed[instance].widget.state(if live {
            WidgetState::Live
        } else {
            WidgetState::Frozen
        });
    }

    pub fn configure(&mut self, instance: &str, size: (u32, u32)) {
        let placed = self.shell.placed.get_mut(instance).unwrap();
        placed.size = size;
        placed.serial += 1;
        placed.widget.configure(placed.serial, size.0, size.1, 0);
    }

    pub fn remove(&mut self, instance: &str) {
        self.shell.placed.remove(instance).unwrap().widget.removed();
    }

    /// The first picture on a tile that no test has seen yet.
    #[track_caller]
    pub fn next_picture(&mut self, instance: &str) -> Picture {
        let seen = self.seen;
        let new = move |this: &Self| {
            this.shell.pictures[seen..]
                .iter()
                .position(|(name, _)| name == instance)
        };
        self.wait_until(|this| new(this).is_some());
        let at = seen + new(self).unwrap();
        self.seen = at + 1;
        self.shell.pictures[at].1.clone()
    }

    pub fn pictures(&self, instance: &str) -> usize {
        let on = |(name, _): &&(String, Picture)| name == instance;
        self.shell.pictures.iter().filter(on).count()
    }

    /// The status and its flags, as the provider reported them last.
    pub fn status(&self, instance: &str) -> Option<(u32, u32)> {
        self.shell.placed[instance].status
    }

    /// A finger down and up on a tile; `taken` as the shell takes a swipe.
    /// Gives the serial of the press.
    pub fn touch(&mut self, instance: &str, taken: bool) -> u32 {
        self.wait_until(|this| this.shell.touch.is_some());
        self.shell.serial += 2;
        let serial = self.shell.serial;
        let placed = &self.shell.placed[instance];
        let touch = self.shell.touch.as_ref().unwrap();
        let surface = placed.surface.as_ref().unwrap();
        touch.down(serial, 1000, surface, 0, 40.0, 40.0);
        touch.frame();
        if taken {
            // deniald sends no `up` after it.
            placed.widget.cancel_touch();
        } else {
            touch.up(serial + 1, 1080, 0);
            touch.frame();
        }
        serial
    }

    pub fn tokens(&self) -> &[(u32, String)] {
        &self.shell.tokens
    }

    pub fn widgets_alive(&self) -> usize {
        self.shell.alive
    }

    pub fn reject(&mut self) {
        self.source().rejected(RejectReason::ProviderExists);
    }

    pub fn disconnect(&mut self) {
        self.display = None;
    }

    #[track_caller]
    pub fn ended(&mut self) -> Ended {
        self.wait_until(|this| this.provider.as_ref().unwrap().is_finished());
        self.provider.take().unwrap().join().unwrap()
    }
}

impl Shell {
    fn placed_on(&mut self, surface: &WlSurface) -> Option<(&String, &mut Placed)> {
        self.placed.iter_mut().find(|(_, placed)| {
            placed
                .surface
                .as_ref()
                .is_some_and(|on| on.id() == surface.id())
        })
    }
}
