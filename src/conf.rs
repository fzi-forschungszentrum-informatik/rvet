// Copyright (c) 2026 FZI Forschungszentrum Informatik
// SPDX-License-Identifier: Apache-2.0
//! Configuration types and utilities

pub mod commands;
pub mod job;
pub mod packet;
pub mod unit;
pub mod util;

use std::path::PathBuf;

#[derive(clap::Parser)]
#[command(version, about)]
pub struct Cli {
    /// Encoder parameters
    #[arg(short, long, global = true, value_name("TOML"))]
    pub params: Option<PathBuf>,

    /// Always display output directly, do not use a pager
    #[cfg(feature = "pager")]
    #[arg(long = "no-pager", action = clap::ArgAction::SetFalse, global = true)]
    pub pager: bool,

    #[command(flatten)]
    pub packet: packet::Packet,

    #[command(flatten)]
    pub unit: unit::Unit,

    #[command(flatten)]
    pub job_control: job::Control,

    #[command(subcommand)]
    pub command: commands::Command,
}

/// Configuration file structure
#[derive(Default, serde::Deserialize)]
pub struct File {
    pub params: Option<riscv_etrace::config::Parameters>,
    pub packet: packet::Packet,
    #[serde(flatten)]
    pub unit: unit::Unit,
}
