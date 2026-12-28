// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The rows of one relation in the order of their content.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::collections::btree_map::Entry;

use entailkit_core::{Digest, bytes_of, listed, map_bytes};
use entailkit_terms::{TermError, TermId, TermStore};

/// The digests of the terms of a row.
///
/// Two rows have one key exactly when their terms have the same content.
/// Keys order rows by content, so the order does not depend on the order
/// in which a store received its terms.
pub type Key = Box<[Digest]>;

/// The key of a row of closed terms.
///
/// # Errors
///
/// Returns the [`TermError`] of the first term that has a free variable or
/// that another store issued.
pub fn key(terms: &TermStore, row: &[TermId]) -> Result<Key, TermError> {
    listed(row.iter().map(|&term| terms.digest(term))).map(Into::into)
}

/// The rows of one relation, each with one annotation.
///
/// A relation holds a row once. The terms of its rows are handles of one
/// store, and a caller keeps the rows of one relation to one arity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relation<A> {
    rows: BTreeMap<Key, (Box<[TermId]>, A)>,
}

impl<A> Default for Relation<A> {
    fn default() -> Self {
        Self {
            rows: BTreeMap::new(),
        }
    }
}

impl<A> Relation<A> {
    /// A relation with no row.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The number of rows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether the relation has no row.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The bytes the relation requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        let arity = self.rows.keys().next().map_or(0, |key| key.len());
        Self::most(self.len(), arity)
    }

    /// The most bytes that a relation of some rows of one arity requests.
    #[must_use]
    pub const fn most(rows: usize, arity: usize) -> u64 {
        let nodes = map_bytes::<(Key, (Box<[TermId]>, A))>(rows);
        let row = bytes_of::<(Digest, TermId)>(arity);
        nodes.saturating_add(row.saturating_mul(rows as u64))
    }

    /// The row under a key, with its annotation.
    #[must_use]
    pub fn get(&self, key: &[Digest]) -> Option<(&[TermId], &A)> {
        let (row, annotation) = self.rows.get(key)?;
        Some((row, annotation))
    }

    /// Adds a row unless the relation holds one under the key. Returns
    /// whether the row was added. A row that is not added leaves the
    /// relation and its annotation as they were.
    pub fn insert(&mut self, key: Key, row: Box<[TermId]>, annotation: A) -> bool {
        match self.rows.entry(key) {
            Entry::Vacant(slot) => {
                slot.insert((row, annotation));
                true
            }
            Entry::Occupied(_) => false,
        }
    }

    /// The annotation of the row under a key.
    pub(crate) fn annotation(&mut self, key: &[Digest]) -> Option<&mut A> {
        let (_, annotation) = self.rows.get_mut(key)?;
        Some(annotation)
    }

    /// Removes the row under a key and returns it with its annotation. A
    /// relation that loses its last row requests no memory.
    pub fn remove(&mut self, key: &[Digest]) -> Option<(Box<[TermId]>, A)> {
        let removed = self.rows.remove(key);
        // A map keeps its last node when it loses its last entry.
        if self.rows.is_empty() {
            self.rows = BTreeMap::new();
        }
        removed
    }

    /// The rows in the order of their keys, each with its annotation.
    pub fn rows(&self) -> impl Iterator<Item = (&[Digest], &[TermId], &A)> {
        let rows = self.rows.iter();
        rows.map(|(key, (row, annotation))| (&**key, &**row, annotation))
    }
}
