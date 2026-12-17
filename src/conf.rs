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

/// Build the CLI interface
pub fn command() -> clap::Command {
    use clap::{Args, Subcommand};

    let res = clap::command!()
        .arg(
            clap::Arg::new("config")
                .short('c')
                .long("config")
                .global(true)
                .value_name("TOML")
                .help("Configuration file")
                .value_parser(clap::value_parser!(PathBuf)),
        )
        .arg(
            clap::Arg::new("params")
                .short('p')
                .long("params")
                .global(true)
                .value_name("TOML")
                .help("Encoder parameters")
                .value_parser(clap::value_parser!(PathBuf)),
        );
    #[cfg(feature = "pager")]
    let res = res.arg(
        clap::Arg::new("pager")
            .long("no-pager")
            .global(true)
            .action(clap::ArgAction::SetFalse),
    );
    let res = packet::Packet::augment_args_for_update(res);
    let res = unit::Unit::augment_args_for_update(res);
    let res = job::Control::augment_args_for_update(res);
    commands::Command::augment_subcommands(res)
}

/// Configuration file structure
#[derive(Default, serde::Deserialize)]
pub struct File {
    pub params: Option<riscv_etrace::config::Parameters>,
    pub packet: packet::Packet,
    #[serde(flatten)]
    pub unit: unit::Unit,
}
