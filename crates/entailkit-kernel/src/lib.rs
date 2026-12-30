// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The independent checker of evidence.
//!
//! [`check`] reads a prepared theory, a question, the scopes a request
//! selects and one piece of [`Evidence`]. It reconstructs what the evidence
//! establishes and returns a [`Judgment`], or the [`Refusal`] that names
//! the first obligation that fails. A judgment has no other constructor.
//!
//! [`check_closure`] reads a [`Closure`]: the rows of some relations with
//! one derivation for all of them. It returns [`Closed`] when the rows are
//! exactly what follows.
//!
//! [`check_chase`] reads a [`Chase`] that is about no question and returns
//! [`Closed`] when its rows are a model that sound firings reach.
//!
//! [`check_termination`] reads a
//! [`TerminationCertificate`](entailkit_evidence::TerminationCertificate)
//! and returns [`Terminating`] when a chase of the rules of the theory ends.
//! It compares the ranks the certificate states, looks up the positions it
//! lists and replays the derivations it holds. It computes none of them.
//!
//! [`check_sentence`] reads a [`Strategy`](entailkit_evidence::Strategy) and
//! returns the [`Valuation`] of a closed first-order sentence in a finite
//! structure. It plays the strategy against every move of the other side.
//!
//! The checker searches for nothing. It checks a derivation in one pass
//! over its steps, and an interpretation in one pass over its tables and
//! over the claims and the rules of the theory. It checks an explanation as
//! a derivation first and then its least height, in one pass over its
//! levels, over the claims and over each way a rule body holds in the
//! levels. It covers atoms whose
//! arguments are constants or rule variables, reserves every step on the
//! caller's [`Meter`] before it takes it, and reaches no host service. The
//! check of a chase covers existential rules. It checks the termination
//! certificate, passes once over the witnesses, the steps and the rows, and
//! tests the head of each rule for each way its body holds in the rows.
//! Every other check of evidence about a theory that holds an existential
//! rule is refused as unsupported.

#![no_std]

extern crate alloc;

mod block;
mod chase;
mod closure;
mod derivation;
mod finite;
mod height;
mod interpretation;
mod joint;
mod judgment;
mod summary;
mod superweak;
mod termination;

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::vec::Vec;
use core::fmt;

use entailkit_core::{Digest, Quantity, Scratch, bytes_of, count, gather_bytes};
use entailkit_evidence::{
    Body, Charge, Chase, ChaseFault, Closure, Evidence, Meter, Mismatch, Stop, Uncertain,
    Unsupported,
};
use entailkit_ir::{Operand, PreparedTheory, Query, Rule, ScopeId, Sign, SignedAtom};
use entailkit_terms::{SymbolId, Term, TermError, TermId};
use thin_rust_error::StructuredError;

pub use closure::Closed;
pub use finite::{Binding, Unsettled, Valuation, check_sentence};
pub use judgment::{Finding, Judgment};
pub use termination::{Terminating, check_termination};

/// The admitted inputs a check reads.
#[derive(Debug, Clone, Copy)]
pub struct Inputs<'a> {
    /// The theory.
    pub theory: &'a PreparedTheory,
    /// The question, as the theory holds it.
    pub question: Query,
    /// The scopes whose asserted claims are premises.
    pub premises: &'a [ScopeId],
}

/// Why a check returned no judgment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The evidence fails an obligation.
    Mismatch(Mismatch),
    /// The check stopped before it finished. The evidence is neither
    /// accepted nor refuted.
    Stopped(Stop),
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mismatch(mismatch) => mismatch.fmt(formatter),
            Self::Stopped(stop) => stop.fmt(formatter),
        }
    }
}

impl core::error::Error for Refusal {}

impl StructuredError for Refusal {
    thin_rust_error::error_visit! {
        Mismatch(mismatch) => "refusal-mismatch" { "cause" => Cause(mismatch) },
        Stopped(stop) => "refusal-stopped" { "cause" => Cause(stop) },
    }
}

impl From<Mismatch> for Refusal {
    fn from(mismatch: Mismatch) -> Self {
        Self::Mismatch(mismatch)
    }
}

impl From<Uncertain> for Refusal {
    fn from(fault: Uncertain) -> Self {
        Self::Mismatch(fault.into())
    }
}

impl From<ChaseFault> for Refusal {
    fn from(fault: ChaseFault) -> Self {
        Self::Mismatch(fault.into())
    }
}

impl From<Stop> for Refusal {
    fn from(stop: Stop) -> Self {
        Self::Stopped(stop)
    }
}

impl From<TermError> for Refusal {
    /// A theory reads its own terms and symbols without error, so an error
    /// is a term or a symbol that another instance issued.
    fn from(_error: TermError) -> Self {
        Self::Mismatch(Mismatch::Foreign)
    }
}

/// Checks one piece of evidence against the admitted inputs.
///
/// Every reservation of the check is attributed to [`Charge::Checking`].
/// The judgment is held as memory at [`Judgment::memory`].
///
/// # Errors
///
/// Returns [`Refusal::Mismatch`] with the first obligation the evidence
/// fails, and [`Refusal::Stopped`] when the meter refuses a reservation.
pub fn check(
    inputs: &Inputs<'_>,
    evidence: &Evidence,
    meter: &mut dyn Meter,
) -> Result<Judgment, Refusal> {
    let question = &inputs.question;
    let open = match &evidence.body {
        Body::Chase(_) => Reader::about,
        _ => Reader::open,
    };
    let mut reader = open(inputs.theory, inputs.premises, evidence.snapshot, meter)?;
    let (finding, height) = match &evidence.body {
        Body::Derivation(derivation) => {
            (derivation::check(&mut reader, question, derivation)?, None)
        }
        Body::Explanation(explanation) => {
            let finding = derivation::check(&mut reader, question, &explanation.derivation)?;
            let height = match finding {
                Finding::Holds(sign) => {
                    Some(height::check(&mut reader, question, sign, explanation)?)
                }
                Finding::Fails { .. } | Finding::Decided { .. } => None,
            };
            (finding, height)
        }
        Body::Interpretation(interpretation) => {
            let finding = interpretation::check(&mut reader, question, interpretation)?;
            (finding, None)
        }
        Body::Chase(chase) => (chase::check(&mut reader, question, chase)?, None),
    };
    drop(reader);
    let scopes = copied(inputs.premises, meter)?;
    Ok(Judgment::new(inputs, scopes, finding, height))
}

/// Checks that a closure holds exactly the rows of a relation that follow
/// from the selected premises, and the same for every other relation it has
/// a table for.
///
/// The check has two parts and calls no search. The tables satisfy the
/// premises and the rules, so no row that follows is missing. Every row is
/// the conclusion of a step of the derivation, so no row is held that does
/// not follow, and no row is listed twice. The first part takes the steps
/// of the check of an interpretation and the second those of the check of a
/// derivation, with one step more for each conclusion, for each row and for
/// each of their terms. Every reservation is attributed to
/// [`Charge::Checking`]. The statement is held as memory at
/// [`Closed::memory`].
///
/// # Errors
///
/// Returns [`Refusal::Mismatch`] with the first obligation the closure
/// fails: [`Mismatch::Asserted`] or [`Mismatch::Law`] for a missing row,
/// [`Mismatch::Uncovered`] for a relation with no table,
/// [`Mismatch::Unfounded`] for a row that no step concludes,
/// [`Mismatch::Repeated`] for a row listed twice, and the mismatch of the
/// first step that does not hold. Returns
/// [`Refusal::Stopped`] when the meter refuses a reservation.
pub fn check_closure(
    theory: &PreparedTheory,
    relation: SymbolId,
    premises: &[ScopeId],
    closure: &Closure,
    meter: &mut dyn Meter,
) -> Result<Closed, Refusal> {
    let mut reader = Reader::open(theory, premises, closure.snapshot, meter)?;
    closure::check(&mut reader, relation, closure)?;
    drop(reader);
    Closed::new(theory, relation, premises, meter)
}

/// Checks a chase that is asked nothing, for the rows of a relation.
///
/// The obligations are those of [`check`] for the evidence of a chase, less
/// those about a question: the termination certificate holds and names the
/// theory and the selected scopes, every row is the conclusion of one step,
/// each firing creates the witnesses of its own rule, variables and
/// frontier, and the rows are closed under every rule. A row that is missing,
/// a row that no step concludes and a trigger that did not fire are refused.
/// Every other relation of the theory is closed with it, and one with no
/// table has no row. Every reservation is attributed to
/// [`Charge::Checking`]. The statement is held as memory at
/// [`Closed::memory`].
///
/// # Errors
///
/// Returns [`Refusal::Mismatch`] with the first obligation the chase fails,
/// [`ChaseFault::Question`] for one that names a question included, and
/// [`Refusal::Stopped`] when the meter refuses a reservation.
pub fn check_chase(
    theory: &PreparedTheory,
    relation: SymbolId,
    premises: &[ScopeId],
    chase: &Chase,
    meter: &mut dyn Meter,
) -> Result<Closed, Refusal> {
    let mut reader = Reader::read(theory, premises, meter)?;
    chase::closed(&mut reader, None, chase)?;
    drop(reader);
    Closed::new(theory, relation, premises, meter)
}

/// Copies the selected scopes for what a check states, once the copy is
/// held.
fn copied(premises: &[ScopeId], meter: &mut dyn Meter) -> Result<Box<[ScopeId]>, Stop> {
    meter.hold(Quantity::Memory, bytes_of::<ScopeId>(premises.len()))?;
    Ok(premises.into())
}

/// The refusal of a theory for its existential rule at a position.
fn existential(rule: u32) -> Refusal {
    Mismatch::Unsupported(Unsupported::Existential { rule }).into()
}

/// The head of the rule at a position, which every check of a rule reads.
fn head<'r>(
    theory: &PreparedTheory,
    rule: &'r Rule,
    position: u32,
) -> Result<&'r SignedAtom, Refusal> {
    theory
        .definite_head(rule)
        .ok_or_else(|| existential(position))
}

/// A ground literal the checker reconstructed.
#[derive(Debug, PartialEq, Eq)]
struct Ground {
    sign: Sign,
    relation: SymbolId,
    arguments: Box<[TermId]>,
}

/// The theory, the selected scopes and the meter of one check.
///
/// The check holds the memory of everything it builds, from the sizes of the
/// theory and of the evidence it is given. A function of a check returns a
/// value whose memory is held.
struct Reader<'a> {
    theory: &'a PreparedTheory,
    scopes: BTreeSet<ScopeId>,
    meter: &'a mut dyn Meter,
    memory: Scratch,
}

impl Drop for Reader<'_> {
    fn drop(&mut self) {
        // A sibling can reserve these bytes as soon as they are released.
        drop(core::mem::take(&mut self.scopes));
        self.rewind(0);
    }
}

impl<'a> Reader<'a> {
    /// Opens a theory with no existential rule for the check of a proposal
    /// about `snapshot`.
    fn open(
        theory: &'a PreparedTheory,
        premises: &[ScopeId],
        snapshot: Digest,
        meter: &'a mut dyn Meter,
    ) -> Result<Self, Refusal> {
        let reader = Self::about(theory, premises, snapshot, meter)?;
        match theory.existential_rule() {
            Some(rule) => Err(existential(rule)),
            None => Ok(reader),
        }
    }

    /// Opens any theory for the check of a proposal about `snapshot`.
    fn about(
        theory: &'a PreparedTheory,
        premises: &[ScopeId],
        snapshot: Digest,
        meter: &'a mut dyn Meter,
    ) -> Result<Self, Refusal> {
        let (expected, found) = (theory.snapshot(), snapshot);
        if found != expected {
            return Err(Mismatch::Snapshot { expected, found }.into());
        }
        Self::read(theory, premises, meter)
    }

    /// Reads the selected scopes.
    fn read(
        theory: &'a PreparedTheory,
        premises: &[ScopeId],
        meter: &'a mut dyn Meter,
    ) -> Result<Self, Refusal> {
        meter.attribute(Charge::Checking);
        meter.reserve(premises.len() as u64)?;
        let mut memory = Scratch::default();
        memory.hold(gather_bytes::<ScopeId>(premises.len()), meter)?;
        Ok(Self {
            theory,
            scopes: premises.iter().copied().collect(),
            meter,
            memory,
        })
    }
}

impl Reader<'_> {
    /// Holds the memory of something the check builds.
    fn hold(&mut self, bytes: u64) -> Result<(), Stop> {
        self.memory.hold(bytes, self.meter)
    }

    /// Makes room in a list and holds it.
    fn grow<T>(&mut self, list: &mut Vec<T>) -> Result<(), Stop> {
        self.memory.grow(list, 1, self.meter)
    }

    /// The memory held so far, for a later [`Reader::rewind`].
    const fn mark(&self) -> u64 {
        self.memory.held()
    }

    /// Gives back everything held since a mark, when the values it is of
    /// are dropped.
    fn rewind(&mut self, mark: u64) {
        self.memory.rewind(mark, self.meter);
    }

    /// Reads the arguments of an atom that belongs to a declaration with
    /// `width` variables.
    fn pattern(&mut self, atom: &SignedAtom, width: u32) -> Result<Vec<Operand>, Refusal> {
        let arguments = self.theory.arguments(atom.term)?;
        self.meter.reserve(arguments.len() as u64)?;
        self.hold(bytes_of::<Operand>(arguments.len()))?;
        let mut operands = Vec::with_capacity(arguments.len());
        for (position, &argument) in (0_u32..).zip(arguments) {
            let Some(operand) = self.theory.operand(argument, width)? else {
                let atom = atom.occurrence;
                return Err(Mismatch::Unsupported(Unsupported::Operand { atom, position }).into());
            };
            operands.push(operand);
        }
        Ok(operands)
    }

    /// Reads the arguments of an atom of the head of a rule with `width`
    /// variables. An argument that builds a triple term is read as a variable
    /// after those of the rule and of `built`, and its parts are added there.
    fn head(
        &mut self,
        atom: &SignedAtom,
        width: u32,
        built: &mut Vec<[Operand; 3]>,
    ) -> Result<Vec<Operand>, Refusal> {
        let arguments = self.theory.arguments(atom.term)?;
        self.meter.reserve(arguments.len() as u64)?;
        self.hold(bytes_of::<Operand>(arguments.len()))?;
        let mut operands = Vec::with_capacity(arguments.len());
        for (position, &argument) in (0_u32..).zip(arguments) {
            if let Some(parts) = self.theory.construction(argument, width)? {
                operands.push(Operand::Variable(width.saturating_add(count(built.len()))));
                self.grow(built)?;
                built.push(parts);
                continue;
            }
            let operand = self.theory.operand(argument, width)?;
            let atom = atom.occurrence;
            let part = Unsupported::Operand { atom, position };
            operands.push(operand.ok_or(Mismatch::Unsupported(part))?);
        }
        Ok(operands)
    }

    /// Reconstructs an atom of the theory under a substitution that gives
    /// one term for each variable of its declaration.
    fn instance(&mut self, atom: &SignedAtom, substitution: &[TermId]) -> Result<Ground, Refusal> {
        let mark = self.mark();
        let operands = self.pattern(atom, count(substitution.len()))?;
        let boxed = bytes_of::<TermId>(operands.len());
        self.hold(boxed)?;
        let mut arguments = Vec::with_capacity(operands.len());
        for (position, operand) in (0_u32..).zip(operands) {
            let value = match operand {
                Operand::Constant(term) => Some(term),
                Operand::Variable(variable) => usize::try_from(variable)
                    .ok()
                    .and_then(|at| substitution.get(at))
                    .copied(),
            };
            let Some(value) = value else {
                let atom = atom.occurrence;
                return Err(Mismatch::Unsupported(Unsupported::Operand { atom, position }).into());
            };
            arguments.push(value);
        }
        // The operands are dropped and the arguments stay.
        self.rewind(mark.saturating_add(boxed));
        Ok(Ground {
            sign: atom.sign,
            relation: atom.relation,
            arguments: arguments.into(),
        })
    }

    /// The arguments of the question, which must be an atom of the relation
    /// it names. A judgment is then about the atom the question holds.
    fn goal(&mut self, question: &Query) -> Result<Box<[TermId]>, Refusal> {
        let terms = self.theory.terms();
        let head = match terms.term(question.goal)? {
            Term::App { head, .. } => terms.term(*head)?,
            atom => atom,
        };
        if *head != Term::Const(question.relation) {
            return Err(Mismatch::Question.into());
        }
        let atom = SignedAtom {
            sign: Sign::Positive,
            term: question.goal,
            relation: question.relation,
            occurrence: question.occurrence,
        };
        Ok(self.instance(&atom, &[])?.arguments)
    }
}
