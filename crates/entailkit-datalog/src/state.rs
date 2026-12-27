// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! What an evaluation has derived so far.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::Digest;
use entailkit_ir::ScopeId;
use entailkit_relations::{Key, Relation, Tiers};
use entailkit_terms::TermId;

use crate::program::Node;

/// The commit of a stratum that its seed makes. The newest run of each
/// relation of the stratum then holds every row of the relation.
pub(crate) const SETTLED: u32 = 1;

/// How a fact is justified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Origin {
    /// An asserted claim of a selected scope states the row.
    Stated,
    /// The head of a rule under a substitution, from earlier facts.
    Rule {
        rule: u32,
        /// The id of the value of each variable.
        substitution: Box<[u32]>,
        premises: Box<[usize]>,
    },
    /// The row was given from outside, as the one of this number among all
    /// that were.
    Given(usize),
}

/// A fact: a row of one relation and how it is justified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) node: usize,
    pub(crate) key: Key,
    pub(crate) origin: Origin,
}

/// The facts a fact was derived from. A stated or given fact rests on none.
pub(crate) fn rests_on(entry: &Entry) -> &[usize] {
    match &entry.origin {
        Origin::Stated | Origin::Given(_) => &[],
        Origin::Rule { premises, .. } => premises,
    }
}

/// The values an evaluation names by id.
///
/// The id of a constant is its place among the constants in the order of
/// their digests, so rows of ids are in the order of the keys of their
/// terms. The ids after the constants name witnesses given from outside, in
/// the order they were issued.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Dictionary {
    /// The constants in the order of their digests.
    pub(crate) constants: Vec<TermId>,
    /// The id of each constant at the index of its term, and `u32::MAX`
    /// at the index of every other term.
    pub(crate) ranks: Vec<u32>,
    /// The identities of the witnesses in the order of their ids.
    pub(crate) witnesses: Vec<Digest>,
}

impl Dictionary {
    /// The id of a constant, or `None` for a term that no rule and no
    /// claim of the question names.
    pub(crate) fn id(&self, term: TermId) -> Option<u32> {
        let place = usize::try_from(term.index()).ok()?;
        let rank = self.ranks.get(place).copied()?;
        (rank != u32::MAX).then_some(rank)
    }

    /// The constant with an id.
    pub(crate) fn constant(&self, id: u32) -> Option<TermId> {
        let place = usize::try_from(id).ok()?;
        self.constants.get(place).copied()
    }

    /// The place among the witnesses of the witness with an id, or `None`
    /// for the id of a constant and one that was not issued.
    pub(crate) fn witness(&self, id: u32) -> Option<u32> {
        let constants = u32::try_from(self.constants.len()).ok()?;
        let place = id.checked_sub(constants)?;
        let issued = usize::try_from(place).ok()? < self.witnesses.len();
        issued.then_some(place)
    }
}

/// The rows of one signed relation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Extent {
    /// Every row that holds so far, as the ids of its constants, with the
    /// number of the fact that justifies it.
    pub(crate) rows: Tiers,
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
/// fills it. Its facts are not readable: a caller keeps it to continue a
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
    /// The constants the rules and the claims of those relations name.
    pub(crate) dictionary: Dictionary,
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
    /// Whether no evaluation has filled the value yet.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// The facts the value holds. A removed fact is not one of them.
    #[must_use]
    pub fn facts(&self) -> u64 {
        let rows = self.extents.iter().map(|extent| extent.rows.rows());
        rows.sum()
    }

    /// Binds a value that holds nothing to the relations of a question and
    /// to the constants they name.
    pub(crate) fn begin(
        &mut self,
        nodes: &[Node],
        selected: &BTreeSet<ScopeId>,
        dictionary: Dictionary,
    ) {
        self.nodes = nodes.into();
        self.extents = vec![Extent::default(); nodes.len()];
        self.selection = selected.iter().copied().collect();
        self.dictionary = dictionary;
    }
}
