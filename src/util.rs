// Copyright (c) 2026 FZI Forschungszentrum Informatik
// SPDX-License-Identifier: Apache-2.0
//! General utils

use riscv_etrace::packet::{encap, smi};

/// Packet selector
pub trait Selector<P> {
    /// Check whether the given packet matches this selector
    fn matches(&self, packet: &P) -> bool;
}

impl<T> Selector<encap::Normal<T>> for u64 {
    fn matches(&self, packet: &encap::Normal<T>) -> bool {
        u64::from(packet.src_id()) == *self
    }
}

impl<T> Selector<smi::Packet<T>> for u64 {
    fn matches(&self, packet: &smi::Packet<T>) -> bool {
        packet.hart() == *self
    }
}

impl<T> Selector<encap::Normal<T>> for Vec<u64> {
    fn matches(&self, packet: &encap::Normal<T>) -> bool {
        self.is_empty() || self.contains(&packet.src_id().into())
    }
}

impl<T> Selector<smi::Packet<T>> for Vec<u64> {
    fn matches(&self, packet: &smi::Packet<T>) -> bool {
        self.is_empty() || self.contains(&packet.hart())
    }
}

/// A [`Selector`] accepting all packets
#[derive(Copy, Clone, Default, Debug)]
pub struct All;

impl<P> Selector<P> for All {
    fn matches(&self, _packet: &P) -> bool {
        true
    }
}
