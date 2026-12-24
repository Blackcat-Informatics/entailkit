// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The result of an investigation.

use core::fmt;

use entailkit_contract::ResourceEnvelope;
use entailkit_core::Digest;
use entailkit_evidence::{
    Completeness, Evaluation, Evidence, Information, Mismatch, Preservation, Stop, Work,
};
use entailkit_kernel::Refusal;

use crate::rejection::Rejection;

/// Whether a request was admitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// The request fits the theory and the grant.
    Valid,
    /// The request was refused, with the diagnostics of its faults.
    Invalid(Rejection),
}

/// The identities and the work of one attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attempt {
    /// The snapshot identity of the theory.
    pub snapshot: Digest,
    /// The identity of the contract.
    pub contract: Digest,
    /// The content identity of the atom asked about.
    pub question: Digest,
    /// The ceilings the request set.
    pub budget: ResourceEnvelope,
    /// The work the attempt consumed, in evaluation and in checking.
    pub work: Work,
    /// The procedure that searched for evidence.
    pub strategy: &'static str,
    /// The engine that ran the attempt.
    pub engine: &'static str,
}

/// The content identity of each piece of evidence of a report.
///
/// An identity is present exactly when its piece of evidence is, and it is
/// the [`Evidence::identity`] of that piece. Two attempts on theories with
/// one snapshot that return the same evidence return equal identities,
/// whatever the order in which each theory was declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Identities {
    /// The identity of the proof.
    pub proof: Option<Digest>,
    /// The identity of the counterproof.
    pub counterproof: Option<Digest>,
    /// The identity of the countermodel.
    pub countermodel: Option<Digest>,
}

/// The result of one investigation.
///
/// The five fields `input`, `evaluation`, `completeness`, `preservation`
/// and `information` are independent. A piece of evidence is present only
/// when the checker accepted it in this attempt, and `information` is read
/// from the judgments of the checker alone. A report is a value a host
/// reads: holding one proves nothing, and
/// [`Engine::verify`](crate::Engine::verify) checks its evidence again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// Whether the request was admitted.
    pub input: Input,
    /// How the attempt ended.
    pub evaluation: Evaluation,
    /// Whether the answer covers its fragment.
    pub completeness: Completeness,
    /// How a judgment about the evaluated form transfers to the theory.
    pub preservation: Preservation,
    /// What the checked evidence establishes about the question.
    pub information: Information,
    /// The identities and the work of the attempt, or `None` when no
    /// attempt ran.
    pub attempt: Option<Attempt>,
    /// A derivation of the question.
    pub proof: Option<Evidence>,
    /// A derivation of the opposite of the question.
    pub counterproof: Option<Evidence>,
    /// An interpretation in which the selected premises and the rules hold
    /// and the question does not hold with some sign. It shows that the
    /// question does not follow with that sign. It does not show that the
    /// opposite follows.
    pub countermodel: Option<Evidence>,
    /// The content identity of each piece of evidence.
    pub identities: Identities,
}

impl Report {
    /// The report of a request that was not admitted.
    pub(crate) fn invalid(rejection: Rejection) -> Self {
        Self {
            input: Input::Invalid(rejection),
            evaluation: Evaluation::Inapplicable,
            completeness: Completeness::Unknown,
            preservation: Preservation::Inapplicable,
            information: Information::NotEvaluated,
            attempt: None,
            proof: None,
            counterproof: None,
            countermodel: None,
            identities: Identities::default(),
        }
    }
}

/// Why evidence was not verified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unverified {
    /// The request was refused, so nothing was checked.
    Input(Rejection),
    /// The evidence fails an obligation.
    Mismatch(Mismatch),
    /// The check stopped at the step ceiling of the request. The evidence
    /// is neither accepted nor refuted.
    Stopped(Stop),
}

impl fmt::Display for Unverified {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Input(rejection) => rejection.fmt(formatter),
            Self::Mismatch(mismatch) => mismatch.fmt(formatter),
            Self::Stopped(stop) => stop.fmt(formatter),
        }
    }
}

impl core::error::Error for Unverified {}

impl From<Refusal> for Unverified {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Mismatch(mismatch) => Self::Mismatch(mismatch),
            Refusal::Stopped(stop) => Self::Stopped(stop),
        }
    }
}
