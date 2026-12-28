// Copyright (c) 2026 FZI Forschungszentrum Informatik
// SPDX-License-Identifier: Apache-2.0
//! Configuration regarding packets

#[derive(Copy, Clone, Default, clap::Args, serde::Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Packet {
    /// Packet format to assume for the trace
    #[arg(value_enum, short, long, global = true)]
    pub format: Format,

    /// Packet-format specific width for the hart index/src-id field
    #[arg(long, global = true, value_name("NUM"))]
    pub hart_id_width: u8,

    /// Packet-format specific width for the packet's timestamp field
    #[arg(long, global = true, value_name("NUM"))]
    pub ts_width: u8,

    /// Width for the trace type field in SMI packets
    #[arg(long, global = true, value_name("NUM"))]
    pub trace_type_width: u8,
}

impl Packet {
    /// Determine a display width for packet timestamps
    ///
    /// Returns a (rough) estimate of how long a decimal representation of a
    /// packet timestamp can get.
    pub fn ts_display_width(self) -> usize {
        match self.format {
            Format::Encap => usize::from(self.ts_width) * 32 / 10,
            Format::Smi => 5,
        }
    }
}

/// Packet format
#[derive(Copy, Clone, Default, Debug, PartialEq, Eq, clap::ValueEnum, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// RISC-V Encapsulation structures
    #[default]
    Encap,
    /// Siemens Messaging Infrastructure (SMI)
    Smi,
}
