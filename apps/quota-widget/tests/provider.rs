//! The provider against a compositor's side of `denial-widget-v1` and a
//! router on this machine: what it says, when it asks and what it draws.

mod compositor;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use compositor::{Compositor, Ended};
use quota_widget::provider::{Options, Pace};

const EXAMPLE: &str = quota_widget::EXAMPLE.0;
/// Long enough for a thing that must not happen to happen.
const QUIET: Duration = Duration::from_millis(400);

/// A router that answers every request with one body, and the first line of
/// each request it got.
struct Router {
    url: String,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Router {
    fn new(status: &'static str, body: &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/quota", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                seen.lock().unwrap().push(lines.next().unwrap().unwrap());
                while lines.next().is_some_and(|line| !line.unwrap().is_empty()) {}
                let length = body.len();
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
                )
                .unwrap();
            }
        });
        Self { url, requests }
    }

    fn count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

fn options(router: &Router, every: Duration) -> Options {
    Options {
        url: router.url.clone(),
        settings: vec!["true".into()],
        pace: Pace {
            every,
            retry: every,
        },
        timeout: Duration::from_secs(5),
        cache: None,
    }
}

const SLOW: Duration = Duration::from_secs(600);
const FAST: Duration = Duration::from_millis(50);

#[test]
fn a_live_tile_is_read_drawn_to_the_pixel_and_reported_ready() {
    let router = Router::new("200 OK", EXAMPLE);
    let mut shell = Compositor::start(options(&router, SLOW));
    assert_eq!(shell.registered(), "denial-quota");
    shell.place("one", "quota.lanes.4x2", (496, 298));
    shell.set_live("one", true);
    let picture = shell.next_picture("one");
    // At the compositor's scale of 2.25.
    assert_eq!(picture.pixels, (1116, 671));
    assert_eq!(picture.logical, (496, 298));
    assert!(picture.acknowledged);
    assert!(picture.coloured > 0);
    shell.wait_until(|shell| shell.status("one") == Some((1, 1)));
    assert_eq!(*router.requests.lock().unwrap(), ["GET /quota HTTP/1.1"]);
}

#[test]
fn a_frozen_provider_neither_asks_nor_draws() {
    let router = Router::new("200 OK", EXAMPLE);
    let mut shell = Compositor::start(options(&router, FAST));
    shell.registered();
    shell.place("one", "quota.lanes.2x2", (237, 298));
    shell.run_for(QUIET);
    assert_eq!((router.count(), shell.pictures("one")), (0, 0));

    shell.set_live("one", true);
    shell.next_picture("one");
    shell.wait_until(|_| router.count() >= 3);

    shell.set_live("one", false);
    // What was under way may still end.
    shell.run_for(QUIET);
    let (asked, drawn) = (router.count(), shell.pictures("one"));
    shell.run_for(QUIET);
    assert_eq!((router.count(), shell.pictures("one")), (asked, drawn));

    // A new size waits until it is seen again.
    shell.configure("one", (496, 298));
    shell.run_for(QUIET);
    assert_eq!(shell.pictures("one"), drawn);
    shell.set_live("one", true);
    assert_eq!(shell.next_picture("one").logical, (496, 298));
}

#[test]
fn an_unreachable_router_is_said_on_the_tile() {
    let router = Router::new("503 Service Unavailable", "");
    let mut shell = Compositor::start(options(&router, SLOW));
    shell.registered();
    shell.place("one", "quota.lanes.2x2", (237, 298));
    shell.set_live("one", true);
    // One line of grey text, where a reading has its marks in colour.
    assert_eq!(shell.next_picture("one").coloured, 0);
}

/// Reads the real router, once: `cargo test -- --ignored`.
#[test]
#[ignore = "needs the tailnet"]
fn the_real_router_is_read() {
    let options = Options {
        settings: vec!["true".into()],
        cache: None,
        ..Options::from_env()
    };
    let mut shell = Compositor::start(options);
    shell.registered();
    shell.place("one", "quota.lanes.4x2", (496, 298));
    shell.set_live("one", true);
    assert!(shell.next_picture("one").coloured > 0);
}

#[test]
fn a_tap_asks_for_a_token_with_the_press_and_a_taken_touch_does_not() {
    let router = Router::new("200 OK", EXAMPLE);
    let mut shell = Compositor::start(options(&router, SLOW));
    shell.registered();
    shell.place("one", "quota.lanes.4x2", (496, 298));
    shell.set_live("one", true);
    shell.next_picture("one");

    shell.touch("one", true);
    shell.run_for(QUIET);
    assert!(shell.tokens().is_empty());

    let serial = shell.touch("one", false);
    shell.wait_until(|shell| !shell.tokens().is_empty());
    assert_eq!(
        shell.tokens(),
        [(serial, "org.denialwm.Settings".to_owned())]
    );
}

#[test]
fn a_removed_tile_and_a_placed_again_one_leave_nothing_behind() {
    let router = Router::new("200 OK", EXAMPLE);
    let mut shell = Compositor::start(options(&router, SLOW));
    shell.registered();
    shell.place("one", "quota.lanes.4x2", (496, 298));
    shell.set_live("one", true);
    shell.next_picture("one");
    // The shell read its layout again: the same place on a new object.
    shell.place("one", "quota.lanes.4x2", (496, 298));
    shell.set_live("one", true);
    shell.next_picture("one");
    shell.wait_until(|shell| shell.widgets_alive() == 1);
    shell.remove("one");
    shell.wait_until(|shell| shell.widgets_alive() == 0);
}

#[test]
fn a_refused_provider_ends_and_a_lost_compositor_is_an_error() {
    let router = Router::new("200 OK", EXAMPLE);
    let mut shell = Compositor::start(options(&router, SLOW));
    shell.registered();
    shell.reject();
    assert_eq!(shell.ended(), Ended::NotWanted);

    let mut shell = Compositor::start(options(&router, SLOW));
    shell.registered();
    shell.disconnect();
    assert_eq!(shell.ended(), Ended::Error);
}
