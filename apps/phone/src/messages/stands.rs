//! Whether dmail still has the message that is shown.
//!
//! dmail knows a message by its number, and gives the number of a deleted one
//! to the next. So before anything is done to a message by its number, dmail
//! is asked for the rest: whose conversation, which way, the words, the time.

use std::time::Duration;

use ::phone::dmail::Messages1Proxy;
use futures_lite::FutureExt;

use super::{BLOCKED_PAGE, PAGE};
use crate::conversations::Message;

/// How long dmail may take to say what it has. Its answer comes in a few
/// milliseconds; one that is later than this is not waited for.
pub(super) const PATIENCE: Duration = Duration::from_secs(5);

/// A message as it is shown.
#[derive(Clone, Debug)]
pub(super) struct Shown {
    pub peer: String,
    pub id: u64,
    pub outgoing: bool,
    pub text: String,
    pub time: i64,
    /// As dmail named it; none in the blocked folder.
    pub state: String,
    pub blocked: bool,
}

impl Shown {
    pub(super) fn of(peer: &str, message: &Message) -> Self {
        Self {
            peer: peer.to_owned(),
            id: message.id,
            outgoing: message.outgoing,
            text: message.text.clone(),
            time: message.time,
            state: message.state.clone(),
            blocked: false,
        }
    }
}

/// What dmail has under a message's number now.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Now {
    /// The message, in this state.
    Same(String),
    /// Another message, or none.
    Other,
}

/// Asks dmail what it has under the number of `shown`.
pub(super) async fn stands(dmail: &Messages1Proxy<'_>, shown: &Shown) -> zbus::Result<Now> {
    // dmail lists by second, older than this.
    let before = shown.time + 1;
    let state = if shown.blocked {
        let rows = dmail.list_blocked_messages(before, BLOCKED_PAGE).await?;
        rows.into_iter()
            .find(|row| row.0 == shown.id)
            .filter(|row| (&row.1, &row.2, row.3) == (&shown.peer, &shown.text, shown.time))
            .map(|_| String::new())
    } else {
        let rows = dmail.list_messages(&shown.peer, before, PAGE).await?;
        rows.into_iter()
            .find(|row| row.0 == shown.id)
            .filter(|row| (row.1, &row.2, row.3) == (shown.outgoing, &shown.text, shown.time))
            .map(|row| row.4)
    };
    Ok(state.map_or(Now::Other, Now::Same))
}

/// Deletes `shown`, and nothing else that has its number by now.
pub(super) async fn delete(dmail: &Messages1Proxy<'_>, shown: &Shown) -> zbus::Result<()> {
    match within(PATIENCE, stands(dmail, shown)).await? {
        Now::Same(_) => dmail.delete(shown.id).await,
        Now::Other => Ok(()),
    }
}

/// What `ask` answers, or an error when that takes longer than `patience`.
pub(super) async fn within<T>(
    patience: Duration,
    ask: impl Future<Output = zbus::Result<T>>,
) -> zbus::Result<T> {
    let late = async {
        async_io::Timer::after(patience).await;
        Err(zbus::Error::Failure("no answer in time".into()))
    };
    ask.or(late).await
}
