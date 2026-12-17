// Copyright (c) 2026 FZI Forschungszentrum Informatik
// SPDX-License-Identifier: Apache-2.0
//! Job dispatch configuration

use std::num::NonZeroUsize;

#[derive(Copy, Clone, Default, clap::Args)]
pub struct Control {
    /// Maximum number of worker threads used for an operation
    #[arg(short, long, global = true, value_name("NUM"))]
    pub jobs: Option<NonZeroUsize>,

    /// Limit the number of tasks enqueued internally
    ///
    /// Setting a limit can reduce memory usage but cause locking for some
    /// traces if the number of trace sources exceeds the number of worker
    /// threads.
    #[arg(long, global = true, value_name("NUM"))]
    pub queue_limit: Option<NonZeroUsize>,
}

impl Control {
    /// Determine the number of workers to use for parallel tasks
    pub fn workers(self) -> NonZeroUsize {
        self.jobs
            .or_else(|| {
                std::thread::available_parallelism()
                    .inspect_err(|e| eprintln!("Could not determine number of workers: {e}"))
                    .ok()
            })
            .unwrap_or_else(|| {
                eprintln!("Falling back to single worker");
                NonZeroUsize::MIN
            })
    }

    pub fn queue<T>(self) -> (crossbeam_channel::Sender<T>, crossbeam_channel::Receiver<T>) {
        if let Some(limit) = self.queue_limit {
            crossbeam_channel::bounded(limit.get())
        } else {
            crossbeam_channel::unbounded()
        }
    }
}
