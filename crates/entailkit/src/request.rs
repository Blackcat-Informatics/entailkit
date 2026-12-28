// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A question put to a prepared theory.

use alloc::boxed::Box;
use core::fmt;

use entailkit_contract::{Contract, Envelopes, ResourceEnvelope, Selection};
use entailkit_core::{Digest, HandleError};
use entailkit_ir::{Query, QueryRef, ScopeId};
use thin_rust_error::StructuredError;

/// A question with the scope, contract and envelopes it is asked under.
#[derive(Debug, Clone)]
pub struct Request {
    /// The query asked. It is a query of the draft the theory was prepared
    /// from.
    pub question: QueryRef,
    /// The scope the question is asked in.
    pub scope: Box<str>,
    /// The contract an answer must hold under.
    pub contract: Selection,
    /// The resource, epistemic and value envelopes of the attempt.
    pub envelopes: Envelopes,
}

/// Why a request does not fit a prepared theory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RequestError {
    /// The question is not a query of the theory.
    Question(HandleError),
    /// The continuation was returned for another prepared theory or
    /// another question.
    Continuation,
    /// The continuation holds a chase over other scopes than the request
    /// selects. A chase is not maintained when the scopes change.
    ChasedSelection,
    /// The continuation is of a materialization under another profile.
    OtherProfile,
    /// The continuation is of a materialization of another graph. Two graphs
    /// with the same triples in another order are two graphs here.
    OtherGraph,
    /// A scope is named that the theory does not declare.
    UnknownScope {
        /// The name of the scope.
        scope: Box<str>,
    },
    /// The scope of the question is not among those the epistemic envelope
    /// lets the attempt read.
    ScopeNotSelected {
        /// The name of the scope.
        scope: Box<str>,
    },
    /// The request selects a contract other than the one the theory was
    /// prepared under.
    ContractMismatch {
        /// The identity of the contract the theory was prepared under.
        prepared: Digest,
        /// The identity of the contract the request selects.
        requested: Digest,
    },
    /// The theory is larger than a ceiling of the resource envelope.
    CeilingReached,
    /// The continuation was returned for a theory of another snapshot.
    StaleSnapshot {
        /// The snapshot of the theory of the investigation.
        expected: Digest,
        /// The snapshot the continuation was derived from.
        found: Digest,
    },
    /// The continuation was returned by an attempt that the investigation
    /// did not run, so its budget does not account for the work carried.
    Unaccounted,
    /// A scope is selected that is outside the scopes the investigation was
    /// opened with.
    OutsideInvestigation {
        /// The name of the scope.
        scope: Box<str>,
    },
    /// The step ceiling does not cover the admission of the investigation
    /// and a typed stop.
    Unfunded,
}

impl fmt::Display for RequestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Question(error) => write!(formatter, "the question is not a query: {error}"),
            Self::UnknownScope { scope } => {
                write!(formatter, "the theory declares no scope `{scope}`")
            }
            Self::ScopeNotSelected { scope } => write!(
                formatter,
                "the epistemic envelope does not select scope `{scope}`"
            ),
            Self::ContractMismatch {
                prepared,
                requested,
            } => write!(
                formatter,
                "contract {requested} is not the contract {prepared} of the theory"
            ),
            Self::CeilingReached => formatter.write_str("the theory exceeds a resource ceiling"),
            Self::Continuation => {
                formatter.write_str("the continuation is of another prepared theory or question")
            }
            Self::ChasedSelection => {
                formatter.write_str("the continuation is of a chase over other scopes")
            }
            Self::OtherProfile => formatter
                .write_str("the continuation is of a materialization under another profile"),
            Self::OtherGraph => {
                formatter.write_str("the continuation is of a materialization of another graph")
            }
            Self::StaleSnapshot { expected, found } => write!(
                formatter,
                "the continuation is of snapshot {found} and the theory has snapshot {expected}"
            ),
            Self::Unaccounted => {
                formatter.write_str("the continuation is of an attempt outside the investigation")
            }
            Self::OutsideInvestigation { scope } => write!(
                formatter,
                "scope `{scope}` is outside the permission of the investigation"
            ),
            Self::Unfunded => formatter
                .write_str("the step ceiling does not cover the admission and a typed stop"),
        }
    }
}

impl core::error::Error for RequestError {}

impl StructuredError for RequestError {
    thin_rust_error::error_visit! {
        Question(error) => "request-question" { "cause" => Cause(error) },
        Continuation => "request-continuation" {},
        ChasedSelection => "request-chased-selection" {},
        OtherProfile => "request-other-profile" {},
        OtherGraph => "request-other-graph" {},
        UnknownScope { scope } => "request-unknown-scope" {
            "scope" => Identifier(scope),
        },
        ScopeNotSelected { scope } => "request-scope-not-selected" {
            "scope" => Identifier(scope),
        },
        ContractMismatch { prepared, requested } => "request-contract-mismatch" {
            "prepared" => Bytes(prepared.as_bytes()),
            "requested" => Bytes(requested.as_bytes()),
        },
        CeilingReached => "request-ceiling-reached" {},
        StaleSnapshot { expected, found } => "request-stale-snapshot" {
            "expected" => Bytes(expected.as_bytes()),
            "found" => Bytes(found.as_bytes()),
        },
        Unaccounted => "request-unaccounted" {},
        OutsideInvestigation { scope } => "request-outside-investigation" {
            "scope" => Identifier(scope),
        },
        Unfunded => "request-unfunded" {},
    }
}

/// A request that passed admission.
///
/// An admitted request records what was checked: the question as the theory
/// holds it, the scopes, the resolved contract and the resource ceilings.
/// It is bound to the snapshot of the theory it was admitted against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmittedRequest {
    pub(crate) theory: Digest,
    pub(crate) scope: ScopeId,
    pub(crate) contract: Contract,
    pub(crate) asked: Asked,
}

/// What an attempt or a check reads of a request that passed admission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) question: Query,
    /// The scopes the request selects, in name order. The list is empty
    /// until its memory is held.
    pub(crate) premises: Box<[ScopeId]>,
    /// The identity of the contract.
    pub(crate) contract: Digest,
    pub(crate) resource: ResourceEnvelope,
}

impl AdmittedRequest {
    /// The snapshot identity of the theory the request was admitted
    /// against.
    #[must_use]
    pub const fn theory(&self) -> Digest {
        self.theory
    }

    /// The question as the theory holds it.
    #[must_use]
    pub const fn question(&self) -> &Query {
        &self.asked.question
    }

    /// The scope the question is asked in.
    #[must_use]
    pub const fn scope(&self) -> ScopeId {
        self.scope
    }

    /// The scopes whose asserted claims an attempt may use as premises, in
    /// name order.
    #[must_use]
    pub fn premises(&self) -> &[ScopeId] {
        &self.asked.premises
    }

    /// The contract an answer must hold under.
    #[must_use]
    pub const fn contract(&self) -> &Contract {
        &self.contract
    }

    /// The ceilings on the work of the attempt.
    #[must_use]
    pub const fn resource(&self) -> ResourceEnvelope {
        self.asked.resource
    }
}
