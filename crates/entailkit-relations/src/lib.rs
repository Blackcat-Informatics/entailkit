// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Rows of relations: sorted runs of dense ids, the step of a join over a
//! batch of solutions, and signed batches.
//!
//! A [`Run`] holds sorted, distinct rows of dense ids, each with one
//! annotation. [`Tiers`] keeps the runs of one relation by size, and
//! [`merged`] merges runs in one pass. A [`Seek`] finds the rows of a run
//! that begin with a key. The stored form of a run is no part of this
//! interface: a caller reads rows, positions and counts, and an operator
//! states its work in lines of the bytes it reads and writes.
//!
//! [`Solutions::extend`] is the step of a join. It extends every way the
//! earlier literals of a rule body hold by the rows a pattern of [`Slot`]s
//! reads, for all of those ways at once. [`Records`] sorts candidate rows,
//! and [`Sorted::run`] builds the run of the candidates a relation does
//! not hold.
//!
//! A [`Relation`] holds rows of terms under their [`Key`], the digests of
//! their terms, with one annotation each. It reads them in the order of
//! the keys, so the order follows the content of the rows and never the
//! order in which a store received its terms. A [`Batch`] states additions
//! and withdrawals of rows as signed weights that cancel, and
//! [`Relation::apply`] moves the support counts of a relation by a batch
//! and names the rows that appeared and the rows that vanished.
//!
//! The package knows no rule and derives nothing. An operator over runs
//! reserves its work from the [`Account`](entailkit_core::Account) of its
//! caller. A pass spends one step per line of 64 bytes brought in, as
//! counted by [`lines`]. A join also spends one step per entry of the
//! [lists it opens](Solutions::extend) for the pattern, the runs and
//! the result columns. [`Solutions::start`] and the first read of a
//! [`Probe`] spend one per entry of the lists they take. A row that a join
//! finds or tests is one of
//! [`Quantity::Joins`](entailkit_core::Quantity::Joins).
//! The count follows the stored sizes, so it is the same on every target.
//! An operator changes nothing it was given, and it returns the first
//! stop of the account.

#![no_std]

extern crate alloc;

mod batch;
mod column;
mod join;
mod lines;
mod pattern;
mod records;
mod relation;
mod run;
mod tiers;

#[cfg(test)]
mod tests;

pub use batch::{Batch, Change, Underflow, Weight};
pub use join::{Probe, Solutions};
pub use lines::lines;
pub use pattern::Slot;
pub use records::{Records, Sorted};
pub use relation::{Key, Relation, key};
pub use run::{Run, Seek, seeking};
pub use tiers::{Push, Tiers, merged};
