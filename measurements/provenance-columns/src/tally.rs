// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The counts of a phase, and the errors that end the measurement.

use std::any::type_name;
use std::fmt::Debug;

/// A result whose error ends the measurement.
pub(crate) type Spent<T> = Result<T, String>;

/// An unexpected failure as text, with the type that reports it.
pub(crate) fn text<E: Debug>(error: E) -> String {
    let source = type_name::<E>();
    format!("{source}: {error:?}")
}

/// The steps of one phase.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Tally {
    pub(crate) search: u64,
    /// The steps that exist only to keep or build provenance.
    pub(crate) logging: u64,
}

impl Tally {
    pub(crate) const fn steps(self) -> u64 {
        self.search + self.logging
    }
}

/// A spend that adds to one count and refuses nothing.
pub(crate) fn count(total: &mut u64) -> impl FnMut(u64) -> Spent<()> {
    move |steps| {
        *total += steps;
        Ok(())
    }
}

/// A 64-bit position as an index of a list in memory.
pub(crate) fn index(position: u64) -> usize {
    usize::try_from(position).unwrap_or(usize::MAX)
}
