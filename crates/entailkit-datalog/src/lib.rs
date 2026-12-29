// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Recursive Datalog evaluation with resumption and maintenance.
//!
//! [`evaluate`] reads the rules one question depends on and the asserted
//! claims of the selected scopes, and derives every literal of those
//! relations that follows. A relation read with a sign is one predicate,
//! so signed rules are positive Datalog, and a rule set that reads its own
//! conclusions is evaluated to its least model. The function proposes a
//! derivation for each sign the question follows with and one
//! interpretation for the signs it does not follow with. It decides
//! nothing: a caller reports only what a checker accepts. [`saturate`]
//! runs the same evaluation and proposes every row of one relation with one
//! derivation for all of them.
//!
//! The derived facts live in a [`Materialization`] the caller keeps. A
//! stopped evaluation continues from it, and a completed one is maintained
//! from it when the selected scopes change.
//!
//! Rules and claims are read in the order of their identities, and rows in
//! the order of the digests of their terms. The proposals and the steps of
//! an evaluation therefore follow the content of the theory and not the
//! order in which it was declared.
//!
//! The evaluator works by stratum and reads only the newest facts in each
//! round. It names each constant by an id in the order of the digests,
//! keeps the rows of a relation as sorted runs of ids, and extends every
//! way the first literals of a rule body hold by the next literal in one
//! step of the store. One row can follow in several ways: the derivation
//! kept is the least by the order of the rules, then by the place of the
//! literal that reads the newest facts, then by the rows the body literals
//! read in body order.
//!
//! A caller asks with [`Proofs`] for the derivations the state kept or for
//! derivations of least height. The state keeps no height. Least heights are
//! computed for the call that asks: the relations the question depends on
//! are evaluated again as one stratum, whose commits add the facts of each
//! height in turn, up to the height of the question.
//!
//! An [`Instance`] runs the same rounds over a whole theory for a chase. It
//! closes the rows under the rules with no existential variable, finds the
//! ways a body holds, and takes rows that a caller gives as the start of the
//! next pass. It covers no existential rule itself. Its rows live in
//! [`Passes`] that the caller keeps, and a stopped run continues from them.
//!
//! A step of work is a term, a claim or a rule read, a part of a fact
//! built, or a line of 64 bytes of a run, of solutions or of candidate
//! rows read or written.

#![no_std]

extern crate alloc;

mod commit;
mod heights;
mod instance;
mod maintain;
mod program;
mod propose;
mod rounds;
mod state;

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use entailkit_core::{bytes_of, gather_bytes};
use entailkit_evidence::{Body, Charge, Closure, Meter, Mismatch, Stop, Unsupported};
use entailkit_ir::{PreparedTheory, Query, ScopeId};
use entailkit_terms::{SymbolId, TermError};
use thin_rust_error::StructuredError;

#[cfg(feature = "construction-exercise")]
pub use instance::Construction;
pub use instance::{Ground, Instance, Passes, Pattern};
pub use state::{Fact, FactRecord, Materialization, Origin};

/// Why an evaluation proposes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Halt {
    /// The meter refused a reservation.
    Stopped(Stop),
    /// The question depends on a part of the theory that evaluation does
    /// not cover.
    Unsupported(Unsupported),
    /// The evaluation is at fault, or its state belongs to another
    /// question or another theory.
    Failed(Mismatch),
}

impl StructuredError for Halt {
    thin_rust_error::error_visit! {
        Stopped(stop) => "halt-stopped" { "cause" => Cause(stop) },
        Unsupported(part) => "halt-unsupported" { "part" => Record(part) },
        Failed(mismatch) => "halt-failed" { "cause" => Cause(mismatch) },
    }
}

impl From<Stop> for Halt {
    fn from(stop: Stop) -> Self {
        Self::Stopped(stop)
    }
}

impl From<Unsupported> for Halt {
    fn from(part: Unsupported) -> Self {
        Self::Unsupported(part)
    }
}

impl From<TermError> for Halt {
    /// A theory reads its own terms and symbols without error, so an error
    /// is a term or a symbol that another instance issued.
    fn from(_error: TermError) -> Self {
        Self::Failed(Mismatch::Foreign)
    }
}

/// Which derivation of a sign that the question follows with is proposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proofs {
    /// The derivation that the state kept. It can differ with the calls
    /// that filled the state, and a lower one can exist.
    Kept,
    /// A derivation of least height, as an
    /// [`Explanation`](entailkit_evidence::Explanation) with the evidence
    /// that none is lower.
    ///
    /// Each fact of the derivation has a derivation of least height. A
    /// claim in force that states the fact comes before every rule, and the
    /// least such claim by identity is taken. Of the rule applications that
    /// conclude the fact at its least height, the one taken is the least by
    /// the identity of the rule, then by the place of the last body literal
    /// that reads a fact of the height below, then by the rows the body
    /// literals read, compared in body order by the digests of their terms.
    /// The explanation therefore follows the theory, the question and the
    /// selected scopes, and not the calls that filled the state.
    LeastHeight,
}

/// Proposes evidence about a question from the asserted claims of the
/// selected scopes.
///
/// The proposals are the derivation that `proofs` asks for, for each sign
/// the question follows with, positive first, and then one interpretation
/// when it does not follow with some sign. The interpretation holds every row of every signed
/// relation that an open sign of the question depends on.
///
/// `state` holds the facts derived so far and the call continues from
/// them. A state that was filled under another selection of scopes is
/// maintained first: the claims of a scope that left are withdrawn, those
/// of a scope that joined are added, and every fact that rested only on a
/// withdrawn claim is removed. The facts a completed call leaves are the
/// least model of the rules and the claims in force, whatever calls came
/// before it. The derivation kept for a fact can differ with those calls.
///
/// The state changes only in whole steps whose work is reserved before
/// they are applied. A stopped call therefore leaves a state that a later
/// call continues, and a call that continues takes the steps an
/// uninterrupted call takes from that point. Every call first lists every
/// rule and every claim of the theory, reads the rules the question
/// depends on and reserves that reading, so a call that continues
/// consumes that work again. The proposals are no part of the state: the
/// call that returns them builds them in full. That holds for the least
/// heights too: every call that asks for them evaluates the relations the
/// question depends on again, from the claims in force up to the height of
/// the question, and keeps none of it.
///
/// The proposals are held as memory: the capacity of their list, and each at
/// [`Body::memory`]. What the call needs besides the state and the proposals
/// is given back when it ends.
///
/// The call attributes its reservations: the theory, the constants and
/// the selected scopes to [`Charge::Reading`], a change of the selection
/// to [`Charge::Maintenance`], the rounds to [`Charge::Search`] and the
/// proposals to [`Charge::Evidence`]. It reports each step it applies to
/// the state with [`Meter::applied`].
///
/// A caller presents a state only with the prepared theory and the
/// question of the call that first filled it. The state names the terms
/// of that prepared theory, and another preparation of the same theory
/// issues other terms.
///
/// # Errors
///
/// Returns [`Halt::Stopped`] when the meter refuses a reservation;
/// [`Halt::Unsupported`] when a rule or a claim in force that the question
/// depends on has an argument that is neither a constant nor a rule
/// variable, or a rule whose body does not bind one of its variables, or
/// when any rule of the theory has an existential variable; and
/// [`Halt::Failed`] for a question of another theory and for a state that
/// was filled for other relations than those of the question. A call that
/// fails can leave the state part way through a step, so a caller does
/// not present that state again.
pub fn evaluate(
    theory: &PreparedTheory,
    question: &Query,
    premises: &[ScopeId],
    state: &mut Materialization,
    proofs: Proofs,
    meter: &mut dyn Meter,
) -> Result<Vec<Body>, Halt> {
    let mut reader = program::Reader::new(theory, meter);
    reader.meter.attribute(Charge::Reading);
    let goal = reader.goal(question)?;
    let program = reader.program(question.relation)?;
    let selected = complete(&program, premises, state, &mut reader)?;
    reader.meter.attribute(Charge::Evidence);
    let found = propose::propose(&program, state, &mut reader, &selected, &goal, proofs)?;
    reader.end();
    Ok(found)
}

/// Proposes the closure of the selected scopes for one relation: every row
/// that supports it.
///
/// The proposal holds a table for the relation and for every signed
/// relation its rules depend on, and one derivation that concludes every
/// row of those tables. The evaluation, its state, its charges and its
/// stops are those of [`evaluate`] for a question about the relation, and a
/// state passes from one function to the other. The proposal is held as
/// memory at [`Closure::memory`].
///
/// # Errors
///
/// Returns the [`Halt`] that [`evaluate`] returns, and
/// [`Halt::Failed`] for a relation of another theory.
pub fn saturate(
    theory: &PreparedTheory,
    relation: SymbolId,
    premises: &[ScopeId],
    state: &mut Materialization,
    meter: &mut dyn Meter,
) -> Result<Closure, Halt> {
    theory.terms().symbol_type(relation)?;
    let mut reader = program::Reader::new(theory, meter);
    reader.meter.attribute(Charge::Reading);
    let program = reader.program(relation)?;
    let selected = complete(&program, premises, state, &mut reader)?;
    reader.meter.attribute(Charge::Evidence);
    let closure = propose::closure(&program, state, &mut reader, &selected)?;
    reader.end();
    Ok(closure)
}

/// Takes a state to the least model of a program under the selected scopes,
/// and returns the selection.
fn complete(
    program: &program::Program<'_>,
    premises: &[ScopeId],
    state: &mut Materialization,
    reader: &mut program::Reader<'_, '_>,
) -> Result<BTreeSet<ScopeId>, Halt> {
    reader.meter.reserve(premises.len() as u64)?;
    let listed = gather_bytes::<ScopeId>(premises.len());
    let listed = listed.saturating_add(bytes_of::<Vec<rounds::Lowered>>(program.strata.len()));
    reader.memory.hold(listed, reader.meter)?;
    let selected: BTreeSet<ScopeId> = premises.iter().copied().collect();
    if state.is_empty() {
        let dictionary = reader.constants(program, Vec::new())?;
        state.begin(&program.nodes, &selected, dictionary, reader.meter)?;
        reader.meter.applied();
    } else if state.nodes == program.nodes {
        maintain::rebase(program, state, reader, &selected)?;
    } else {
        return Err(Halt::Failed(Mismatch::Foreign));
    }
    reader.meter.attribute(Charge::Reading);
    let mut lowered = Vec::with_capacity(program.strata.len());
    for stratum in &program.strata {
        lowered.push(rounds::lower(&stratum.plans, &state.dictionary, reader)?);
    }
    reader.meter.attribute(Charge::Search);
    rounds::run(program, &lowered, state, reader, &selected)?;
    Ok(selected)
}
