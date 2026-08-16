// Copyright (c) 2026 FZI Forschungszentrum Informatik
// SPDX-License-Identifier: Apache-2.0
//! Reducer utilities

use std::hash::Hash;
use std::io;
use std::sync::{self, Mutex};

/// A sink for data to be reduced by a reducer of some sort
///
/// Encapsulates a reducer of some arbitrary type.
pub struct Sink<R> {
    reducer: R,
    /// Current tokens
    current: std::collections::HashSet<u64>,
}

impl<R> From<R> for Sink<R> {
    fn from(reducer: R) -> Self {
        Self {
            reducer,
            current: Default::default(),
        }
    }
}

/// Utility for feeding data into a [`Sink`] while maintaining ordering
pub struct Feeder<'s, R> {
    sink: &'s Mutex<Sink<R>>,
    queue: &'s sync::Condvar,
    token: u64,
    threshold: Option<u64>,
}

impl<'s, R> Feeder<'s, R> {
    /// Push an item into the underlying [`Sink`]
    ///
    /// Pushes the given item, reducing it by passing it to the reducer's
    /// [`FnMut`] impl.
    pub fn push<T>(&mut self, item: T) -> anyhow::Result<()>
    where
        R: FnMut(T) -> anyhow::Result<()>,
    {
        self.acquire().and_then(|mut s| (s.reducer)(item))
    }

    /// Acquire the [`Sink`]
    ///
    /// Blocks until it is this feader's turn, then returns a guard covering the
    /// [`Sink`].
    fn acquire(&mut self) -> anyhow::Result<sync::MutexGuard<'s, Sink<R>>> {
        let res = self
            .sink
            .lock()
            .map_err(|_| anyhow::Error::msg("Could not acquire lock on sink"))?;
        let Some(thres) = self.threshold.take() else {
            return Ok(res);
        };
        self.queue
            .wait_while(res, |s| !s.current.remove(&thres))
            .map_err(|_| anyhow::Error::msg("Could not acquire lock on sink"))
    }
}

impl<R: io::Write> io::Write for Feeder<'_, R> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.acquire()
            .map_err(io::Error::other)?
            .reducer
            .write(data)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.acquire().map_err(io::Error::other)?.reducer.flush()
    }
}

impl<R> Drop for Feeder<'_, R> {
    fn drop(&mut self) {
        self.acquire()
            .expect("Could not close Feeder")
            .current
            .insert(self.token);
        self.queue.notify_all();
    }
}

/// Builder for [`Feeder`]s
///
/// Allows building [`Feeder`]s for a number of distint streams. Streams in this
/// context are streams of items for which ordering needs to be preserved.
pub struct FeederBuilder<'s, R, S: Hash + Eq> {
    sink: &'s Mutex<Sink<R>>,
    queue: &'s sync::Condvar,
    current: u64,
    last: std::collections::HashMap<S, u64>,
}

impl<'s, R, S: Hash + Eq> FeederBuilder<'s, R, S> {
    /// Create a new builder for [`Feeder`]s feeding into a given [`Sink`]
    pub fn new(sink: &'s Mutex<Sink<R>>, queue: &'s sync::Condvar) -> Self {
        Self {
            sink,
            queue,
            current: 0,
            last: Default::default(),
        }
    }

    /// Build a new feeder for the given stream
    pub fn build(&mut self, stream: S) -> Feeder<'s, R> {
        let token = self.current;
        self.current += 1;
        let threshold = self.last.insert(stream, token);

        Feeder {
            sink: self.sink,
            queue: self.queue,
            token,
            threshold,
        }
    }
}
