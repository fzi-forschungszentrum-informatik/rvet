// Copyright (c) 2026 FZI Forschungszentrum Informatik
// SPDX-License-Identifier: Apache-2.0
//! Trace unit specific configuration (excluding params)

use std::fmt;

use clap::ValueEnum;
use riscv_etrace::config;
use riscv_etrace::packet::unit;

use super::util::deser_value_enum;

#[derive(Default, clap::Args, serde::Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Unit {
    /// Encoder unit to assume
    #[arg(long, default_value_t, global = true)]
    #[serde(deserialize_with = "deser_value_enum")]
    pub kind: Kind,

    /// Target to assume for raw binaries
    #[arg(value_enum, short, long, global = true)]
    pub target: Option<Target>,

    /// Default address mode
    #[arg(long, default_value_t, global = true)]
    #[serde(deserialize_with = "deser_value_enum")]
    pub address_mode: AddressMode,
}

/// Encoder unit (type/kind) representation
#[derive(Copy, Clone, Default, Debug)]
pub struct Kind(unit::PlugsEntry<'static>);

impl From<Kind> for unit::Plug {
    fn from(kind: Kind) -> Self {
        kind.0.plug()
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.0.name(), f)
    }
}

impl ValueEnum for Kind {
    fn value_variants<'a>() -> &'a [Self] {
        static UNITS: std::sync::OnceLock<Vec<Kind>> = std::sync::OnceLock::new();
        UNITS.get_or_init(|| unit::PLUGS.iter().copied().map(Kind).collect())
    }

    fn to_possible_value(&self) -> Option<clap::builder::PossibleValue> {
        Some(clap::builder::PossibleValue::new(self.0.name()).help(self.0.description()))
    }
}

/// Target specification
#[derive(Copy, Clone, Debug, PartialEq, Eq, ValueEnum, serde::Deserialize)]
#[value(rename_all = "lower")]
#[serde(rename_all = "lowercase")]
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

impl ValueEnum for AddressMode {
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
