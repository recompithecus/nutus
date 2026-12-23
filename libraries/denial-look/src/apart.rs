//! Work for a thread of its own, awaited: apps wait for their settings on
//! the thread that draws, which must not read files. Not the `blocking`
//! crate, as a dependency would change the lock of every workspace that has
//! denial-look, for work that comes as rarely as a theme is edited.

use std::future::poll_fn;
use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Poll, Waker};

/// Set by the thread as it ends, however it does.
struct Ended(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    ended: bool,
    waiting: Option<Waker>,
}

impl Drop for Ended {
    fn drop(&mut self) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.ended = true;
        if let Some(waker) = state.waiting.take() {
            waker.wake();
        }
    }
}

/// What `work` gives, from a thread of its own; an error when there is no
/// thread to be had or the work panicked.
pub(crate) async fn apart<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> io::Result<T> {
    let state = Arc::new(Mutex::new(State::default()));
    let ended = Ended(state.clone());
    let thread = std::thread::Builder::new()
        .name("denial-look".into())
        .spawn(move || {
            let _ended = ended;
            work()
        })?;
    poll_fn(|cx| {
        let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.ended {
            return Poll::Ready(());
        }
        state.waiting = Some(cx.waker().clone());
        Poll::Pending
    })
    .await;
    thread
        .join()
        .map_err(|_| io::Error::other("the theme's reader panicked"))
}

#[cfg(test)]
mod tests {
    use super::apart;

    #[test]
    fn work_comes_back_from_another_thread_and_a_panic_as_an_error() {
        let here = std::thread::current().id();
        let there = async_io::block_on(apart(|| std::thread::current().id()));
        assert_ne!(there.unwrap(), here);
        assert!(async_io::block_on(apart(|| panic!("on purpose"))).is_err());
    }
}
