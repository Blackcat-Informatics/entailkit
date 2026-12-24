// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Rows of relations, the step of a join and signed batches.
//!
//! A [`Relation`] holds the rows of one relation with one annotation each.
//! It reads them in the order of their [`Key`], the digests of their terms,
//! so the order follows the content of the rows and never the order in
//! which a store received its terms. [`bind`] is the step of a join: it
//! reads one row through a pattern and extends a binding. A [`Batch`]
//! states additions and withdrawals of rows as signed weights that cancel,
//! and [`Relation::apply`] moves the support counts of a relation by a
//! batch and names the rows that appeared and the rows that vanished.
//!
//! The package knows no rule and derives nothing. It charges no meter: a
//! caller that accounts for its work reserves before each row it reads.

#![no_std]

extern crate alloc;

mod batch;
mod pattern;
mod relation;

#[cfg(test)]
mod tests;

pub use batch::{Batch, Change, Underflow, Weight};
pub use pattern::{Slot, bind};
pub use relation::{Key, Relation, key};
