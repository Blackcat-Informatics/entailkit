// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The work of an attempt and the reasons it stops.

use core::fmt;

use entailkit_core::Bound;
use thin_rust_error::StructuredError;

/// The work an attempt consumed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Work {
    /// The steps taken. A step is one term node, one row or one list entry
    /// read or built, or one line of 64 bytes of stored rows read or
    /// written.
    pub steps: u64,
}

/// Why an operation stopped before it finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// A reservation would pass the step ceiling. The bound names the
    /// ceiling and the total the reservation asked for.
    BudgetExhausted(Bound),
    /// The host cancelled the attempt.
    Cancelled,
}

impl fmt::Display for Stop {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BudgetExhausted(bound) => write!(formatter, "budget exhausted ({bound})"),
            Self::Cancelled => formatter.write_str("cancelled"),
        }
    }
}

impl core::error::Error for Stop {}

impl StructuredError for Stop {
    thin_rust_error::error_visit! {
        BudgetExhausted(bound) => "stop-budget-exhausted" { "bound" => Record(bound) },
        Cancelled => "stop-cancelled" {},
    }
}

/// The account an operation charges its work to.
pub trait Meter {
    /// Reserves steps before they are taken.
    ///
    /// # Errors
    ///
    /// Returns the [`Stop`] that ends the operation. A refused reservation
    /// consumes nothing.
    fn reserve(&mut self, steps: u64) -> Result<(), Stop>;
}
