// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The content identity of a piece of evidence.

use alloc::vec::Vec;
use core::cmp::Ordering;

use entailkit_core::{Digest, Domain, KeyWriter, Sha256};
use entailkit_ir::{PreparedTheory, Sign};
use entailkit_terms::{TermError, TermId};

use crate::mismatch::Mismatch;
use crate::proof::{Body, Closure, Derivation, Evidence, Explanation, Step, Table};

/// The version of the layout of every key written here.
pub(crate) const VERSION: u8 = 1;

/// The field that opens the key of a step that uses a claim.
const CLAIM: u64 = 0;
/// The field that opens the key of a step that applies a rule.
const RULE: u64 = 1;
/// The field that opens the key of a derivation.
const DERIVATION: u64 = 2;
/// The field that opens the key of an interpretation.
const INTERPRETATION: u64 = 3;
/// The field that opens the key of an explanation.
const EXPLANATION: u64 = 4;
/// The field that opens the key of a closure.
const CLOSURE: u64 = 5;

/// A key that is digested as it is written. It requests no memory.
pub(crate) type Key = KeyWriter<Sha256>;

impl Evidence {
    /// The identity of what the evidence states about `theory`.
    ///
    /// The identity names a claim and a rule by its identity and a term and
    /// a relation by the digest of its content. It holds no handle and no
    /// position, so two theories with one snapshot give one identity to
    /// the same evidence, whatever the order of their declarations.
    ///
    /// The identity of a derivation covers its last step and every step
    /// that step rests on. The numbering of the steps, their order and a
    /// step the last one does not rest on leave it unchanged. The identity
    /// of an interpretation covers the rows of each signed relation it has
    /// a table for. The order of the tables and of the rows, a relation
    /// split over two tables and a repeated row leave it unchanged, and a
    /// table with no row changes it. The identity of an explanation covers
    /// what the identity of its derivation covers, and the rows of each
    /// level. The identity of a chase covers its question, its certificate,
    /// its witnesses, every step and every row with its pass. A witness is named by its
    /// rule, its variable and its frontier, and not by its position.
    ///
    /// An identity identifies content. It does not show that a checker
    /// accepts the evidence.
    ///
    /// A step names a claim or a rule by its position in `theory`. A
    /// derivation built on another instance with the same snapshot is read
    /// at the positions of this one, so the caller presents evidence to
    /// the instance it was built on. The work is bounded by the size of the
    /// evidence, up to the sorting of its rows, and no meter counts it.
    ///
    /// # Errors
    ///
    /// Returns the [`Mismatch`] of the first part that has no identity in
    /// `theory`: [`Mismatch::Snapshot`] for evidence about another theory,
    /// [`Mismatch::Empty`] for a derivation with no step,
    /// [`Mismatch::Claim`] and [`Mismatch::Rule`] for a position the theory
    /// does not hold, [`Mismatch::Order`] for a premise that is not an
    /// earlier step, [`Mismatch::Identity`] for an identity that is not
    /// that of the claim or the rule its step uses, [`Mismatch::Open`] and
    /// [`Mismatch::Entry`] for a term with a variable in it,
    /// [`Mismatch::Foreign`] for a term or a symbol of another instance of
    /// the theory, [`Mismatch::Length`] for more steps or tables than a
    /// position can name, and [`Mismatch::Chase`] for a witness, a firing
    /// or a head atom that a chase names and does not hold.
    pub fn identity(&self, theory: &PreparedTheory) -> Result<Digest, Mismatch> {
        let expected = theory.snapshot();
        if self.snapshot != expected {
            let found = self.snapshot;
            return Err(Mismatch::Snapshot { expected, found });
        }
        let mut key = KeyWriter::digesting(Domain::Evidence, VERSION);
        match &self.body {
            Body::Chase(chase) => return chase.identity(theory),
            Body::Derivation(derivation) => {
                let last = concluded(theory, derivation)?;
                key.uint(DERIVATION).digest(&expected).digest(&last);
            }
            Body::Interpretation(interpretation) => {
                key.uint(INTERPRETATION).digest(&expected);
                write(theory, &interpretation.tables, 0, &mut key)?;
            }
            Body::Explanation(explanation) => {
                let last = concluded(theory, &explanation.derivation)?;
                named(theory, explanation)?;
                key.uint(EXPLANATION).digest(&expected).digest(&last);
                key.uint(explanation.levels.len() as u64);
                let mut first = 0;
                for level in &explanation.levels {
                    write(theory, level, first, &mut key)?;
                    first += level.len();
                }
            }
        }
        Ok(key.sum())
    }
}

impl Closure {
    /// The identity of what the closure states about `theory`: the rows of
    /// each signed relation it has a table for.
    ///
    /// The derivation shows why the rows follow and is no part of what the
    /// closure states, so two closures that hold the same rows on other
    /// grounds have one identity. The rest is as for
    /// [`Evidence::identity`].
    ///
    /// # Errors
    ///
    /// Returns [`Mismatch::Snapshot`] for a closure of another theory,
    /// [`Mismatch::Entry`] for a term with a variable in it,
    /// [`Mismatch::Foreign`] for a term or a symbol of another instance of
    /// the theory, and [`Mismatch::Length`] for more tables than a position
    /// can name.
    pub fn identity(&self, theory: &PreparedTheory) -> Result<Digest, Mismatch> {
        let (expected, found) = (theory.snapshot(), self.snapshot);
        if found != expected {
            return Err(Mismatch::Snapshot { expected, found });
        }
        let mut key = KeyWriter::digesting(Domain::Evidence, VERSION);
        key.uint(CLOSURE).digest(&expected);
        write(theory, &self.interpretation.tables, 0, &mut key)?;
        Ok(key.sum())
    }
}

/// The digest of the last step of a derivation. The digest of a step covers
/// the digests of the steps it rests on.
fn concluded(theory: &PreparedTheory, derivation: &Derivation) -> Result<Digest, Mismatch> {
    let mut steps: Vec<Digest> = Vec::with_capacity(derivation.steps.len());
    for (index, step) in derivation.steps.iter().enumerate() {
        let position = u32::try_from(index).map_err(|_overflow| Mismatch::Length)?;
        let mut key = KeyWriter::digesting(Domain::Evidence, VERSION);
        match step {
            Step::Claim(claim) => {
                let found = at(theory.claims(), *claim, Mismatch::Claim { step: position })?;
                key.uint(CLAIM).digest(&found.identity);
            }
            Step::Rule {
                rule,
                substitution,
                premises,
            } => {
                let law = at(theory.rules(), *rule, Mismatch::Rule { step: position })?;
                key.uint(RULE).digest(&law.identity);
                key.uint(substitution.len() as u64);
                for (variable, &value) in (0_u32..).zip(substitution) {
                    let step = position;
                    key.digest(&content(theory, value, Mismatch::Open { step, variable })?);
                }
                key.uint(premises.len() as u64);
                for (port, &premise) in (0_u32..).zip(premises) {
                    let step = position;
                    let earlier = at(&steps, premise, Mismatch::Order { step, port })?;
                    key.digest(earlier);
                }
            }
        }
        steps.push(key.sum());
    }
    steps.last().copied().ok_or(Mismatch::Empty)
}

/// Checks that an explanation names the identity of the claim or the rule
/// of each step of its derivation and no other.
fn named(theory: &PreparedTheory, explanation: &Explanation) -> Result<(), Mismatch> {
    let steps = &explanation.derivation.steps;
    let length = steps.len().max(explanation.identities.len());
    for index in 0..length {
        let step = u32::try_from(index).map_err(|_overflow| Mismatch::Length)?;
        let used = match steps.get(index) {
            Some(Step::Claim(claim)) => {
                Some(at(theory.claims(), *claim, Mismatch::Claim { step })?.identity)
            }
            Some(Step::Rule { rule, .. }) => {
                Some(at(theory.rules(), *rule, Mismatch::Rule { step })?.identity)
            }
            None => None,
        };
        if used.as_ref() != explanation.identities.get(index) {
            return Err(Mismatch::Identity { step });
        }
    }
    Ok(())
}

/// Appends the rows that a list of tables gives each signed relation. A
/// mismatch counts the tables from `first` on.
fn write(
    theory: &PreparedTheory,
    listed: &[Table],
    first: usize,
    key: &mut Key,
) -> Result<(), Mismatch> {
    let mut tables = Vec::with_capacity(listed.len());
    for (index, stated) in (first..).zip(listed) {
        let table = u32::try_from(index).map_err(|_overflow| Mismatch::Length)?;
        let relation = theory.terms().symbol_digest(stated.relation);
        let relation = relation.map_err(|_error| Mismatch::Foreign)?;
        for (row, entries) in (0_u32..).zip(&stated.rows) {
            for (operand, &entry) in (0_u32..).zip(entries) {
                let open = Mismatch::Entry {
                    table,
                    row,
                    operand,
                };
                content(theory, entry, open)?;
            }
        }
        tables.push((stated.sign, relation, &*stated.rows));
    }
    let digest = |&entry: &TermId| theory.terms().digest(entry).ok();
    ordered(
        tables,
        |left, right| left.iter().map(digest).cmp(right.iter().map(digest)),
        key,
        |row, key| {
            key.uint(row.len() as u64);
            for &entry in row {
                key.digest(&content(theory, entry, Mismatch::Foreign)?);
            }
            Ok(())
        },
    )
}

/// The rows that one table states of a signed relation.
pub(crate) type Stated<'a, R> = (Sign, Digest, &'a [R]);

/// Appends the signed relations and their rows, each once and in the order
/// of their content.
///
/// The rows stay where they are. The list of those of one relation names
/// each by a reference, and the order reads their content again.
pub(crate) fn ordered<R>(
    mut tables: Vec<Stated<'_, R>>,
    order: impl Fn(&R, &R) -> Ordering,
    key: &mut Key,
    mut write: impl FnMut(&R, &mut Key) -> Result<(), Mismatch>,
) -> Result<(), Mismatch> {
    let relation = |&(sign, relation, _): &Stated<'_, R>| (sign, relation);
    tables.sort_unstable_by_key(relation);
    let same = |left: &_, right: &_| relation(left) == relation(right);
    key.uint(tables.chunk_by(same).count() as u64);
    for stated in tables.chunk_by(same) {
        let mut rows = Vec::with_capacity(stated.iter().map(|(.., rows)| rows.len()).sum());
        rows.extend(stated.iter().flat_map(|&(.., rows)| rows));
        rows.sort_unstable_by(|left, right| order(left, right));
        rows.dedup_by(|left, right| order(left, right) == Ordering::Equal);
        for (sign, relation, _) in stated.iter().take(1) {
            key.uint(u64::from(*sign == Sign::Negative));
            key.digest(relation).uint(rows.len() as u64);
        }
        for row in rows {
            write(row, key)?;
        }
    }
    Ok(())
}

/// The entry of a list at a position that evidence names. Returns
/// `missing` for a position the list does not hold.
pub(crate) fn at<T>(entries: &[T], position: u32, missing: Mismatch) -> Result<&T, Mismatch> {
    let index = usize::try_from(position).ok();
    index.and_then(|index| entries.get(index)).ok_or(missing)
}

/// Appends some digests as a set: each once and in order. The list is
/// ordered in place.
pub(crate) fn set(mut digests: Vec<Digest>, key: &mut Key) {
    digests.sort_unstable();
    digests.dedup();
    key.uint(digests.len() as u64);
    for digest in &digests {
        key.digest(digest);
    }
}

/// The digest of a closed term of the theory. Returns `open` for a term
/// with a variable in it.
pub(crate) fn content(
    theory: &PreparedTheory,
    term: TermId,
    open: Mismatch,
) -> Result<Digest, Mismatch> {
    theory.terms().digest(term).map_err(|error| match error {
        TermError::OpenTerm { .. } => open,
        _ => Mismatch::Foreign,
    })
}
