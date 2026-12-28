// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Additions and withdrawals of rows as signed weights.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::collections::btree_map::Entry;
use alloc::vec::Vec;
use core::fmt;

use entailkit_core::{Digest, bytes_of};
use entailkit_terms::TermId;
use thin_rust_error::{ErrorValue, StructuredError};

use crate::relation::{Key, Relation};

/// How often a batch adds a row, or, below zero, withdraws it.
pub type Weight = i64;

/// Changes to the rows of one relation, each with a signed weight.
///
/// The weights of one row add up, and a row whose weights add up to zero
/// leaves the batch. An addition and a withdrawal of one row therefore
/// cancel before the batch reaches a relation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Batch {
    changes: BTreeMap<Key, (Box<[TermId]>, Weight)>,
}

impl Batch {
    /// A batch that changes nothing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a weight to a row.
    pub fn add(&mut self, key: Key, row: Box<[TermId]>, weight: Weight) {
        match self.changes.entry(key) {
            Entry::Vacant(slot) if weight != 0 => {
                slot.insert((row, weight));
            }
            Entry::Vacant(_) => {}
            Entry::Occupied(mut slot) => {
                let sum = slot.get().1.saturating_add(weight);
                if sum == 0 {
                    slot.remove();
                } else {
                    slot.get_mut().1 = sum;
                }
            }
        }
        // A map keeps its last node when it loses its last entry.
        if self.changes.is_empty() {
            self.changes = BTreeMap::new();
        }
    }

    /// The bytes the batch requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        let arity = self.changes.keys().next().map_or(0, |key| key.len());
        Relation::<Weight>::most(self.len(), arity)
    }

    /// The most bytes that a [`Change`] by this batch requests while it is
    /// found.
    #[must_use]
    pub fn changing(&self) -> u64 {
        let arity = self.changes.keys().next().map_or(0, |key| key.len());
        // Two lists that double hold at most three times their entries, and
        // each at least four.
        let listed = bytes_of::<Key>(self.len().saturating_mul(3).saturating_add(8));
        let keys = bytes_of::<Digest>(arity).saturating_mul(self.len() as u64);
        listed.saturating_add(keys)
    }

    /// The number of rows the batch changes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.changes.len()
    }

    /// Whether the batch changes no row.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }

    /// The changed row under a key, with its weight.
    #[must_use]
    pub fn get(&self, key: &[Digest]) -> Option<(&[TermId], Weight)> {
        let (row, weight) = self.changes.get(key)?;
        Some((row, *weight))
    }

    /// The changed rows in the order of their keys, each with its weight.
    /// No weight is zero.
    pub fn changes(&self) -> impl Iterator<Item = (&[Digest], &[TermId], Weight)> {
        let changes = self.changes.iter();
        changes.map(|(key, (row, weight))| (&**key, &**row, *weight))
    }
}

/// The rows whose support a batch created or ended, each list in the order
/// of the keys.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Change {
    /// The rows the relation did not hold and holds now.
    pub appeared: Vec<Key>,
    /// The rows the relation held and no longer holds.
    pub vanished: Vec<Key>,
}

/// A batch withdraws a row more often than the relation holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Underflow {
    /// The row.
    pub row: Box<[TermId]>,
    /// How often the relation holds the row.
    pub held: u64,
    /// The weight the batch gives the row.
    pub weight: Weight,
}

impl fmt::Display for Underflow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "a batch gives weight {} to a row that is held {} times",
            self.weight, self.held
        )
    }
}

impl core::error::Error for Underflow {}

impl StructuredError for Underflow {
    thin_rust_error::error_visit! {
        @record self { row, held, weight } => "underflow" {
            "row" => List(self.row.iter().map(|term| ErrorValue::Record(term))),
            "held" => Unsigned(u128::from(self.held)),
            "weight" => Signed(i128::from(self.weight)),
        }
    }
}

/// The support of a row that is held some times once a batch gives it a
/// weight.
fn supported(held: u64, row: &[TermId], weight: Weight) -> Result<u64, Underflow> {
    if weight < 0 && weight.unsigned_abs() > held {
        let row = row.into();
        return Err(Underflow { row, held, weight });
    }
    Ok(held.saturating_add_signed(weight))
}

impl Relation<u64> {
    /// The most bytes that the relation requests once a batch is applied.
    #[must_use]
    pub fn moved(&self, batch: &Batch) -> u64 {
        let own = self.rows().next().map(|(key, ..)| key.len());
        let given = batch.changes().next().map(|(key, ..)| key.len());
        let arity = own.or(given).unwrap_or(0);
        Self::most(self.len().saturating_add(batch.len()), arity)
    }

    /// The rows whose support a batch would create or end. The relation
    /// does not change.
    ///
    /// The annotation of a row is its support: how often it is held.
    ///
    /// # Errors
    ///
    /// Returns [`Underflow`] for the first row, in key order, that the
    /// batch withdraws more often than the relation holds it.
    pub fn change(&self, batch: &Batch) -> Result<Change, Underflow> {
        let mut change = Change::default();
        for (key, row, weight) in batch.changes() {
            let held = self.get(key).map_or(0, |(_, support)| *support);
            let support = supported(held, row, weight)?;
            if held == 0 && support > 0 {
                change.appeared.push(key.into());
            } else if held > 0 && support == 0 {
                change.vanished.push(key.into());
            }
        }
        Ok(change)
    }

    /// Moves the support counts of the relation by a batch.
    ///
    /// A row whose support reaches zero leaves the relation, and a row the
    /// relation did not hold enters it with the weight of the batch. Only
    /// the rows that enter request memory. [`Relation::change`] names the
    /// rows that enter and leave, before the batch is applied.
    ///
    /// # Errors
    ///
    /// Returns [`Underflow`] for the first row, in key order, that the
    /// batch withdraws more often than the relation holds it. The relation
    /// is then unchanged.
    pub fn apply(&mut self, batch: &Batch) -> Result<(), Underflow> {
        for (key, row, weight) in batch.changes() {
            let held = self.get(key).map_or(0, |(_, support)| *support);
            supported(held, row, weight)?;
        }
        for (key, row, weight) in batch.changes() {
            if let Some(held) = self.annotation(key) {
                *held = supported(*held, row, weight)?;
                if *held == 0 {
                    self.remove(key);
                }
            } else {
                self.insert(key.into(), row.into(), supported(0, row, weight)?);
            }
        }
        Ok(())
    }
}
