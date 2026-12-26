// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The check of a closure.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;

use entailkit_core::Digest;
use entailkit_evidence::{Closure, Mismatch};
use entailkit_ir::{ScopeId, Sign};
use entailkit_terms::{SymbolId, TermId};

use crate::{Reader, Refusal, count, derivation, interpretation};

/// A checked statement that a closure holds exactly the rows of one
/// relation that follow from one theory under the selected scopes.
///
/// Only a successful [`check_closure`](crate::check_closure) creates one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closed {
    snapshot: Digest,
    scopes: Box<[ScopeId]>,
    relation: SymbolId,
}

impl Closed {
    /// The snapshot identity of the theory.
    #[must_use]
    pub const fn snapshot(&self) -> Digest {
        self.snapshot
    }

    /// The scopes whose asserted claims were premises.
    #[must_use]
    pub fn scopes(&self) -> &[ScopeId] {
        &self.scopes
    }

    /// The relation whose support the closure holds.
    #[must_use]
    pub const fn relation(&self) -> SymbolId {
        self.relation
    }
}

/// Checks that the tables satisfy the premises and the rules, that one of
/// them is of the relation, and that a step concludes every row.
pub(crate) fn check(
    reader: &mut Reader<'_>,
    relation: SymbolId,
    premises: &[ScopeId],
    closure: &Closure,
) -> Result<Closed, Refusal> {
    let tables = interpretation::satisfied(reader, &closure.interpretation)?;
    if !tables.contains_key(&(Sign::Positive, relation)) {
        return Err(Mismatch::Uncovered.into());
    }
    let conclusions = derivation::replay(reader, &closure.derivation)?;
    let mut grounds: BTreeSet<(Sign, SymbolId, &[TermId])> = BTreeSet::new();
    for held in &conclusions {
        reader
            .meter
            .reserve(1_u64.saturating_add(held.arguments.len() as u64))?;
        grounds.insert((held.sign, held.relation, &held.arguments));
    }
    for (position, table) in closure.interpretation.tables.iter().enumerate() {
        for (row, entries) in table.rows.iter().enumerate() {
            reader
                .meter
                .reserve(1_u64.saturating_add(entries.len() as u64))?;
            if !grounds.contains(&(table.sign, table.relation, &**entries)) {
                let (table, row) = (count(position), count(row));
                return Err(Mismatch::Unfounded { table, row }.into());
            }
        }
    }
    Ok(Closed {
        snapshot: closure.snapshot,
        scopes: premises.into(),
        relation,
    })
}
