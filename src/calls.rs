use std::{
    collections::HashMap,
    sync::{
        LazyLock, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

use tokio::sync::oneshot;

static NEXT: AtomicU64 = AtomicU64::new(1);
static WAITING: LazyLock<Mutex<HashMap<u64, oneshot::Sender<String>>>> =
    LazyLock::new(Mutex::default);

fn waiting() -> MutexGuard<'static, HashMap<u64, oneshot::Sender<String>>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) struct Call {
    pub(crate) id: u64,
    receiver: oneshot::Receiver<String>,
}

pub(crate) fn begin() -> Call {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let (sender, receiver) = oneshot::channel();
    waiting().insert(id, sender);
    Call { id, receiver }
}

pub(crate) fn reply(id: u64, text: String) {
    let sender = waiting().remove(&id);
    if let Some(sender) = sender {
        let _ = sender.send(text);
    }
}

impl Call {
    pub(crate) async fn replied(mut self) -> Option<String> {
        (&mut self.receiver).await.ok()
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        waiting().remove(&self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run<F: Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(future)
    }

    #[test]
    fn a_call_gets_its_own_reply_once() {
        let first = begin();
        let second = begin();
        reply(second.id, "two".to_owned());
        reply(first.id, "one".to_owned());
        reply(first.id, "again".to_owned());
        assert_eq!(run(first.replied()).as_deref(), Some("one"));
        assert_eq!(run(second.replied()).as_deref(), Some("two"));
    }

    #[test]
    fn a_dropped_call_is_forgotten_and_its_late_reply_ignored() {
        let call = begin();
        let id = call.id;
        drop(call);
        assert!(!waiting().contains_key(&id));
        reply(id, "late".to_owned());
    }
}
