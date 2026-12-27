// Copyright (c) 2026 FZI Forschungszentrum Informatik
// SPDX-License-Identifier: Apache-2.0
//! Config utilities

use std::fmt;

use clap::ValueEnum;

/// Deserialize a value of a type that impls [`ValueEnum`]
pub fn deser_value_enum<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: ValueEnum + fmt::Display,
{
    deserializer.deserialize_str(EnumVisitor {
        phantom: Default::default(),
    })
}

struct EnumVisitor<T: ValueEnum + fmt::Display> {
    phantom: std::marker::PhantomData<T>,
}

impl<T: ValueEnum + fmt::Display> serde::de::Visitor<'_> for EnumVisitor<T> {
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut variants = T::value_variants().iter();
        let Some(first) = variants.next() else {
            return Ok(());
        };
        write!(formatter, "{first}")?;
        variants.try_for_each(|v| write!(formatter, ", {v}"))
    }

    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        T::from_str(v, true).map_err(|_| E::invalid_value(serde::de::Unexpected::Str(v), &self))
    }
}
