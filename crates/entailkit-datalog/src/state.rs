// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! What an evaluation has derived so far.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::{Account, Digest, Quantity, bytes_of};
use entailkit_ir::{ScopeId, Sign};
use entailkit_relations::{Key, Relation, Tiers};
use entailkit_terms::{SymbolId, TermId};

use crate::program::Node;

/// The commit of a stratum that its seed makes. The newest run of each
/// relation of the stratum then holds every row of the relation.
pub(crate) const SETTLED: u32 = 1;

/// How a fact is justified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// An asserted claim of a selected scope states the row.
    Stated,
    /// The head of a rule under a substitution, from earlier facts.
    Rule {
        /// The position of the rule in the prepared theory.
        rule: u32,
        /// The id of the value of each variable.
        substitution: Box<[u32]>,
        /// The number of each earlier fact in body order.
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

impl Entry {
    /// The bytes the fact boxes.
    pub(crate) fn boxed(&self) -> u64 {
        let key = bytes_of::<Digest>(self.key.len());
        key.saturating_add(self.origin.boxed())
    }
}

impl Origin {
    /// The bytes a justification boxes.
    pub(crate) fn boxed(&self) -> u64 {
        match self {
            Self::Stated | Self::Given(_) => 0,
            Self::Rule {
                substitution,
                premises,
                ..
            } => bytes_of::<u32>(substitution.len()) + bytes_of::<usize>(premises.len()),
        }
    }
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
    /// The triple terms among those values, in the order of their ids: the id
    /// of each with those of its subject, its predicate and its object. No
    /// two have the same parts, and no constant names one. Their identities
    /// are in the list of the witnesses.
    #[cfg(feature = "construction-exercise")]
    pub(crate) quoted: Vec<(u32, [u32; 3])>,
}

impl Dictionary {
    /// The bytes the dictionary requests besides itself.
    pub(crate) fn memory(&self) -> u64 {
        let constants = bytes_of::<TermId>(self.constants.capacity());
        let ranks = bytes_of::<u32>(self.ranks.capacity());
        #[cfg(feature = "construction-exercise")]
        let ranks = ranks + bytes_of::<(u32, [u32; 3])>(self.quoted.capacity());
        constants + ranks + bytes_of::<Digest>(self.witnesses.capacity())
    }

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
        // The triple terms issued before the witness are none.
        #[cfg(feature = "construction-exercise")]
        let place = place.checked_sub(u32::try_from(self.place(id).err()?).ok()?)?;
        issued.then_some(place)
    }

    /// The place among the triple terms of the one with an id, or `None`
    /// for the id of any other value.
    #[cfg(feature = "construction-exercise")]
    pub(crate) fn built(&self, id: u32) -> Option<u32> {
        u32::try_from(self.place(id).ok()?).ok()
    }

    /// The place of an id among the triple terms, or the number of those
    /// issued before it.
    #[cfg(feature = "construction-exercise")]
    fn place(&self, id: u32) -> Result<usize, usize> {
        self.quoted.binary_search_by_key(&id, |&(id, _)| id)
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

/// A row and the support recorded when it entered the evaluation.
///
/// Arguments are the digests of constants or the identities of witnesses.
/// Its number is the index that later premises use.
#[derive(Debug, Clone, Copy)]
pub struct Fact<'a> {
    /// The position in the record.
    pub number: usize,
    /// Whether the row asserts or opposes the atom.
    pub sign: Sign,
    /// The relation of the prepared theory.
    pub relation: SymbolId,
    /// One content identity per argument.
    pub arguments: &'a [Digest],
    /// How the row follows.
    pub origin: &'a Origin,
}

/// The recorded facts and their dictionary. A record borrows its state,
/// has no completeness claim and carries no judgment of a checker.
#[derive(Debug, Clone, Copy, Default)]
pub struct FactRecord<'a> {
    /// The scopes whose asserted claims can support stated rows.
    pub scopes: &'a [ScopeId],
    /// The constants, numbered from zero in the substitutions.
    pub constants: &'a [TermId],
    /// The identities of the witnesses. Their numbers follow the constants.
    pub witnesses: &'a [Digest],
    /// The triple terms that rules built, whose identities are among those of
    /// the witnesses, by their numbers and those of their subject, predicate
    /// and object.
    #[cfg(feature = "construction-exercise")]
    pub quoted: &'a [(u32, [u32; 3])],
    nodes: &'a [Node],
    entries: &'a [Option<Entry>],
}

impl<'a> FactRecord<'a> {
    /// The number of positions, including holes left by withdrawals.
    #[must_use]
    pub const fn positions(&self) -> usize {
        self.entries.len()
    }

    /// A fact by its number. A withdrawn or unknown fact has no row.
    #[must_use]
    pub fn get(&self, number: usize) -> Option<Fact<'a>> {
        let entry = self.entries.get(number)?.as_ref()?;
        let &(sign, relation) = self.nodes.get(entry.node)?;
        Some(Fact {
            number,
            sign,
            relation,
            arguments: &entry.key,
            origin: &entry.origin,
        })
    }

    /// The facts still supported, each after every fact it rests on.
    pub fn rows(self) -> impl Iterator<Item = Fact<'a>> {
        (0..self.positions()).filter_map(move |number| self.get(number))
    }
}

/// The facts derived for one question of one theory.
///
/// A value starts empty and is filled by [`evaluate`](crate::evaluate).
/// It is bound to the question and the theory of the first call that
/// fills it. A caller can inspect its [`Materialization::record_of_facts`], continue
/// a stopped evaluation or maintain a completed one when the selected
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
    /// The bytes those facts box.
    pub(crate) boxed: u64,
    /// The stratum in progress.
    pub(crate) stratum: usize,
    /// The last commit of that stratum, or zero before its seed.
    pub(crate) commit: u32,
}

impl Materialization {
    /// Borrows the rows and supports of the last whole step. During a
    /// change of scopes these are of the selection named in the record.
    #[must_use]
    pub fn record_of_facts(&self) -> FactRecord<'_> {
        FactRecord {
            scopes: &self.selection,
            constants: &self.dictionary.constants,
            witnesses: &self.dictionary.witnesses,
            #[cfg(feature = "construction-exercise")]
            quoted: &self.dictionary.quoted,
            nodes: &self.nodes,
            entries: &self.facts,
        }
    }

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

    /// The bytes the value requests besides itself. An evaluation holds this
    /// memory for as long as it holds the value.
    ///
    /// The value keeps its totals as it changes. This reads the lists of its
    /// relations and of their runs, and no fact and no row.
    #[must_use]
    pub fn memory(&self) -> u64 {
        let listed = bytes_of::<Node>(self.nodes.capacity())
            + bytes_of::<ScopeId>(self.selection.capacity())
            + bytes_of::<Extent>(self.extents.capacity())
            + bytes_of::<Option<Entry>>(self.facts.capacity());
        let extents = self.extents.iter();
        let rows = extents.fold(listed, |sum, extent| {
            sum + extent.rows.memory() + extent.base.memory()
        });
        rows + self.dictionary.memory() + self.boxed
    }

    /// Binds a value that holds nothing to the relations of a question and
    /// to the constants they name. The dictionary is held as memory already.
    pub(crate) fn begin<A: Account + ?Sized>(
        &mut self,
        nodes: &[Node],
        selected: &BTreeSet<ScopeId>,
        dictionary: Dictionary,
        account: &mut A,
    ) -> Result<(), A::Stop> {
        let listed = bytes_of::<(Node, Extent)>(nodes.len());
        account.hold(
            Quantity::Memory,
            listed + bytes_of::<ScopeId>(selected.len()),
        )?;
        self.nodes = nodes.into();
        self.extents = vec![Extent::default(); nodes.len()];
        self.selection = selection(selected);
        self.dictionary = dictionary;
        Ok(())
    }

    /// Records facts whose memory is held, in a list that has room for
    /// them, and gives back the memory of the list they came in.
    pub(crate) fn record<A: Account + ?Sized>(&mut self, entries: Vec<Entry>, account: &mut A) {
        let listed = bytes_of::<Entry>(entries.capacity());
        let boxed = entries.iter().map(Entry::boxed);
        self.boxed = boxed.fold(self.boxed, u64::saturating_add);
        self.facts.extend(entries.into_iter().map(Some));
        account.release(Quantity::Memory, listed);
    }
}

/// The selected scopes as a list of their number.
pub(crate) fn selection(selected: &BTreeSet<ScopeId>) -> Vec<ScopeId> {
    let mut listed = Vec::with_capacity(selected.len());
    listed.extend(selected);
    listed
}
