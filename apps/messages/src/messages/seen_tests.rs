//! When a text is marked read, against a stand-in dmail on a private line.

use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_lite::future;
use gpui::{Entity, Task, TestAppContext, TestBackgroundExecutorExt, VisualTestContext};

use super::seen::Seen;
use super::{Event, Link, Messages, Messages1Proxy};

const PEER: &str = "+15550100";

/// One conversation, and how often it was marked read.
#[derive(Default)]
struct Store {
    messages: u64,
    unread: u32,
    marked: u32,
}

struct Dmail(Arc<Mutex<Store>>);

type Conversations = Vec<(String, String, i64, bool, u32)>;

#[zbus::interface(name = "org.dmail.Messages1")]
impl Dmail {
    fn list_conversations(&self) -> Conversations {
        let store = self.0.lock().unwrap();
        vec![(
            PEER.into(),
            "Hello".into(),
            store.messages as i64,
            false,
            store.unread,
        )]
    }

    fn list_archived_conversations(&self) -> Conversations {
        Vec::new()
    }

    fn list_messages(
        &self,
        _peer: &str,
        _before: i64,
        _limit: u32,
    ) -> Vec<(u64, bool, String, i64, String)> {
        let newest = self.0.lock().unwrap().messages;
        (1..=newest)
            .rev()
            .map(|id| (id, false, "Hello".into(), id as i64, "received".into()))
            .collect()
    }

    fn list_conversation_parts(&self, _peer: &str) -> Vec<(u64, u32, String, String, u64)> {
        Vec::new()
    }

    fn mark_read(&self, _peer: &str) {
        let mut store = self.0.lock().unwrap();
        store.unread = 0;
        store.marked += 1;
    }
}

struct Phone {
    view: Entity<Messages>,
    cx: VisualTestContext,
    store: Arc<Mutex<Store>>,
    _dmail: zbus::Connection,
}

impl Phone {
    /// Messages in front, open on the conversation with `PEER`.
    fn new(cx: &mut TestAppContext) -> Self {
        // The line to dmail is real, so the test waits for it.
        cx.executor().allow_parking();
        let store = Arc::new(Mutex::new(Store::default()));
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (dmail, line) = future::block_on(future::try_zip(
            zbus::connection::Builder::async_io_unix_stream(theirs)
                .server(zbus::Guid::generate())
                .unwrap()
                .p2p()
                .serve_at("/org/dmail", Dmail(store.clone()))
                .unwrap()
                .build(),
            zbus::connection::Builder::async_io_unix_stream(ours).p2p().build(),
        ))
        .unwrap();
        let proxy = future::block_on(Messages1Proxy::new(&line)).unwrap();
        let (view, mut cx) =
            cx.add_window_view(|window, cx| Messages::new(Some(PEER.into()), window, cx));
        view.update(&mut cx, |view, _| {
            view._follow = Task::ready(());
            view.link = Link::Ready(proxy);
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        let phone = Self {
            view,
            cx,
            store,
            _dmail: dmail,
        };
        assert!(
            phone.view.read_with(&phone.cx, |view, _| view.seen.now()),
            "a window in front is seen"
        );
        phone
    }

    /// Runs until `done`; false when it does not come.
    fn until(&mut self, done: impl Fn(&mut Self) -> bool) -> bool {
        for _ in 0..300 {
            self.cx.run_until_parked();
            if done(self) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }

    /// A text comes, and Messages has it.
    fn text_comes(&mut self) {
        let newest = {
            let mut store = self.store.lock().unwrap();
            store.messages += 1;
            store.unread += 1;
            store.messages
        };
        self.view.update(&mut self.cx, |view, cx| {
            view.take(Event::Received(PEER.into()), cx)
        });
        assert!(
            self.until(|phone| phone.shown().0 == newest),
            "the text shows in the conversation"
        );
    }

    /// The newest message the open conversation has, and its unread count.
    fn shown(&mut self) -> (u64, u32) {
        self.view.read_with(&self.cx, |view, _| {
            let index = view.open_thread().unwrap();
            let conversation = &view.conversations[index];
            let newest = conversation.messages.iter().map(|m| m.id).max();
            (newest.unwrap_or(0), conversation.unread)
        })
    }

    fn assert_unread(&mut self) {
        // Time for a wrong MarkRead to get there.
        assert!(!self.until(|phone| phone.store.lock().unwrap().marked > 0));
        assert_eq!(self.store.lock().unwrap().unread, 1, "unread in dmail");
        assert_eq!(self.shown().1, 1, "unread in Messages");
    }

    fn assert_read(&mut self) {
        assert!(
            self.until(|phone| phone.store.lock().unwrap().marked > 0),
            "marked read in dmail"
        );
        assert_eq!(self.store.lock().unwrap().unread, 0);
        assert!(self.until(|phone| phone.shown().1 == 0));
    }

    fn look_at(&mut self, seen: Seen) {
        self.view
            .update(&mut self.cx, |view, cx| view.look_at(seen, cx));
    }
}

#[gpui::test]
fn a_text_in_front_of_the_user_is_read(cx: &mut TestAppContext) {
    let mut phone = Phone::new(cx);
    phone.text_comes();
    phone.assert_read();
}

#[gpui::test]
fn a_text_with_the_window_in_the_background_waits(cx: &mut TestAppContext) {
    let mut phone = Phone::new(cx);
    phone.cx.deactivate_window();
    phone.text_comes();
    phone.assert_unread();

    phone.cx.update(|window, _| window.activate_window());
    phone.assert_read();
}

/// Denial suspends every window behind the lock screen. GPUI's test window
/// cannot be suspended, so the test says so itself.
#[gpui::test]
fn a_text_behind_the_lock_waits(cx: &mut TestAppContext) {
    let mut phone = Phone::new(cx);
    phone.look_at(Seen {
        active: true,
        visible: false,
    });
    phone.text_comes();
    phone.assert_unread();

    // Unlocked, but another window is in front.
    phone.look_at(Seen {
        active: false,
        visible: true,
    });
    phone.assert_unread();

    phone.look_at(Seen {
        active: true,
        visible: true,
    });
    phone.assert_read();
}

/// dmail came back, or the lists were read again for another reason.
#[gpui::test]
fn reading_the_lists_again_unseen_reads_nothing(cx: &mut TestAppContext) {
    let mut phone = Phone::new(cx);
    phone.cx.deactivate_window();
    phone.text_comes();
    phone.view.update(&mut phone.cx, |view, cx| {
        view.refresh_lists(cx);
        view.sync_thread(PEER, None, cx);
    });
    phone.assert_unread();
}
