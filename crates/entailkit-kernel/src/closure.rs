// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The check of a closure.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;

use entailkit_core::{Digest, bytes_of, map_bytes};
use entailkit_evidence::{Closure, Meter, Mismatch};
use entailkit_ir::{PreparedTheory, ScopeId, Sign};
use entailkit_terms::{SymbolId, TermId};

use crate::{Reader, Refusal, count, derivation, interpretation};

/// A checked statement that a closure holds exactly the rows of one
/// relation that follow from one theory under the selected scopes.
///
/// Only a successful [`check_closure`](crate::check_closure) or
/// [`check_chase`](crate::check_chase) creates one. The rows of a chase can
/// hold witnesses. A row of constants is then held exactly when it follows,
/// and every row has an image in each model under one map of the witnesses
/// that keeps every constant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closed {
    snapshot: Digest,
    scopes: Box<[ScopeId]>,
    relation: SymbolId,
}

impl Closed {
    /// The statement about a relation of a theory whose check succeeded.
    pub(crate) fn new(
        theory: &PreparedTheory,
        relation: SymbolId,
        premises: &[ScopeId],
        meter: &mut dyn Meter,
    ) -> Result<Self, Refusal> {
        theory.terms().symbol_digest(relation)?;
        let scopes = crate::copied(premises, meter)?;
        Ok(Self {
            snapshot: theory.snapshot(),
            scopes,
            relation,
        })
    }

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

    /// The bytes the statement requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        bytes_of::<ScopeId>(self.scopes.len())
    }

    /// The relation whose support the closure holds.
    #[must_use]
    pub const fn relation(&self) -> SymbolId {
        self.relation
    }
}

/// Checks that the tables satisfy the premises and the rules, that one of
/// them is of the relation, that a step concludes every row, and that no
/// row is listed twice.
pub(crate) fn check(
    reader: &mut Reader<'_>,
    relation: SymbolId,
    closure: &Closure,
) -> Result<(), Refusal> {
    let tables = interpretation::satisfied(reader, &closure.interpretation)?;
    if !tables.contains_key(&(Sign::Positive, relation)) {
        return Err(Mismatch::Uncovered.into());
    }
    let conclusions = derivation::replay(reader, &closure.derivation)?;
    // Each concluded row, with whether a table has listed it.
    let mut grounds: BTreeMap<(Sign, SymbolId, &[TermId]), bool> = BTreeMap::new();
    reader.hold(map_bytes::<((Sign, SymbolId, &[TermId]), bool)>(
        conclusions.len(),
    ))?;
    for held in &conclusions {
        reader
            .meter
            .reserve(1_u64.saturating_add(held.arguments.len() as u64))?;
        grounds.insert((held.sign, held.relation, &held.arguments), false);
    }
    for (position, table) in closure.interpretation.tables.iter().enumerate() {
        for (row, entries) in table.rows.iter().enumerate() {
            reader
                .meter
                .reserve(1_u64.saturating_add(entries.len() as u64))?;
            let listed = grounds.get_mut(&(table.sign, table.relation, &**entries));
            let (table, row) = (count(position), count(row));
            match listed {
                None => return Err(Mismatch::Unfounded { table, row }.into()),
                Some(true) => return Err(Mismatch::Repeated { table, row }.into()),
                Some(listed) => *listed = true,
            }
        }
    }
    Ok(())
}
