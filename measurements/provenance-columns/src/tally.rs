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
    /// The further steps of columns that lie beside the rows and not in
    /// their annotations.
    pub(crate) beside: u64,
}

impl Tally {
    /// The steps with the columns in the annotations of the rows.
    pub(crate) const fn steps(self) -> u64 {
        self.search + self.logging
    }
}

/// A spend that adds to one count and refuses a count beyond 64 bits.
pub(crate) fn count(total: &mut u64) -> impl FnMut(u64) -> Spent<()> {
    move |steps| {
        let sum = total.checked_add(steps);
        *total = sum.ok_or("a count beyond 64 bits")?;
        Ok(())
    }
}

/// A 64-bit position as an index of a list in memory.
pub(crate) fn index(position: u64) -> usize {
    usize::try_from(position).unwrap_or(usize::MAX)
}

/// A number as the 32 bits a record or a step holds.
pub(crate) fn narrow(number: impl TryInto<u32>) -> Spent<u32> {
    let narrow = number.try_into();
    narrow.map_err(|_wide| "a number of 32 bits or more".to_string())
}
