//! Work that devices take from the front as each becomes free.

use std::collections::VecDeque;
use std::sync::Mutex;

/// Work that devices take from the front as each becomes free.
pub(crate) struct Queue<T>(Mutex<VecDeque<T>>);

impl<T> Queue<T> {
    pub fn new(work: impl IntoIterator<Item = T>) -> Queue<T> {
        Queue(Mutex::new(work.into_iter().collect()))
    }

    pub fn take(&self) -> Option<T> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).pop_front()
    }
}
