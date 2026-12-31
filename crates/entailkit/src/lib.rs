// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! `EntailKit` is a logic engine. Its goal is fourth-order entailment
//! that subsumes Datalog and Prolog. Standard and Henkin semantics are
//! separate planned interpretations.
//!
//! An [`Engine`] is bound to the [`HostGrant`] its host sets.
//! [`Engine::prepare`] checks a [`TheoryDraft`] under a [`Selection`] and
//! returns an immutable [`PreparedTheory`] with a snapshot identity.
//! [`Engine::admit`] checks a [`Request`] against a prepared theory and the
//! grant. Each returns a [`Rejection`] that names the kind, source path,
//! relevant bound and cause of each fault it reports.
//!
//! [`Engine::investigate`] answers the question of a request with a
//! [`Report`]: a derivation when the question or its opposite follows, an
//! interpretation when it does not follow, or a stop at the step ceiling or
//! on a [`Cancellation`]. Every piece of [`Evidence`] in a report was
//! accepted by the independent checker, and [`Engine::verify`] checks a
//! piece of evidence again and returns a [`Judgment`] or the [`Mismatch`]
//! of the first obligation that fails. Both cover signed rules, recursive
//! rule sets included, whose atoms apply a relation to constants and rule
//! variables.
//!
//! A theory with an existential rule is answered by a restricted chase of
//! the whole theory. The attempt runs only with a
//! [`TerminationCertificate`] that the checker accepted, under one
//! [`Criterion`] of five, and refuses other theories as [`Unsupported::Uncertified`].
//! Its evidence is a [`Chase`]: every row with the steps that conclude it,
//! in which each [`Witness`] is a value of its own kind and no term. No
//! explanation covers a chase.
//!
//! The report of an attempt that ran to its end or stopped holds a
//! [`Continuation`]. [`Engine::resume`] continues a stopped attempt from
//! it under a higher ceiling, and maintains a completed one when the
//! request selects other scopes. A chase is resumed over the scopes it began
//! with and is not maintained.
//!
//! [`Engine::explain`] answers as either of them does with an
//! [`Explanation`] in place of each derivation: a derivation of least
//! height that the checker accepts only when the levels it carries exclude
//! every lower one. [`Judgment::height`] states the height. The answer does
//! not depend on the attempts before it.
//!
//! An [`Investigation`] governs several attempts on one question under one
//! step ceiling. It leases steps to each [`Branch`] before the attempt
//! runs, charges admission, delivery and stops beside the work of the
//! attempt, and keeps a [`Receipt`] of each attempt. An [`Outcome`] holds
//! the evidence that was checked before a stop and the [`Obligations`]
//! that are still open.
//!
//! A report names each piece of its evidence by a content identity, in its
//! [`Identities`]. The search reads a theory in the order of its content,
//! so the same declarations stated in two orders give a completed attempt
//! the same evidence under the same identities. An attempt that stops
//! decides nothing in either order, and the work it reports can differ.
//!
//! [`Engine::materialize`] returns the RDF projection of the checked closure
//! under a [`Regime`], with a [`MaterializationReport`] that
//! states the rules that ran, the count of each and what the output leaves
//! out. [`Engine::verify_closure`] checks its [`Certificate`] again, and
//! [`Engine::resume_materialization`] continues a run that stopped. The
//! [`entailment`] module holds the regimes and the terms of a graph.
//! [`Engine::materialize_rif`] closes a graph under the
//! [`RifRules`](entailment::RifRules) of a caller in the same way.
//!
//! [`Engine::read_structure`] admits a finite structure with closed
//! first-order sentences, and [`Engine::evaluate_sentences`] returns the
//! truth value of each with the strategy that shows it.
//! [`Engine::verify_sentence`] checks a strategy again. The [`finite`]
//! module holds their types.
//!
//! [`Engine::discover`] lists the operations and semantic alternatives
//! with the status of each.
//!
//! The package compiles for the native target and for
//! `wasm32-unknown-unknown`. Beside this workspace it takes only first-party
//! foundation packages of `thin-rust`, from crates.io. Each of its errors
//! reports a stable code and typed fields through `StructuredError` of
//! `thin-rust-error`.

#![no_std]

extern crate alloc;

mod engine;
pub mod finite;
mod held;
mod investigation;
mod materialize;
mod partial;
mod rejection;
mod report;
mod request;
#[cfg(test)]
mod tests;

pub use engine::Engine;
pub use investigation::{
    Branch, Denial, Investigation, Measure, Outcome, Receipt, Refused, Statement,
};
pub use materialize::{
    Certificate, Grounds, MaterializationContinuation, MaterializationReport, Materialized, Regime,
    RifContinuation, RifMaterialized, RifReport, Run, Unfinished,
};
pub use partial::{PartialFacts, StratumStatus};
pub use rejection::{Cause, Rejection};
pub use report::{
    Attempt, Checked, Continuation, Identities, Input, Obligations, Report, Side, Unverified,
};
pub use request::{AdmittedRequest, Request, RequestError};

pub use entailkit_chase::Firing;
pub use entailkit_contract::{
    Assurance, Capabilities, Change, ClosureKey, Consequence, ConstraintKind, Context, Contract,
    ContractError, Descriptor, Envelopes, EpistemicEnvelope, Equality, Evolution, Facet, Grading,
    HardConstraint, HostGrant, Incompatibility, Models, Negation, Operation, ResourceEnvelope,
    ScopeGrant, Selection, Status, Structure, Syntax, Truth, ValueEnvelope,
};
pub use entailkit_core::{
    Amounts, Bound, Diagnostic, Digest, Generation, Handle, HandleError, Kind, Quantity, Segment,
    SourcePath, SourceRef,
};
pub use entailkit_datalog::{Fact, FactRecord, Origin as FactOrigin};
/// The entailment regimes and the RDF 1.2 terms that a materialization
/// reads and returns.
pub mod entailment {
    pub use entailkit_entailment::{
        Boundary, Built, Clash, Datatype, Direction, Fired, Frame, GraphFault, Literal, Matched,
        Profile, RifFault, RifRule, RifRules, RifTerm, Rule, SPECIFICATION, Tally, Term, Triple,
        Triples, Withheld,
    };
}
pub use entailkit_evidence::{
    Argument, Block, BlockStep, Body, Charge, Chase, ChaseFault, ChaseRow, ChaseStep, ChaseTable,
    Closure, Completeness, Criterion, Derivation, Evaluation, Evidence, Explanation, HeadPlace,
    Information, Interpretation, Mismatch, Placeholder, Position, Preservation, Rank, Reach,
    Refusals, SCHEDULE, Spend, Step, Stop, Summarized, SummaryTable, SummaryValue, Support, Table,
    TerminationCertificate, Trace, Uncertain, Unsupported, Value, Witness, Work,
};
pub use entailkit_ir::{
    Claim, ConstructionFault, Force, Fragment, Literal, Occurrence, OccurrenceId, Operand, Port,
    Premise, PreparedTheory, Query, QueryRef, Rule, ScopeId, ScopeRef, Sign, SignedAtom, Site,
    SortRef, SymbolRef, TermRef, TheoryDraft, TheoryError, TypeRef, VariableRef,
};
pub use entailkit_kernel::{Closed, Finding, Judgment};
pub use entailkit_session::{Balance, Cancellation};
pub use entailkit_terms::{
    MAX_ORDER, SortId, SymbolId, Term, TermError, TermId, TermStore, Type, TypeId, VariableId,
};
