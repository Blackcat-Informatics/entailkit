// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! What an evaluation has derived so far.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_evidence::Mismatch;
use entailkit_ir::ScopeId;
use entailkit_relations::{Batch, Change, Key, Relation};
use entailkit_terms::TermId;

use crate::Halt;
use crate::program::Node;

/// The stamp of a fact that a seed put in its relation, and of every fact
/// that a change of the selected scopes left there.
pub(crate) const SETTLED: u32 = 1;

/// How a fact is justified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Origin {
    /// An asserted claim of a selected scope states the row.
    Stated,
    /// The head of a rule under a substitution, from earlier facts.
    Rule {
        rule: u32,
        substitution: Box<[TermId]>,
        premises: Box<[usize]>,
    },
}

/// A fact: a row of one relation and how it is justified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) node: usize,
    pub(crate) key: Key,
    pub(crate) origin: Origin,
}

/// The facts a fact was derived from. A stated fact rests on none.
pub(crate) fn rests_on(entry: &Entry) -> &[usize] {
    match &entry.origin {
        Origin::Stated => &[],
        Origin::Rule { premises, .. } => premises,
    }
}

/// What a relation records about one of its rows: the fact that justifies
/// it and the commit of its stratum that added it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Mark {
    pub(crate) fact: usize,
    pub(crate) stamp: u32,
}

/// The rows of one signed relation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Extent {
    /// Every row that holds so far.
    pub(crate) rows: Relation<Mark>,
    /// The rows that asserted claims of the selected scopes state, each
    /// with the number of those claims.
    pub(crate) base: Relation<u64>,
    /// Whether the stated rows were read.
    pub(crate) seeded: bool,
}

/// The facts derived for one question of one theory.
///
/// A value starts empty and is filled by [`evaluate`](crate::evaluate).
/// It is bound to the question and the theory of the first call that
/// fills it. Its content is not readable: a caller keeps it to continue a
/// stopped evaluation and to maintain a completed one when the selected
/// scopes change. It lives in one process and has no stored form.
///
/// Equality compares the record of an evaluation and not only its facts.
/// Two values are equal when they were filled for the same relations
/// under the same selected scopes and hold the same facts with the same
/// justifications in the same places of that record, at the same point of
/// the rounds. Two values that hold the same facts can differ in the
/// selected scopes, in the derivations they kept, in the order they
/// recorded the facts and in the places that removed facts left empty.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Materialization {
    /// The signed relations the question depends on.
    pub(crate) nodes: Vec<Node>,
    /// The scopes whose asserted claims the stated rows were read from.
    pub(crate) selection: Vec<ScopeId>,
    /// The rows of each relation, in the order of `nodes`.
    pub(crate) extents: Vec<Extent>,
    /// The facts in the order they were recorded. A fact is recorded after
    /// the facts it rests on, and a removed fact leaves its place empty.
    pub(crate) facts: Vec<Option<Entry>>,
    /// The stratum in progress.
    pub(crate) stratum: usize,
    /// The last commit of that stratum, or zero before its seed.
    pub(crate) commit: u32,
}

impl Materialization {
    /// Binds a value that holds nothing to the relations of a question.
    pub(crate) fn begin(&mut self, nodes: &[Node], selected: &BTreeSet<ScopeId>) {
        self.nodes = nodes.into();
        self.extents = vec![Extent::default(); nodes.len()];
        self.selection = selected.iter().copied().collect();
    }

    /// Records a fact unless its relation holds the row.
    pub(crate) fn add(
        &mut self,
        node: usize,
        key: Key,
        row: Box<[TermId]>,
        origin: Origin,
        stamp: u32,
    ) {
        let mark = Mark {
            fact: self.facts.len(),
            stamp,
        };
        let extent = self.extents.get_mut(node);
        if extent.is_some_and(|extent| extent.rows.insert(key.clone(), row, mark)) {
            self.facts.push(Some(Entry { node, key, origin }));
        }
    }

    /// Moves the support of the stated rows of one relation by a batch.
    pub(crate) fn support(&mut self, node: usize, batch: &Batch) -> Result<Change, Halt> {
        let fault = Halt::Failed(Mismatch::Foreign);
        let extent = self.extents.get_mut(node).ok_or(fault)?;
        extent.seeded = true;
        extent.base.apply(batch).map_err(|_underflow| fault)
    }

    /// Makes a stated fact of each listed row that its relation states and
    /// does not hold.
    pub(crate) fn state(&mut self, node: usize, rows: &[Key]) {
        for key in rows {
            let extent = self.extents.get(node);
            let stated = extent.and_then(|extent| extent.base.get(key));
            if let Some((row, _)) = stated {
                let row = row.into();
                self.add(node, key.clone(), row, Origin::Stated, SETTLED);
            }
        }
    }
}
