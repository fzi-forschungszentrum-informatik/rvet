// Copyright (c) 2026 FZI Forschungszentrum Informatik
// SPDX-License-Identifier: Apache-2.0
//! Configuration types and utilities

pub mod commands;
pub mod packet;

use std::fmt;
use std::path::PathBuf;

use riscv_etrace::config;
use riscv_etrace::packet::unit;

#[derive(clap::Parser)]
#[command(version, about)]
pub struct Cli {
    /// Encoder parameters
    #[arg(short, long, global = true, value_name("TOML"))]
    pub params: Option<PathBuf>,

    /// Encoder unit to assume
    #[arg(long, default_value_t, global = true)]
    pub unit: Unit,

    /// Target to assume for raw binaries
    #[arg(value_enum, short, long, global = true)]
    pub target: Option<Target>,

    /// Default address mode
    #[arg(long, default_value_t, global = true)]
    pub address_mode: AddressMode,

    /// Always display output directly, do not use a pager
    #[cfg(feature = "pager")]
    #[arg(long = "no-pager", action = clap::ArgAction::SetFalse, global = true)]
    pub pager: bool,

    #[command(flatten)]
    pub packet: packet::Packet,

    #[command(subcommand)]
    pub command: commands::Command,
}

/// Encoder unit (type) representation
#[derive(Copy, Clone, Default, Debug)]
pub struct Unit(unit::PlugsEntry<'static>);

impl From<Unit> for unit::Plug {
    fn from(unit: Unit) -> Self {
        unit.0.plug()
    }
}

impl fmt::Display for Unit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.0.name(), f)
    }
}

impl clap::ValueEnum for Unit {
    fn value_variants<'a>() -> &'a [Self] {
        static UNITS: std::sync::OnceLock<Vec<Unit>> = std::sync::OnceLock::new();
        UNITS.get_or_init(|| unit::PLUGS.iter().copied().map(Unit).collect())
    }

    fn to_possible_value(&self) -> Option<clap::builder::PossibleValue> {
        Some(clap::builder::PossibleValue::new(self.0.name()).help(self.0.description()))
    }
}

/// Target specification
#[derive(Copy, Clone, Debug, PartialEq, Eq, clap::ValueEnum)]
#[value(rename_all = "lower")]
pub enum Target {
    Rv32I,
    Rv64I,
}

impl From<Target> for riscv_isa::Target {
    fn from(target: Target) -> Self {
        use riscv_etrace::instruction::decode::MakeDecode;

        match target {
            Target::Rv32I => Self::rv32i_full(),
            Target::Rv64I => Self::rv64i_full(),
        }
    }
}

/// Address mode representation
#[derive(Copy, Clone, Default, Debug)]
pub struct AddressMode(config::AddressMode);

impl From<AddressMode> for config::AddressMode {
    fn from(mode: AddressMode) -> Self {
        mode.0
    }
}

impl fmt::Display for AddressMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl clap::ValueEnum for AddressMode {
    fn value_variants<'a>() -> &'a [Self] {
        &[
            Self(config::AddressMode::Full),
            Self(config::AddressMode::Delta),
        ]
    }

    fn to_possible_value(&self) -> Option<clap::builder::PossibleValue> {
        let desc = match self.0 {
            config::AddressMode::Full => "Full address mode",
            config::AddressMode::Delta => "Delta address mode",
        };
        Some(clap::builder::PossibleValue::new(self.0.to_string()).help(desc))
    }
}
