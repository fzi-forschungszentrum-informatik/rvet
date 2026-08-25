// Copyright (c) 2026 FZI Forschungszentrum Informatik
// SPDX-License-Identifier: Apache-2.0
//! Profile creation and handling utilities

pub mod callgrind;

use std::collections::BTreeMap;
use std::sync::Arc;

use riscv_etrace::tracer::item::{self, Item};
use riscv_etrace::types::Context;

use crate::stack::{self, Frame};

/// Profile
///
/// Profiling data for a single call tree.
#[derive(Clone, Default, Debug)]
pub struct Profile {
    inner: BTreeMap<Arc<Frame>, Metrics>,
}

impl Profile {
    /// Retrieve the profiling data as a mapping of stacks to [`Metrics`]
    pub fn as_map(&self) -> &BTreeMap<Arc<Frame>, Metrics> {
        &self.inner
    }

    /// Retrieve the profiling data as a mut mapping of stacks to [`Metrics`]
    pub fn as_map_mut(&mut self) -> &mut BTreeMap<Arc<Frame>, Metrics> {
        &mut self.inner
    }

    /// Convert into a mapping of stacks to [`Metrics`]
    pub fn into_map(self) -> BTreeMap<Arc<Frame>, Metrics> {
        self.inner
    }
}

impl From<Accumulator> for Profile {
    fn from(acc: Accumulator) -> Self {
        acc.inner
    }
}

/// Metrics for a single stack [`Frame`]
#[derive(Clone, Default, Debug)]
pub struct Metrics {
    map: BTreeMap<u64, Cost>,
}

impl Metrics {
    /// Increase the [`Cost`] associated with a PC by single tick
    pub fn tick(&mut self, pc: u64) {
        self.map.entry(pc).or_default().tick();
    }

    /// Merge these metrics with a different one
    pub fn merge(&mut self, other: &Self) {
        self.merge_iter(other.map.iter().map(|(k, v)| (*k, *v)))
    }

    /// Add costs provided via an [`Iterator`]
    pub fn merge_iter(&mut self, map: impl IntoIterator<Item = (u64, Cost)>) {
        map.into_iter().for_each(|(k, v)| {
            let value = self.as_map_mut().entry(k).or_default();
            *value += v;
        });
    }

    /// Retrieve a mapping from PCs to [`Cost`]s
    pub fn as_map(&self) -> &BTreeMap<u64, Cost> {
        &self.map
    }

    /// Retrieve a mutable mapping from PCs to [`Cost`]s
    pub fn as_map_mut(&mut self) -> &mut BTreeMap<u64, Cost> {
        &mut self.map
    }
}

/// Cost associated with a profiled item (e.g. an instruction)
#[derive(Copy, Clone, Default, Debug)]
pub struct Cost {
    /// Ticks
    ///
    /// Ticks are effectively instruction counts.
    pub ticks: u64,
}

impl Cost {
    /// Increase this cost by a single tick
    pub fn tick(&mut self) {
        self.ticks = self.ticks.saturating_add(1);
    }

    /// Check whether this cost is zero
    pub fn is_zero(&self) -> bool {
        self.ticks == 0
    }
}

impl std::ops::Add for Cost {
    type Output = Cost;

    fn add(self, other: Cost) -> Self::Output {
        let ticks = self.ticks.saturating_add(other.ticks);
        Self { ticks }
    }
}

impl std::ops::AddAssign for Cost {
    fn add_assign(&mut self, other: Cost) {
        self.ticks = self.ticks.saturating_add(other.ticks);
    }
}

impl std::ops::Sub for Cost {
    type Output = Cost;

    fn sub(self, other: Cost) -> Self::Output {
        let ticks = self.ticks.saturating_sub(other.ticks);
        Self { ticks }
    }
}

impl std::ops::SubAssign for Cost {
    fn sub_assign(&mut self, other: Cost) {
        self.ticks = self.ticks.saturating_sub(other.ticks);
    }
}

/// Accumulator for profiling data
///
/// This type holds the state for combining fragments of profiling data.
#[derive(Clone, Debug)]
pub struct Accumulator {
    inner: Profile,
    stack: Arc<Frame>,
}

impl Accumulator {
    /// Create a new accumulator with the given starting point
    pub fn new(inner: Profile, stack: Arc<Frame>) -> Self {
        Self { inner, stack }
    }

    /// Absorb a new `Fragment` into the accumulated profile
    pub fn absorb_fragment(&mut self, fragment: Fragment) -> Result<(), stack::Error> {
        self.absorb(fragment.profile, fragment.end)
    }

    /// Absorb a new fragment into the accumulated profile
    pub fn absorb(&mut self, prof: Profile, end: FragmentEnd) -> Result<(), stack::Error> {
        prof.inner.into_iter().for_each(|(k, v)| {
            self.inner
                .as_map_mut()
                .entry(k.rebase(self.stack.clone()))
                .or_default()
                .merge(&v);
        });

        match end {
            FragmentEnd::Stack(stack) => {
                self.stack = stack.rebase(self.stack.clone());
                Ok(())
            }
            FragmentEnd::StepOut(start) => {
                if let Some(expected) = self.stack.pop()?.return_addr()
                    && expected != start
                {
                    return Err(stack::Error::OriginMismatch {
                        have: start,
                        expected,
                    });
                }
                Ok(())
            }
        }
    }
}

/// Partial profile covering a fragment of a trace
#[derive(Clone, Debug)]
pub struct Fragment {
    /// Execution context of the entire fragment
    pub context: Context,
    /// Partial profile
    pub profile: Profile,
    /// Indicator how the trace fragment ended
    pub end: FragmentEnd,
}

impl Fragment {
    /// Create a new fragment
    pub fn new(context: Context, profile: Profile, end: FragmentEnd) -> Self {
        Self {
            context,
            profile,
            end,
        }
    }
}

/// Specifier of a [`Fragment`]'s end condition
#[derive(Clone, Debug)]
pub enum FragmentEnd {
    /// The execution for this fragment ended on this stack [`Frame`]
    Stack(Arc<Frame>),
    /// The fragment was ended by returning from the supposed base [`Frame`]
    StepOut(u64),
}

impl From<FragmentEnd> for Arc<Frame> {
    fn from(end: FragmentEnd) -> Self {
        match end {
            FragmentEnd::Stack(s) => s,
            FragmentEnd::StepOut(a) => Frame::base(a).into(),
        }
    }
}

/// [`Fragment`] creation utility
///
/// This type serves as a utility for aggregating trace [`Item`]s into partial
/// profiles and creating [`Fragment`]s from them.
#[derive(Clone, Default, Debug)]
pub struct Fragmenter {
    profile: Profile,
    state: stack::State,
    context: Context,
}

impl Fragmenter {
    /// Create a new fragmenter
    pub fn new() -> Self {
        Default::default()
    }

    /// Process a trace [`Item`], potentially yielding a [`Fragment`]
    pub fn process_item(
        &mut self,
        item: &Item<impl riscv_etrace::instruction::info::Info>,
    ) -> Result<Option<Fragment>, stack::Error> {
        match item.kind() {
            item::Kind::Regular(insn) => {
                let pc = item.pc();
                self.state.process_item(pc, insn)?;
                self.profile
                    .as_map_mut()
                    .entry(self.state.stack().clone())
                    .or_default()
                    .tick(pc);
                Ok(None)
            }
            item::Kind::Context(ctx) => {
                let current = self.make_fragment(FragmentEnd::Stack(self.state.stack().clone()));
                self.state = stack::State::new(item.pc());
                self.context = *ctx;
                Ok(Some(current))
            }
            _ => Ok(None),
        }
    }

    /// Create a new [`Fragment`]
    ///
    /// Returns a [`Fragment`] from the currently collected [`Profile`],
    /// resetting the inner [`Profile`] in the process.
    pub fn make_fragment(&mut self, end: FragmentEnd) -> Fragment {
        Fragment::new(self.context, std::mem::take(&mut self.profile), end)
    }
}
