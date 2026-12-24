// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! `EntailKit` is a logic engine for fourth-order entailment that subsumes
//! Datalog and Prolog.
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
//! of the first obligation that fails. Both cover signed rules without
//! recursion whose atoms apply a relation to constants and rule variables.
//!
//! [`Engine::discover`] lists the operations and semantic alternatives
//! with the status of each.
//!
//! The package compiles for the native target and for
//! `wasm32-unknown-unknown` and depends on no package outside this
//! workspace.

#![no_std]

extern crate alloc;

mod engine;
mod evaluate;
mod rejection;
mod report;
mod request;
#[cfg(test)]
mod tests;

pub use engine::Engine;
pub use rejection::{Cause, Rejection};
pub use report::{Attempt, Input, Report, Unverified};
pub use request::{AdmittedRequest, Request, RequestError};

pub use entailkit_contract::{
    Assurance, Capabilities, Change, ClosureKey, Consequence, ConstraintKind, Context, Contract,
    ContractError, Descriptor, Envelopes, EpistemicEnvelope, Equality, Evolution, Facet, Grading,
    HardConstraint, HostGrant, Incompatibility, Models, Negation, Operation, ResourceEnvelope,
    ScopeGrant, Selection, Status, Structure, Syntax, Truth, ValueEnvelope,
};
pub use entailkit_core::{
    Bound, Diagnostic, Digest, Generation, Handle, HandleError, Kind, Segment, SourcePath,
    SourceRef,
};
pub use entailkit_evidence::{
    Body, Completeness, Derivation, Evaluation, Evidence, Information, Interpretation, Mismatch,
    Preservation, Step, Stop, Table, Unsupported, Work,
};
pub use entailkit_ir::{
    Claim, Force, Fragment, Literal, Occurrence, OccurrenceId, Operand, Port, PreparedTheory,
    Query, QueryRef, Rule, ScopeId, ScopeRef, Sign, SignedAtom, Site, SortRef, SymbolRef, TermRef,
    TheoryDraft, TheoryError, TypeRef, VariableRef,
};
pub use entailkit_kernel::{Finding, Judgment};
pub use entailkit_session::Cancellation;
pub use entailkit_terms::{
    MAX_ORDER, SortId, SymbolId, Term, TermError, TermId, TermStore, Type, TypeId, VariableId,
};
