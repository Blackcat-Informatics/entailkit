// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The result of an investigation.

use core::fmt;

use entailkit_contract::ResourceEnvelope;
use entailkit_core::{Amounts, Digest, Generation, Quantity};
use entailkit_evidence::{
    Completeness, Evaluation, Evidence, Information, Mismatch, Preservation, Refusals, Spend, Stop,
    Work,
};
use entailkit_kernel::{Judgment, Refusal};
use entailkit_session::Carried;
use thin_rust_error::StructuredError;

use crate::held::Held;
use crate::investigation::Origin;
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
    /// The work consumed, in evaluation and in checking, by this attempt
    /// and by the attempts it continues.
    pub work: Work,
    /// The part of `work` that the attempts this one continues consumed.
    /// It is zero for an attempt that continues none.
    pub carried: Work,
    /// The steps this attempt took, by charge. Its [`Spend::work`] is
    /// `work` less `carried`. An attempt of an
    /// [`Investigation`](crate::Investigation) also pays for its admission
    /// and its delivery, and no other attempt does.
    pub spend: Spend,
    /// The most of each quantity that this attempt held at one time. The
    /// joins include those of the attempts it continues.
    pub peak: Amounts,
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
    /// The identity of the closure.
    pub closure: Option<Digest>,
}

/// What a later attempt continues from: the facts an attempt derived for
/// one question of one prepared theory, and the work consumed so far.
///
/// [`Engine::resume`](crate::Engine::resume) takes a continuation with a
/// request for the same question and with the prepared theory whose
/// attempt returned it. The facts name the terms of that prepared theory,
/// so a continuation does not pass to another preparation of the same
/// theory, which has the same snapshot. For a theory with an existential
/// rule the facts are the passes of a chase over the selected scopes, held
/// with the certificate that it ends. A continuation is a value of one
/// process and has no stored form. Holding one proves nothing: a resumed
/// attempt checks every piece of evidence it reports.
#[derive(Debug, PartialEq, Eq)]
pub struct Continuation {
    /// The store that issued the terms the facts name.
    pub(crate) preparation: Generation,
    pub(crate) snapshot: Digest,
    pub(crate) program: Digest,
    pub(crate) question: Digest,
    pub(crate) work: Work,
    /// The candidate rows compared so far.
    pub(crate) joins: u64,
    pub(crate) state: Held,
    /// The attempt of an investigation that returned it, or `None` when no
    /// investigation accounts for its work.
    pub(crate) origin: Option<Origin>,
}

impl Continuation {
    /// Copies the continuation. An investigation holds the memory for
    /// both copies until each is dropped or resumed. A continuation from
    /// a direct engine call belongs to the host and has no shared budget.
    ///
    /// # Errors
    ///
    /// Returns [`Stop::BudgetExhausted`] before copying any facts when
    /// the investigation cannot hold the additional memory.
    pub fn try_clone(&self) -> Result<Self, Stop> {
        // Charge the copy before its first allocation. The origin drops
        // last so the charge also covers the release of every buffer.
        let origin = self.origin.as_ref().map(Origin::try_clone).transpose()?;
        Ok(Self {
            preparation: self.preparation,
            snapshot: self.snapshot,
            program: self.program,
            question: self.question,
            work: self.work,
            joins: self.joins,
            state: self.state.clone(),
            origin,
        })
    }
}

impl StructuredError for Continuation {
    thin_rust_error::error_visit! {
        @record self { preparation, snapshot, program, question, work, joins, state, origin } => "continuation" {
            "snapshot" => Bytes(self.snapshot.as_bytes()),
            "question" => Bytes(self.question.as_bytes()),
            "steps" => Unsigned(u128::from(self.work.steps)),
        }
    }
}

impl Continuation {
    /// What an attempt that continues from here takes over.
    pub(crate) fn carried(&self) -> Carried {
        Carried {
            work: self.work,
            held: self.state.amounts().with(Quantity::Joins, self.joins),
        }
    }

    /// The memory of the facts held.
    pub(crate) fn memory(&self) -> u64 {
        self.state.memory()
    }

    /// The snapshot identity of the theory the facts were derived from.
    #[must_use]
    pub const fn snapshot(&self) -> Digest {
        self.snapshot
    }

    /// The content identity of the atom asked about.
    #[must_use]
    pub const fn question(&self) -> Digest {
        self.question
    }

    /// The work consumed so far. A resumed attempt starts its account
    /// from it.
    #[must_use]
    pub const fn work(&self) -> Work {
        self.work
    }
}

/// One piece of evidence that the checker accepted, with the contract it
/// was accepted under.
///
/// The judgment names the theory, the question and the selected scopes. A
/// stop, a later attempt and another selection of scopes change none of
/// these, so the evidence holds under them and under nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    /// The evidence.
    pub evidence: Evidence,
    /// The content identity of the evidence.
    pub identity: Digest,
    /// What the checker established from it.
    pub judgment: Judgment,
    /// The identity of the contract.
    pub contract: Digest,
}

/// What checked evidence establishes about one side of a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The side follows.
    Holds,
    /// The side does not follow.
    Fails,
    /// No checked evidence decides the side. The obligation is missing: the
    /// side neither follows nor fails to follow on this record.
    Open,
}

impl Side {
    /// What the judgment of a side leaves of it.
    const fn of(decided: Option<bool>) -> Self {
        match decided {
            Some(true) => Self::Holds,
            Some(false) => Self::Fails,
            None => Self::Open,
        }
    }
}

/// The two obligations of a question, each with what discharged it.
///
/// Only a judgment of the checker moves a side from [`Side::Open`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Obligations {
    /// Whether the question follows.
    pub support: Side,
    /// Whether the opposite of the question follows.
    pub opposition: Side,
}

impl Obligations {
    /// Neither obligation is discharged.
    pub(crate) const OPEN: Self = Self {
        support: Side::Open,
        opposition: Side::Open,
    };

    /// The obligations after these judgments.
    pub(crate) fn after<'a>(judgments: impl Iterator<Item = &'a Judgment> + Clone) -> Self {
        let mut supported = judgments.clone().filter_map(Judgment::supported);
        let mut opposed = judgments.filter_map(Judgment::opposed);
        Self {
            support: Side::of(supported.next()),
            opposition: Side::of(opposed.next()),
        }
    }
}

/// The result of one investigation.
///
/// The five fields `input`, `evaluation`, `completeness`, `preservation`
/// and `information` are independent. A piece of evidence is present only
/// when the checker accepted it in this attempt, and `information` is read
/// from the judgments of the checker alone. A report is a value a host
/// reads: holding one proves nothing, and
/// [`Engine::verify`](crate::Engine::verify) checks its evidence again.
#[derive(Debug, PartialEq, Eq)]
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
    /// The termination criteria that refused the rules in the last analysis,
    /// each with the rule it was found to fail at. A certified, a refused
    /// and a stopped analysis state them, and leave out the criterion in
    /// progress at a stop. An attempt that continues a certified chase runs
    /// no analysis and states those of the analysis that certified it. An
    /// attempt that begins the analysis again states only its own. It is
    /// empty for rules that create no value.
    pub refusals: Refusals,
    /// A derivation of the question, or an
    /// [`Explanation`](entailkit_evidence::Explanation) when the attempt
    /// was asked for one.
    pub proof: Option<Evidence>,
    /// A derivation of the opposite of the question, or an
    /// [`Explanation`](entailkit_evidence::Explanation) when the attempt
    /// was asked for one.
    pub counterproof: Option<Evidence>,
    /// An interpretation in which the selected premises and the rules hold
    /// and the question does not hold with some sign. It shows that the
    /// question does not follow with that sign. It does not show that the
    /// opposite follows.
    pub countermodel: Option<Evidence>,
    /// The completed chase of a theory with an existential rule, which
    /// settles both sides of the question. It holds every row that the
    /// chase derived with the steps that conclude it, and it takes the place
    /// of the proof, the counterproof and the countermodel.
    pub closure: Option<Evidence>,
    /// The content identity of each piece of evidence.
    pub identities: Identities,
    /// What a later attempt continues from. It is present when the attempt
    /// ran to its end and when it stopped, and when a resumed request was
    /// refused, which returns the continuation it was given. It is absent
    /// for a first request that was refused, for a question that is not
    /// supported, an uncertified theory included, and for a fault of the
    /// engine.
    pub continuation: Option<Continuation>,
}

impl Report {
    /// The report of a request that was not admitted, with the
    /// continuation the request came with.
    pub(crate) fn invalid(rejection: Rejection, continuation: Option<Continuation>) -> Self {
        Self {
            input: Input::Invalid(rejection),
            evaluation: Evaluation::Inapplicable,
            completeness: Completeness::Unknown,
            preservation: Preservation::Inapplicable,
            information: Information::NotEvaluated,
            attempt: None,
            refusals: Refusals::default(),
            proof: None,
            counterproof: None,
            countermodel: None,
            closure: None,
            identities: Identities::default(),
            continuation,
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

impl StructuredError for Unverified {
    thin_rust_error::error_visit! {
        Input(rejection) => "unverified-input" { "cause" => Cause(rejection) },
        Mismatch(mismatch) => "unverified-mismatch" { "cause" => Cause(mismatch) },
        Stopped(stop) => "unverified-stopped" { "cause" => Cause(stop) },
    }
}

impl From<Refusal> for Unverified {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Mismatch(mismatch) => Self::Mismatch(mismatch),
            Refusal::Stopped(stop) => Self::Stopped(stop),
        }
    }
}
