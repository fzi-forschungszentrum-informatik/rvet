// Copyright (c) 2026 FZI Forschungszentrum Informatik
// SPDX-License-Identifier: Apache-2.0
//! Reducer utilities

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
