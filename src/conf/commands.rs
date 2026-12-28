// Copyright (c) 2026 FZI Forschungszentrum Informatik
// SPDX-License-Identifier: Apache-2.0
//! Command specification and types

use std::path::PathBuf;

use anyhow::Context;
use clap::builder::TypedValueParser;
use riscv_etrace::packet::{encap, smi};

use crate::binary;
use crate::csv;
use crate::util::Selector;

#[derive(clap::Subcommand)]
pub enum Command {
    /// Dump the payloads emitted by a single source
    Payloads {
        #[command(flatten)]
        filter: CommonSelector,

        /// Process packets originating from this source
        #[arg(long, default_value_t, value_name("ID"))]
        src_id: u64,

        /// Show timestamps from packet headers
        #[arg(long, action = clap::ArgAction::SetTrue)]
        show_pkt_time: bool,

        /// Trace file
        trace: PathBuf,
    },
    /// Trace a single source
    Trace {
        #[command(flatten)]
        filter: CommonSelector,

        /// Process packets originating from this source
        #[arg(long, default_value_t, value_name("ID"))]
        src_id: u64,

        /// Show playloads in between trace output
        #[arg(long, action = clap::ArgAction::SetTrue)]
        show_payloads: bool,

        /// Show timestamps from synchonization payloads
        #[arg(long, action = clap::ArgAction::SetTrue)]
        show_sync_time: bool,

        /// Show timestamps from packet headers
        #[arg(long, action = clap::ArgAction::SetTrue)]
        show_pkt_time: bool,

        /// Trace file
        trace: PathBuf,

        /// Program binaries to trace
        #[command(flatten)]
        program: binary::Args,
    },
    /// Transform a trace from the E-Trace format into a CSV
    Csv {
        #[command(flatten)]
        filter: CommonSelector,

        /// Restrict processing to payloads from these sources
        #[arg(long, value_name("ID"))]
        src_id: Vec<u64>,

        /// Trace file
        trace: PathBuf,

        /// Program binaries to trace
        #[command(flatten)]
        program: binary::Args,

        /// Path of output file
        #[arg(long, value_name("PATH"), value_parser = Output::value_parser())]
        csv: Option<Output>,

        /// CSV fields
        #[arg(long, value_name("FIELD"))]
        fields: Vec<csv::Field>,
    },
    /// Create a profile based on the trace
    Prof {
        #[command(flatten)]
        filter: CommonSelector,

        /// Restrict processing to payloads from these sources
        #[arg(long, value_name("ID"))]
        src_id: Vec<u64>,

        /// Trace file
        trace: PathBuf,

        /// Program binaries to trace
        #[command(flatten)]
        program: binary::Args,

        /// Path of output file
        #[arg(long, value_name("PATH"), value_parser = Output::value_parser())]
        profile: Option<Output>,
    },
    /// List number of packets for different sources, destinations and types
    Stat {
        /// Trace file
        trace: PathBuf,
    },
    /// Show copyright and attribution
    About,
}

impl Command {
    #[allow(unused)]
    /// Determine whether this comamnd wants a pager
    pub fn wants_pager(&self) -> bool {
        matches!(
            self,
            Self::Payloads { .. } | Self::Trace { .. } | Self::Csv { csv: Some(_), .. }
        )
    }
}

/// Packet [`Selector`] based on common items
#[derive(Copy, Clone, Debug, clap::Args)]
pub struct CommonSelector {
    /// Retrieve the flow indicator this selector selects
    #[arg(long, default_value_t, hide_default_value(true), value_name("NUM"))]
    flow: u8,
}

impl CommonSelector {
    /// Retrieve the sources this selector selects
    pub fn flow(&self) -> u8 {
        self.flow
    }
}

impl<T> Selector<encap::Normal<T>> for CommonSelector {
    fn matches(&self, packet: &encap::Normal<T>) -> bool {
        packet.flow() == self.flow()
    }
}

impl<T> Selector<smi::Packet<T>> for CommonSelector {
    fn matches(&self, packet: &smi::Packet<T>) -> bool {
        packet.trace_type().is_some()
    }
}

/// File to write output to
#[derive(Clone, Debug)]
pub struct Output(PathBuf);

impl Output {
    /// Open this file
    pub fn open(self) -> anyhow::Result<std::fs::File> {
        std::fs::File::create(&self.0)
            .with_context(|| format!("Could not open file '{}' for writing", self.0.display()))
    }

    /// Create a [`TypedValueParser`] for this type
    pub fn value_parser() -> impl TypedValueParser<Value = Self> {
        clap::builder::PathBufValueParser::new().map(Output)
    }
}

impl From<PathBuf> for Output {
    fn from(path: PathBuf) -> Self {
        Self(path)
    }
}
