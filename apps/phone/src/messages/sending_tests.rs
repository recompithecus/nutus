//! Sending again, asked of a dmail made for the test: it keeps messages as the
//! real one does, a new one under the highest number and one.

use std::sync::{Arc, Mutex};

use ::phone::dmail::MessageRow;
use futures_lite::future::{block_on, zip};
use zbus::fdo;

use super::*;

const PEER: &str = "+15550001111";

#[derive(Default)]
struct Store {
    rows: Vec<MessageRow>,
    /// Messages with a picture.
    pictures: Vec<u64>,
    /// What it answers instead, by method.
    broken: Vec<&'static str>,
    /// What it did, in order.
    did: Vec<String>,
    /// How long it takes to list messages.
    slow: Duration,
    /// The conversation these are in, when it is not the one asked about.
    of_another: bool,
    /// Another app deletes the old one just before Send, or a received one
    /// takes its number just after.
    overtaken: Option<&'static str>,
}

struct Dmail(Arc<Mutex<Store>>);

impl Dmail {
    fn ask(&self, method: &str) -> fdo::Result<std::sync::MutexGuard<'_, Store>> {
        let store = self.0.lock().unwrap();
        match store.broken.contains(&method) {
            true => Err(fdo::Error::Failed(format!("{method} is broken"))),
            false => Ok(store),
        }
    }
}

#[zbus::interface(name = "org.dmail.Messages1")]
impl Dmail {
    async fn list_messages(
        &self,
        _peer: String,
        before: i64,
        limit: u32,
    ) -> fdo::Result<Vec<MessageRow>> {
        let slow = self.0.lock().unwrap().slow;
        async_io::Timer::after(slow).await;
        let store = self.ask("ListMessages")?;
        if store.of_another {
            return Ok(Vec::new());
        }
        let mut rows = store.rows.clone();
        rows.retain(|row| before == 0 || row.3 < before);
        rows.sort_by_key(|row| std::cmp::Reverse((row.3, row.0)));
        rows.truncate(limit as usize);
        Ok(rows)
    }

    fn list_parts(&self, id: u64) -> fdo::Result<Vec<(String, String, u64)>> {
        let store = self.ask("ListParts")?;
        let has = store.pictures.contains(&id);
        Ok(has
            .then(|| ("image/jpeg".into(), "p.jpg".into(), 1))
            .into_iter()
            .collect())
    }

    fn send(&self, _peer: String, text: String) -> fdo::Result<u64> {
        let mut store = self.ask("Send")?;
        if store.overtaken.is_some() {
            store.rows.retain(|row| row.0 != 2);
        }
        if store.overtaken == Some("received") {
            let row = (2, false, "call me".into(), 900, "received".into());
            store.rows.push(row);
        }
        let id = store.rows.iter().map(|row| row.0).max().unwrap_or(0) + 1;
        store.did.push(format!("sent {text}"));
        store.rows.push((id, true, text, 900, "sending".into()));
        Ok(id)
    }

    fn send_from(&self, slot: u8, peer: String, text: String) -> fdo::Result<u64> {
        let id = self.send(peer, text)?;
        self.ask("SendFrom")?.did.push(format!("on SIM {slot}"));
        Ok(id)
    }

    fn delete(&self, id: u64) -> fdo::Result<()> {
        let mut store = self.ask("Delete")?;
        let before = store.rows.len();
        store.rows.retain(|row| row.0 != id);
        if store.rows.len() == before {
            return Err(fdo::Error::Failed(format!("no message {id}")));
        }
        store.did.push(format!("deleted {id}"));
        Ok(())
    }
}

fn old(state: &str) -> Shown {
    Shown {
        peer: PEER.into(),
        id: 2,
        outgoing: true,
        text: "on my way".into(),
        time: 100,
        state: state.into(),
        blocked: false,
    }
}

/// A store with one received message, and `old` as it is shown.
fn store(state: &str) -> Store {
    let row = |id, out, text: &str, state: &str| (id, out, text.to_owned(), 100, state.to_owned());
    Store {
        rows: vec![
            row(1, false, "where are you?", "received"),
            row(2, true, "on my way", state),
        ],
        ..Default::default()
    }
}

/// Sends `old` again to a dmail with `store`: what became of it, and the store.
fn go(store: Store, old: &Shown) -> (Went, Store) {
    go_on(None, store, old)
}

/// The same on the SIM in `slot`.
fn go_on(slot: Option<u8>, store: Store, old: &Shown) -> (Went, Store) {
    let store = Arc::new(Mutex::new(store));
    let (here, there) = std::os::unix::net::UnixStream::pair().unwrap();
    let went = block_on(async {
        let guid = zbus::Guid::generate();
        let server = zbus::connection::Builder::async_io_unix_stream(there)
            .server(guid)
            .unwrap()
            .p2p()
            .serve_at("/org/dmail", Dmail(store.clone()))
            .unwrap()
            .build();
        let client = zbus::connection::Builder::async_io_unix_stream(here)
            .p2p()
            .build();
        let (server, client) = zip(server, client).await;
        let (_server, client) = (server.unwrap(), client.unwrap());
        let dmail = Messages1Proxy::builder(&client)
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build()
            .await
            .unwrap();
        again(&dmail, slot, old, Duration::from_millis(300)).await
    });
    let store = std::mem::take(&mut *store.lock().unwrap());
    (went, store)
}

#[test]
fn the_new_one_is_taken_before_the_old_one_goes() {
    let (went, store) = go(store("unsent"), &old("unsent"));
    assert!(matches!(went, Went::New), "{went:?}");
    assert_eq!(store.did, ["sent on my way", "deleted 2"]);
}

/// With two SIMs it goes on the one the composer shows.
#[test]
fn it_goes_again_on_the_chosen_sim() {
    let (went, store) = go_on(Some(2), store("unsent"), &old("unsent"));
    assert!(matches!(went, Went::New), "{went:?}");
    assert_eq!(store.did, ["sent on my way", "on SIM 2", "deleted 2"]);
}

/// Send takes words alone: the picture would be lost with the old message.
#[test]
fn a_picture_never_goes_as_its_words() {
    for state in ["refused", "unsent", "failed"] {
        let mut before = store(state);
        before.pictures.push(2);
        let (_, after) = go(before, &old(state));
        assert_eq!(after.did, [""; 0], "{state}");
        assert_eq!(after.rows.len(), 2, "{state}: it is still there");
    }
}

/// Nor when dmail does not say whether there is one.
#[test]
fn it_stays_when_nobody_knows_of_its_pictures() {
    let mut before = store("refused");
    before.broken.push("ListParts");
    let (_, after) = go(before, &old("refused"));
    assert_eq!(after.did, [""; 0]);
}

#[test]
fn nothing_is_deleted_when_dmail_does_not_take_it() {
    let mut before = store("unsent");
    before.broken.push("Send");
    let (went, after) = go(before, &old("unsent"));
    assert!(!matches!(went, Went::New), "{went:?}");
    assert_eq!(after.did, [""; 0]);
}

/// Whomever takes its unsent text back, and sends it itself a little later.
#[test]
fn one_that_another_app_took_back_does_not_go() {
    let mut before = store("unsent");
    before.rows.remove(1);
    let (_, after) = go(before, &old("unsent"));
    assert_eq!(after.did, [""; 0]);
}

/// The number is a new text's by now, or the text itself is on its way again.
#[test]
fn one_whose_number_says_something_else_does_not_go() {
    for (out, text, time, state) in [
        (true, "on my way", 100, "sending"),
        (true, "on my way", 130, "unsent"),
        (true, "never mind", 100, "unsent"),
        (false, "on my way", 100, "received"),
    ] {
        let mut before = store("unsent");
        before.rows[1] = (2, out, text.into(), time, state.into());
        let (_, after) = go(before, &old("unsent"));
        assert_eq!(after.did, [""; 0], "{out} {text} {time} {state}");
    }
}

/// It went: it must not be offered as a message that did not.
#[test]
fn an_old_one_that_stays_is_not_a_failure_to_send() {
    let mut before = store("unsent");
    before.broken.push("Delete");
    let (went, after) = go(before, &old("unsent"));
    assert_eq!(after.did, ["sent on my way"]);
    assert!(matches!(went, Went::Twofold(_)), "{went:?}");
    let mut asked = Asked::default();
    asked.went(&old("unsent"));
    assert!(!asked.start(&old("unsent")), "it does not go once more");
}

/// dmail can have stored it before the answer was lost, and sends it then.
#[test]
fn no_answer_is_not_a_no() {
    let error = |name: &str| {
        let message = zbus::Message::method_call("/", "Send").unwrap();
        let message = message.build(&()).unwrap();
        let name = zbus::names::OwnedErrorName::try_from(name).unwrap();
        zbus::Error::MethodError(name, None, message)
    };
    for no in ["org.dmail.Error.NotReady", "org.dmail.Error.InvalidArgs"] {
        assert!(kept_nothing(&error(no)), "{no}");
    }
    for unclear in [
        "org.dmail.Error.Failed",
        "org.freedesktop.DBus.Error.NoReply",
    ] {
        assert!(!kept_nothing(&error(unclear)), "{unclear}");
    }
}

/// It says so, and nothing goes later either.
#[test]
fn nothing_goes_when_dmail_does_not_say_in_time_what_it_has() {
    let mut before = store("unsent");
    before.slow = Duration::from_millis(600);
    let (went, after) = go(before, &old("unsent"));
    assert!(matches!(went, Went::Unasked(_)), "{went:?}");
    assert_eq!((after.did.len(), after.rows.len()), (0, 2));
    let mut before = store("unsent");
    before.broken.push("ListMessages");
    let (went, after) = go(before, &old("unsent"));
    assert!(matches!(went, Went::Unasked(_)), "{went:?}");
    assert_eq!((after.did.len(), after.rows.len()), (0, 2));
}

/// The same words at the same second under the same number, to somebody else.
#[test]
fn one_of_another_conversation_does_not_go() {
    let mut before = store("unsent");
    before.of_another = true;
    let (went, after) = go(before, &old("unsent"));
    assert!(matches!(went, Went::Gone), "{went:?}");
    assert_eq!(after.did, [""; 0]);
}

/// The old one's number is the new one's, or a received one's, by the time the
/// old one is to be deleted: that one stays.
#[test]
fn only_the_old_one_is_deleted() {
    for overtaken in ["sent", "received"] {
        let mut before = store("unsent");
        before.overtaken = Some(overtaken);
        let (went, after) = go(before, &old("unsent"));
        assert!(matches!(went, Went::New), "{went:?}");
        assert_eq!(after.did, ["sent on my way"], "{overtaken}");
        assert!(after.rows.iter().any(|row| row.0 == 2), "{overtaken}");
    }
}

#[test]
fn a_message_goes_once_until_dmail_answers() {
    let mut asked = Asked::default();
    assert!(asked.start(&old("unsent")));
    assert!(!asked.start(&old("unsent")), "a second tap");
    let other = Shown {
        id: 3,
        ..old("unsent")
    };
    assert!(asked.start(&other), "another message");
    asked.end(&old("unsent"));
    assert!(
        asked.start(&old("unsent")),
        "dmail answered: it can go again"
    );
}
