// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The certificate that a chase ends, and the obligations of its check.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::vec::Vec;
use core::fmt;

use entailkit_core::{Digest, Domain, KeyWriter};
use entailkit_ir::{PreparedTheory, Rule, ScopeId, Sign};
use entailkit_terms::{SymbolId, TermId};
use thin_rust_error::StructuredError;

use crate::identity::{VERSION, at, content, set};
use crate::mismatch::Mismatch;

/// The field that opens the key of each part of a certificate.
const RANK: u64 = 11;
const REACH: u64 = 12;
const PLACE: u64 = 13;
const BLOCK: u64 = 14;
const BLOCK_STEP: u64 = 15;
const TRACE: u64 = 17;
const HEAD_PLACE: u64 = 18;
const SUMMARIZED: u64 = 19;
const SUMMARY_ROW: u64 = 20;

/// The schedule a certificate is stated for and a chase follows.
///
/// A pass closes the rows under the rules without an existential variable
/// and then tests every existential trigger against that closed instance.
/// It adds the heads of the triggers that fire together. The passes repeat
/// until none fires.
pub const SCHEDULE: &str = "datalog-first/snapshot/v1";

/// A condition on rules under which a chase of them ends from every finite
/// set of claims.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Criterion {
    /// Weak acyclicity over positions refined by constants: no value at a
    /// position leads back to that position through the creation of a
    /// witness.
    WeakAcyclicity,
    /// Joint acyclicity over positions refined by constants: no existential
    /// variable needs a witness of its own, directly or through others, to
    /// create a witness. A value is followed only where every literal that
    /// holds a variable can hold the value.
    JointAcyclicity,
    /// Joint acyclicity that leaves out the firings which the schedule
    /// [`SCHEDULE`] never makes, because the head holds already.
    RestrictedJointAcyclicity,
    /// Super-weak acyclicity: joint acyclicity over the atoms of the rules
    /// in place of positions. A value is followed from a head atom to a body
    /// literal only where one row can be an instance of both, with each
    /// witness distinct from every value it is created for.
    SuperWeakAcyclicity,
    /// Model-summarizing acyclicity: in the closure of every row over the
    /// constants of the rules, with one constant in place of all witnesses
    /// of an existential variable, no such constant depends on itself.
    ModelSummarizingAcyclicity,
}

impl Criterion {
    /// Every criterion, in the order in which an analysis tries them.
    pub const ALL: [Self; 5] = [
        Self::WeakAcyclicity,
        Self::JointAcyclicity,
        Self::RestrictedJointAcyclicity,
        Self::SuperWeakAcyclicity,
        Self::ModelSummarizingAcyclicity,
    ];

    /// The name of the criterion.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::WeakAcyclicity => "weak-acyclicity",
            Self::JointAcyclicity => "joint-acyclicity",
            Self::RestrictedJointAcyclicity => "restricted-joint-acyclicity",
            Self::SuperWeakAcyclicity => "super-weak-acyclicity",
            Self::ModelSummarizingAcyclicity => "model-summarizing-acyclicity",
        }
    }

    /// The version of the obligations that a certificate under this
    /// criterion states. It changes when an obligation or the notion of a
    /// position does.
    #[must_use]
    pub const fn law(self) -> u32 {
        match self {
            Self::WeakAcyclicity
            | Self::JointAcyclicity
            | Self::RestrictedJointAcyclicity
            | Self::SuperWeakAcyclicity
            | Self::ModelSummarizingAcyclicity => 1,
        }
    }
}

/// The criteria that do not cover some rules, each with the rule it fails at.
///
/// A criterion that an analysis did not finish is absent, because it did
/// not refuse the rules. A refusal does not show that a chase diverges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Refusals([Option<u32>; Criterion::ALL.len()]);

impl Refusals {
    /// Records that a criterion fails at the rule of a position.
    pub const fn record(&mut self, criterion: Criterion, rule: u32) {
        self.0[criterion as usize] = Some(rule);
    }

    /// The position of the first rule that a criterion fails at, or `None`
    /// for a criterion that did not refuse the rules.
    #[must_use]
    pub const fn rule(&self, criterion: Criterion) -> Option<u32> {
        self.0[criterion as usize]
    }

    /// Whether no criterion refused the rules.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.iter().next().is_none()
    }

    /// Each criterion that refused the rules with the position of its rule,
    /// in the order of [`Criterion::ALL`].
    pub fn iter(&self) -> impl Iterator<Item = (Criterion, u32)> {
        let rules = Criterion::ALL.into_iter().zip(self.0);
        rules.filter_map(|(criterion, rule)| Some((criterion, rule?)))
    }
}

/// A place that a variable of a rule stands at: a slot of a signed relation
/// in the rows that hold some constants at other slots.
///
/// Two positions of one slot are compatible when no slot holds different
/// constants in the two. A row can be read at one and written at the other
/// only then.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    /// The sign the relation is read or concluded with.
    pub sign: Sign,
    /// The relation.
    pub relation: SymbolId,
    /// The operand the variable stands at.
    pub slot: u32,
    /// For each operand of the relation, the constant the atom has there,
    /// or `None` for a variable.
    pub constants: Box<[Option<TermId>]>,
}

/// The rank of a position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rank {
    /// The position.
    pub position: Position,
    /// A bound on the number of witnesses that a value at the position
    /// rests on, one on another.
    pub rank: u32,
}

/// Where the witnesses of one existential variable can stand, and the
/// place of the variable in the order of the existential variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reach {
    /// The position of the rule in the theory.
    pub rule: u32,
    /// The ordinal of the variable among the existential variables of the
    /// rule.
    pub variable: u32,
    /// The positions at which a head writes a witness of the variable.
    pub positions: Box<[Position]>,
    /// A bound on the number of witnesses that a witness of the variable
    /// rests on, one on another.
    pub rank: u32,
}

/// A place at which a head writes a value: an operand of one of its atoms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HeadPlace {
    /// The position of the rule in the theory.
    pub rule: u32,
    /// The position of the atom in the head of the rule.
    pub atom: u32,
    /// The operand of the atom.
    pub slot: u32,
}

/// Where the rules write the witnesses of one existential variable, and the
/// place of the variable in the order of the existential variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trace {
    /// The position of the rule in the theory.
    pub rule: u32,
    /// The ordinal of the variable among the existential variables of the
    /// rule.
    pub variable: u32,
    /// The places at which a head writes a witness of the variable.
    pub places: Box<[HeadPlace]>,
    /// A bound on the number of witnesses that a witness of the variable
    /// rests on, one on another.
    pub rank: u32,
}

/// The constant that stands for all witnesses of one existential variable in
/// a summary, with its place in the order of these variables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Summarized {
    /// The position of the rule in the theory. Rules of one identity are one
    /// rule, and any of their positions names it.
    pub rule: u32,
    /// The ordinal of the variable among the existential variables of the
    /// rule.
    pub variable: u32,
    /// A bound on the number of witnesses that a witness of the variable
    /// rests on, one on another.
    pub rank: u32,
}

/// A value of a row of a summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SummaryValue {
    /// A constant of the rules.
    Constant(TermId),
    /// Every constant, in a summary of rules that hold none.
    Other,
    /// The witnesses of one existential variable, by its entry in the
    /// argument.
    Witness(u32),
}

/// The rows of one relation with one sign in a summary that hold a witness.
/// Every row without one is in the summary and is not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryTable {
    /// The sign the rows hold with.
    pub sign: Sign,
    /// The relation, which some rule body reads with that sign.
    pub relation: SymbolId,
    /// The rows.
    pub rows: Box<[Box<[SummaryValue]>]>,
}

/// A value of a block. A variable stands for the value that a firing gives
/// it, whatever that is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Placeholder {
    /// A constant of the theory.
    Constant(TermId),
    /// The value of a variable of the creating rule, by its position in the
    /// variable list of that rule. The witness itself is one of these.
    Creator(u32),
    /// The value of a universal variable of the blocked rule. The variable
    /// that holds the witness is not one of these.
    Blocked(u32),
}

/// A row that a block rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Support {
    /// A body literal of the firing that created the witness.
    CreatorBody(u32),
    /// A head atom of the firing that created the witness.
    CreatorHead(u32),
    /// A body literal of the blocked rule.
    Body(u32),
    /// What an earlier step of the block concludes.
    Step(u32),
}

/// The use of a rule with no existential variable in a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockStep {
    /// The position of the rule in the theory.
    pub rule: u32,
    /// One value for each variable of the rule, in order.
    pub substitution: Box<[Placeholder]>,
    /// The row of each body literal, in body order.
    pub premises: Box<[Support]>,
}

/// A derivation that an existential rule never fires with a witness of one
/// existential variable as the value of one of its universal variables.
///
/// The witness was created by a firing of its rule in an earlier pass, so
/// the body and the head of that firing are rows. The body of the blocked
/// rule holds as well. The steps derive further rows from these with rules
/// that have no existential variable, and the schedule closes the rows
/// under those rules before it tests a trigger. When the derived rows
/// satisfy the whole head of the blocked rule, the trigger is not active.
/// The values are variables, so the derivation is one for every firing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// The position of the blocked rule in the theory.
    pub rule: u32,
    /// The universal variable of the blocked rule that holds the witness.
    pub variable: u32,
    /// The position of the rule that creates the witness.
    pub creator: u32,
    /// The ordinal of the witness among the existential variables of the
    /// creating rule.
    pub witness: u32,
    /// The steps, each after those it rests on.
    pub steps: Box<[BlockStep]>,
    /// A value for each existential variable of the blocked rule under
    /// which its head holds.
    pub values: Box<[Placeholder]>,
    /// The row of each head atom of the blocked rule, in order.
    pub head: Box<[Support]>,
}

/// Why a chase of some rules ends, in the form of one [`Criterion`].
///
/// The enum is exhaustive, so a checker that lacks the obligations of a new
/// form does not compile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Argument {
    /// [`Criterion::WeakAcyclicity`]: the rank of each position at which a
    /// body holds a variable that its head uses, and of each position at
    /// which a head holds a variable.
    ///
    /// A value that a rule carries from its body to its head goes to no
    /// lower rank, a witness goes to a higher rank than every value it is
    /// created for, and a value that is written at one position is read at
    /// no lower one. By induction on the rank, finitely many values reach
    /// each position.
    Ranks(Box<[Rank]>),
    /// [`Criterion::JointAcyclicity`]: where the witnesses of each
    /// existential variable of the rules can stand.
    ///
    /// The positions of a variable hold those that its rule writes it at.
    /// They are closed under every rule: when each body literal that holds
    /// some variable can read it at one of the positions, those that the
    /// head writes that variable at are among them. When the rule has
    /// existential variables, each has a greater rank than the witness.
    /// By induction on the rank, each existential variable has finitely
    /// many witnesses.
    Joint(Box<[Reach]>),
    /// [`Criterion::RestrictedJointAcyclicity`]: the same, except that a
    /// rule need not be followed for a variable that a block covers.
    Restricted {
        /// Where the witnesses of each existential variable can stand.
        reaches: Box<[Reach]>,
        /// The firings that never happen.
        blocks: Box<[Block]>,
    },
    /// [`Criterion::SuperWeakAcyclicity`]: where the rules write the
    /// witnesses of each existential variable.
    ///
    /// The places of a variable hold those of its own rule. They are closed
    /// under every rule: when each body literal that holds some variable can
    /// read it from a row written at one of the places, those at which the
    /// head writes that variable are among them, and each existential
    /// variable of the rule has a greater rank than the witness. A row can
    /// be read so when the head atom and the literal have a common instance.
    /// A witness is a term over the values its rule was fired with, so it is
    /// none of these values, no constant and no witness of another variable.
    SuperWeak(Box<[Trace]>),
    /// [`Criterion::ModelSummarizingAcyclicity`]: a model of the rules that
    /// every chase of them maps into.
    ///
    /// The model holds every row over the constants of the rules and the rows
    /// that are listed. Any constant of the rules stands for all that no rule
    /// holds, and rules without a constant have one value for them. Every
    /// rule holds in it with one value for all witnesses of an existential
    /// variable. The map that takes each constant and each witness to its
    /// value takes every row of a chase to a row of the model. When a rule
    /// fires in the model over a value of witnesses, each existential
    /// variable of the rule has a greater rank than that value. By induction
    /// on the rank, each existential variable has finitely many witnesses.
    Summary {
        /// Each existential variable of the rules.
        witnesses: Box<[Summarized]>,
        /// The rows that hold a witness.
        tables: Box<[SummaryTable]>,
    },
}

/// The identity of what a chase starts from: the snapshot of a theory and
/// the scopes whose asserted claims it reads.
///
/// The snapshot covers every claim, so a claim more or less, in any scope,
/// gives another identity, and so does another selection. The order of the
/// scopes and a scope listed twice leave it unchanged.
///
/// # Errors
///
/// Returns [`Mismatch::Foreign`] for a scope of another theory.
pub fn source_identity(
    theory: &PreparedTheory,
    scopes: impl IntoIterator<Item = ScopeId>,
) -> Result<Digest, Mismatch> {
    let scopes = scopes.into_iter().map(|scope| theory.scope_digest(scope));
    let scopes: Result<BTreeSet<Digest>, _> = scopes.collect();
    let mut key = KeyWriter::new(Domain::Source, VERSION);
    key.digest(&theory.snapshot());
    set(&scopes.map_err(|_error| Mismatch::Foreign)?, &mut key);
    Ok(key.finish().digest())
}

/// A proposal that the chase of the rules of a theory ends under one
/// schedule, from one source.
///
/// The certificate is about every rule and every never-derive declaration
/// of the theory together. It says nothing about another set of rules, a
/// larger one included. Its argument reads the rules alone and no claim. It
/// is bound to the source of its chase all the same, so it does not pass to
/// a chase from other claims or other scopes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminationCertificate {
    /// The version of the obligations, which is [`Criterion::law`].
    pub law: u32,
    /// The identity of the rules and the never-derive declarations, which
    /// is [`PreparedTheory::program`](entailkit_ir::PreparedTheory::program).
    pub program: Digest,
    /// The name of the schedule, which is [`SCHEDULE`].
    pub schedule: Box<str>,
    /// The identity of what the chase starts from, which is
    /// [`source_identity`].
    pub source: Digest,
    /// The argument, which is in the form of its criterion.
    pub argument: Argument,
}

impl TerminationCertificate {
    /// The criterion that the certificate is stated under.
    #[must_use]
    pub const fn criterion(&self) -> Criterion {
        match self.argument {
            Argument::Ranks(_) => Criterion::WeakAcyclicity,
            Argument::Joint(_) => Criterion::JointAcyclicity,
            Argument::Restricted { .. } => Criterion::RestrictedJointAcyclicity,
            Argument::SuperWeak(_) => Criterion::SuperWeakAcyclicity,
            Argument::Summary { .. } => Criterion::ModelSummarizingAcyclicity,
        }
    }

    /// The number of entries a reader of the certificate reads: one for
    /// each rank, reach, position, block, step, trace, place and witness and
    /// each row and table of a summary, and one for
    /// each constant, value and row these name.
    #[must_use]
    pub fn entries(&self) -> usize {
        let sites = |reaches: &[Reach]| {
            let positions = reaches.iter().flat_map(|reach| &reach.positions);
            let positions = positions.map(|position| 1 + position.constants.len());
            reaches.len() + positions.sum::<usize>()
        };
        match &self.argument {
            Argument::Ranks(ranks) => {
                let ranks = ranks.iter();
                ranks
                    .map(|rank| 1 + rank.position.constants.len())
                    .sum::<usize>()
            }
            Argument::Joint(reaches) => sites(reaches),
            Argument::Restricted { reaches, blocks } => {
                let steps = blocks.iter().flat_map(|block| &block.steps);
                let steps = steps.map(|step| 1 + step.substitution.len() + step.premises.len());
                let heads = blocks.iter();
                let heads = heads.map(|block| 1 + block.values.len() + block.head.len());
                sites(reaches) + steps.chain(heads).sum::<usize>()
            }
            Argument::SuperWeak(traces) => traces.iter().map(|trace| 1 + trace.places.len()).sum(),
            Argument::Summary { witnesses, tables } => {
                let rows = tables.iter().flat_map(|table| &table.rows);
                let rows = rows.map(|row| 1 + row.len()).sum::<usize>();
                witnesses.len() + tables.len() + rows
            }
        }
    }

    /// Appends the content of the certificate to a key, each list as a set.
    pub(crate) fn write(
        &self,
        theory: &PreparedTheory,
        key: &mut KeyWriter,
    ) -> Result<(), Mismatch> {
        key.text(self.criterion().id());
        key.uint(u64::from(self.law));
        key.digest(&self.program);
        key.text(&self.schedule);
        key.digest(&self.source);
        match &self.argument {
            Argument::Ranks(ranks) => {
                let rank = |rank: &Rank| {
                    let mut entry = opened(RANK);
                    place(theory, &rank.position, &mut entry)?;
                    entry.uint(u64::from(rank.rank));
                    Ok(entry.finish().digest())
                };
                set(&digests(ranks, rank)?, key);
            }
            Argument::Joint(reaches) => {
                set(&digests(reaches, |reach| reached(theory, reach))?, key);
            }
            Argument::Restricted { reaches, blocks } => {
                set(&digests(reaches, |reach| reached(theory, reach))?, key);
                set(&digests(blocks, |block| blocked(theory, block))?, key);
            }
            Argument::SuperWeak(traces) => {
                set(&digests(traces, |trace| traced(theory, trace))?, key);
            }
            Argument::Summary { witnesses, tables } => {
                let created = |held: &Summarized| {
                    let mut entry = opened(SUMMARIZED);
                    entry.digest(&named(theory, held.rule)?.identity);
                    entry.uint(u64::from(held.variable));
                    entry.uint(u64::from(held.rank));
                    Ok(entry.finish().digest())
                };
                set(&digests(witnesses, created)?, key);
                let mut rows = BTreeSet::new();
                for table in tables {
                    rows.extend(summary(theory, witnesses, table)?);
                }
                set(&rows, key);
            }
        }
        Ok(())
    }
}

/// A key of a part of a certificate.
fn opened(field: u64) -> KeyWriter {
    let mut entry = KeyWriter::new(Domain::Evidence, VERSION);
    entry.uint(field);
    entry
}

/// The digests of the entries of a list, as a set.
fn digests<T>(
    entries: &[T],
    digest: impl FnMut(&T) -> Result<Digest, Mismatch>,
) -> Result<BTreeSet<Digest>, Mismatch> {
    entries.iter().map(digest).collect()
}

/// Appends the content of a position.
fn place(
    theory: &PreparedTheory,
    position: &Position,
    entry: &mut KeyWriter,
) -> Result<(), Mismatch> {
    let relation = theory.terms().symbol_digest(position.relation);
    entry.uint(u64::from(position.sign == Sign::Negative));
    entry.digest(&relation.map_err(|_error| Mismatch::Foreign)?);
    entry.uint(u64::from(position.slot));
    entry.uint(position.constants.len() as u64);
    for constant in &position.constants {
        entry.uint(u64::from(constant.is_some()));
        if let Some(term) = *constant {
            entry.digest(&content(theory, term, Mismatch::Foreign)?);
        }
    }
    Ok(())
}

/// The rule at a position that a part of a certificate names.
fn named(theory: &PreparedTheory, rule: u32) -> Result<&Rule, Mismatch> {
    at(theory.rules(), rule, Mismatch::Foreign)
}

/// The digest of a reach.
fn reached(theory: &PreparedTheory, reach: &Reach) -> Result<Digest, Mismatch> {
    let mut entry = opened(REACH);
    entry.digest(&named(theory, reach.rule)?.identity);
    entry.uint(u64::from(reach.variable));
    entry.uint(u64::from(reach.rank));
    let position = |position: &Position| {
        let mut entry = opened(PLACE);
        place(theory, position, &mut entry)?;
        Ok(entry.finish().digest())
    };
    set(&digests(&reach.positions, position)?, &mut entry);
    Ok(entry.finish().digest())
}

/// The digest of a trace.
fn traced(theory: &PreparedTheory, trace: &Trace) -> Result<Digest, Mismatch> {
    let mut entry = opened(TRACE);
    entry.digest(&named(theory, trace.rule)?.identity);
    entry.uint(u64::from(trace.variable));
    entry.uint(u64::from(trace.rank));
    let written = |place: &HeadPlace| {
        let mut entry = opened(HEAD_PLACE);
        entry.digest(&named(theory, place.rule)?.identity);
        entry.uint(u64::from(place.atom));
        entry.uint(u64::from(place.slot));
        Ok(entry.finish().digest())
    };
    set(&digests(&trace.places, written)?, &mut entry);
    Ok(entry.finish().digest())
}

/// The digests of the rows of a table of a summary.
fn summary(
    theory: &PreparedTheory,
    witnesses: &[Summarized],
    table: &SummaryTable,
) -> Result<BTreeSet<Digest>, Mismatch> {
    let relation = theory.terms().symbol_digest(table.relation);
    let relation = relation.map_err(|_error| Mismatch::Foreign)?;
    digests(&table.rows, |row| {
        let mut entry = opened(SUMMARY_ROW);
        entry.uint(u64::from(table.sign == Sign::Negative));
        entry.digest(&relation).uint(row.len() as u64);
        for value in row {
            match *value {
                SummaryValue::Constant(term) => {
                    let term = content(theory, term, Mismatch::Foreign)?;
                    entry.uint(0).digest(&term)
                }
                SummaryValue::Other => entry.uint(1),
                SummaryValue::Witness(place) => {
                    let held = at(witnesses, place, Mismatch::Foreign)?;
                    let rule = &named(theory, held.rule)?.identity;
                    entry.uint(2).digest(rule).uint(u64::from(held.variable))
                }
            };
        }
        Ok(entry.finish().digest())
    })
}

/// The digest of a block. The digest of a step covers those of the steps it
/// rests on, so the order of the steps does not change it.
fn blocked(theory: &PreparedTheory, block: &Block) -> Result<Digest, Mismatch> {
    let mut steps: Vec<Digest> = Vec::with_capacity(block.steps.len());
    for step in &block.steps {
        let mut entry = opened(BLOCK_STEP);
        entry.digest(&named(theory, step.rule)?.identity);
        stand(theory, &step.substitution, &mut entry)?;
        rest(&steps, &step.premises, &mut entry)?;
        steps.push(entry.finish().digest());
    }
    let mut entry = opened(BLOCK);
    entry.digest(&named(theory, block.rule)?.identity);
    entry.uint(u64::from(block.variable));
    entry.digest(&named(theory, block.creator)?.identity);
    entry.uint(u64::from(block.witness));
    stand(theory, &block.values, &mut entry)?;
    rest(&steps, &block.head, &mut entry)?;
    set(&steps.into_iter().collect(), &mut entry);
    Ok(entry.finish().digest())
}

/// Appends the values of a block.
fn stand(
    theory: &PreparedTheory,
    values: &[Placeholder],
    entry: &mut KeyWriter,
) -> Result<(), Mismatch> {
    entry.uint(values.len() as u64);
    for value in values {
        match *value {
            Placeholder::Constant(term) => {
                let term = content(theory, term, Mismatch::Foreign)?;
                entry.uint(0).digest(&term)
            }
            Placeholder::Creator(variable) => entry.uint(1).uint(u64::from(variable)),
            Placeholder::Blocked(variable) => entry.uint(2).uint(u64::from(variable)),
        };
    }
    Ok(())
}

/// Appends the rows that a part of a block rests on.
fn rest(steps: &[Digest], rows: &[Support], entry: &mut KeyWriter) -> Result<(), Mismatch> {
    entry.uint(rows.len() as u64);
    for row in rows {
        match *row {
            Support::CreatorBody(atom) => entry.uint(0).uint(u64::from(atom)),
            Support::CreatorHead(atom) => entry.uint(1).uint(u64::from(atom)),
            Support::Body(atom) => entry.uint(2).uint(u64::from(atom)),
            Support::Step(step) => entry.uint(3).digest(at(steps, step, Mismatch::Foreign)?),
        };
    }
    Ok(())
}

/// The first obligation that a termination certificate fails.
///
/// An entry is named by its position in the ranks, in the reaches, in the
/// blocks or in the traces, and a rule by its position in the theory. The
/// trace of a super-weak argument is a reach here, and its places are the
/// positions of the reach. So is a witness of a summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uncertain {
    /// The certificate is stated under another version of its criterion.
    Law {
        /// The version that is checked.
        expected: u32,
        /// The version the certificate states.
        found: u32,
    },
    /// The certificate is about other rules or never-derive declarations.
    Program {
        /// The identity of those of the theory.
        expected: Digest,
        /// The identity the certificate names.
        found: Digest,
    },
    /// The certificate is stated for another schedule.
    Schedule,
    /// The certificate is for a chase from another snapshot or from other
    /// scopes.
    Source {
        /// The identity of the source that is read.
        expected: Digest,
        /// The identity the certificate names.
        found: Digest,
    },
    /// An entry ranks a position that an earlier entry ranks or that no
    /// rule has.
    Position {
        /// The entry.
        entry: u32,
    },
    /// A position of a rule has no rank.
    Unranked {
        /// The rule.
        rule: u32,
    },
    /// The ranks of the positions of a rule are not in the order its
    /// variables need.
    Order {
        /// The rule.
        rule: u32,
    },
    /// A position that a rule writes has a higher rank than a compatible
    /// position that a rule reads.
    Flow {
        /// The entry of the position written.
        written: u32,
        /// The entry of the position read.
        read: u32,
    },
    /// An existential variable of a rule has no reach.
    Unreached {
        /// The rule.
        rule: u32,
        /// The ordinal of the variable among the existential variables of
        /// the rule.
        variable: u32,
    },
    /// A reach is of no existential variable or of that of an earlier
    /// reach, or it holds a position twice or one that no head writes.
    Reach {
        /// The entry.
        entry: u32,
    },
    /// The positions of a reach leave out one at which a rule writes the
    /// witness.
    Escape {
        /// The entry of the reach.
        entry: u32,
        /// The rule.
        rule: u32,
    },
    /// A rule can create a witness for a witness of a reach, and the reach
    /// of an existential variable of the rule has no greater rank.
    Precedence {
        /// The entry of the reach.
        entry: u32,
        /// The rule.
        rule: u32,
    },
    /// A block names no existential variable of a rule or no universal
    /// variable of an existential rule, or those of an earlier block.
    Block {
        /// The entry.
        entry: u32,
    },
    /// A step of a block does not follow from the rows it names.
    Replay {
        /// The entry of the block.
        entry: u32,
        /// The step.
        step: u32,
    },
    /// The rows of a block do not satisfy the head of the blocked rule.
    Open {
        /// The entry of the block.
        entry: u32,
    },
    /// A row of a summary is listed twice, does not fit a relation that some
    /// rule body reads, or holds no witness of the summary.
    Row {
        /// The table.
        table: u32,
        /// The row in the table.
        row: u32,
    },
}

impl StructuredError for Uncertain {
    thin_rust_error::error_visit! {
        Law { expected, found } => "uncertain-law" {
            "expected" => Unsigned(u128::from(*expected)),
            "found" => Unsigned(u128::from(*found)),
        },
        Program { expected, found } => "uncertain-program" {
            "expected" => Bytes(expected.as_bytes()),
            "found" => Bytes(found.as_bytes()),
        },
        Schedule => "uncertain-schedule" {},
        Source { expected, found } => "uncertain-source" {
            "expected" => Bytes(expected.as_bytes()),
            "found" => Bytes(found.as_bytes()),
        },
        Position { entry } => "uncertain-position" { "entry" => Unsigned(u128::from(*entry)) },
        Unranked { rule } => "uncertain-unranked" { "rule" => Unsigned(u128::from(*rule)) },
        Order { rule } => "uncertain-order" { "rule" => Unsigned(u128::from(*rule)) },
        Flow { written, read } => "uncertain-flow" {
            "written" => Unsigned(u128::from(*written)),
            "read" => Unsigned(u128::from(*read)),
        },
        Unreached { rule, variable } => "uncertain-unreached" {
            "rule" => Unsigned(u128::from(*rule)),
            "variable" => Unsigned(u128::from(*variable)),
        },
        Reach { entry } => "uncertain-reach" { "entry" => Unsigned(u128::from(*entry)) },
        Escape { entry, rule } => "uncertain-escape" {
            "entry" => Unsigned(u128::from(*entry)),
            "rule" => Unsigned(u128::from(*rule)),
        },
        Precedence { entry, rule } => "uncertain-precedence" {
            "entry" => Unsigned(u128::from(*entry)),
            "rule" => Unsigned(u128::from(*rule)),
        },
        Block { entry } => "uncertain-block" { "entry" => Unsigned(u128::from(*entry)) },
        Replay { entry, step } => "uncertain-replay" {
            "entry" => Unsigned(u128::from(*entry)),
            "step" => Unsigned(u128::from(*step)),
        },
        Open { entry } => "uncertain-open" { "entry" => Unsigned(u128::from(*entry)) },
        Row { table, row } => "uncertain-row" {
            "table" => Unsigned(u128::from(*table)),
            "row" => Unsigned(u128::from(*row)),
        },
    }
}

impl fmt::Display for Uncertain {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Law { expected, found } => write!(
                formatter,
                "termination certificate states version {found} of its criterion, not {expected}"
            ),
            Self::Program { expected, found } => write!(
                formatter,
                "termination certificate about program {found}, not {expected}"
            ),
            Self::Schedule => {
                formatter.write_str("termination certificate is stated for another schedule")
            }
            Self::Source { expected, found } => write!(
                formatter,
                "termination certificate for source {found}, not {expected}"
            ),
            Self::Position { entry } => write!(
                formatter,
                "rank {entry} is of a repeated position or of one that no rule has"
            ),
            Self::Unranked { rule } => write!(formatter, "a position of rule {rule} has no rank"),
            Self::Order { rule } => write!(
                formatter,
                "the ranks of rule {rule} do not rise as its variables need"
            ),
            Self::Flow { written, read } => write!(
                formatter,
                "rank {written} of a written position is above rank {read} of a compatible read position"
            ),
            Self::Unreached { rule, variable } => write!(
                formatter,
                "existential variable {variable} of rule {rule} has no reach"
            ),
            Self::Reach { entry } => write!(
                formatter,
                "reach {entry} is repeated, of no existential variable, or holds a position no head writes"
            ),
            Self::Escape { entry, rule } => write!(
                formatter,
                "rule {rule} writes a witness at a position that reach {entry} leaves out"
            ),
            Self::Precedence { entry, rule } => write!(
                formatter,
                "rule {rule} can create a witness for one of reach {entry} without a greater rank"
            ),
            Self::Block { entry } => write!(
                formatter,
                "block {entry} is repeated or names no variable it can block"
            ),
            Self::Replay { entry, step } => write!(
                formatter,
                "step {step} of block {entry} does not follow from its rows"
            ),
            Self::Open { entry } => write!(
                formatter,
                "block {entry} does not satisfy the head of its rule"
            ),
            Self::Row { table, row } => write!(
                formatter,
                "row {row} of summary table {table} is repeated, holds no witness, or is of no relation a body reads"
            ),
        }
    }
}
