// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! What a successful check establishes.

use alloc::boxed::Box;

use entailkit_core::{Digest, bytes_of};
use entailkit_ir::{ScopeId, Sign};
use entailkit_terms::TermId;

use crate::Inputs;

/// What one piece of evidence establishes about a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finding {
    /// The question follows with this sign: positive is support and
    /// negative is opposition.
    Holds(Sign),
    /// The question does not follow with each sign marked here: an
    /// interpretation satisfies the selected premises and the rules, and
    /// the question does not hold in it with that sign.
    Fails {
        /// The question does not follow as supported.
        positive: bool,
        /// The question does not follow as opposed.
        negative: bool,
    },
    /// Both sides are settled by a completed chase. The question follows
    /// with a sign exactly when the chase holds it with that sign.
    Decided {
        /// The question follows as supported.
        supported: bool,
        /// The question follows as opposed.
        opposed: bool,
    },
}

/// A checked statement about one question of one theory under the scopes
/// of one request.
///
/// Only a successful [`check`](crate::check) creates a judgment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judgment {
    snapshot: Digest,
    question: TermId,
    scopes: Box<[ScopeId]>,
    finding: Finding,
    height: Option<u32>,
}

impl Judgment {
    /// The judgment of a check that discharged every obligation.
    pub(crate) fn new(
        inputs: &Inputs<'_>,
        scopes: Box<[ScopeId]>,
        finding: Finding,
        height: Option<u32>,
    ) -> Self {
        Self {
            snapshot: inputs.theory.snapshot(),
            question: inputs.question.goal,
            scopes,
            finding,
            height,
        }
    }

    /// The snapshot identity of the theory.
    #[must_use]
    pub const fn snapshot(&self) -> Digest {
        self.snapshot
    }

    /// The atom asked about.
    #[must_use]
    pub const fn question(&self) -> TermId {
        self.question
    }

    /// The scopes whose asserted claims were premises.
    #[must_use]
    pub fn scopes(&self) -> &[ScopeId] {
        &self.scopes
    }

    /// The bytes the judgment requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        bytes_of::<ScopeId>(self.scopes.len())
    }

    /// What the evidence establishes.
    #[must_use]
    pub const fn finding(&self) -> Finding {
        self.finding
    }

    /// The least height of a derivation of the question with the sign of
    /// the finding, or `None` when the evidence does not establish it. A
    /// derivation alone shows that the question follows and leaves open
    /// whether a lower one exists. An
    /// [`Explanation`](entailkit_evidence::Explanation) establishes both.
    #[must_use]
    pub const fn height(&self) -> Option<u32> {
        self.height
    }

    /// Whether the question follows as supported, or `None` when the
    /// evidence does not settle that side.
    #[must_use]
    pub const fn supported(&self) -> Option<bool> {
        match self.finding {
            Finding::Holds(Sign::Positive) => Some(true),
            Finding::Fails { positive: true, .. } => Some(false),
            Finding::Decided { supported, .. } => Some(supported),
            _ => None,
        }
    }

    /// Whether the question follows as opposed, or `None` when the evidence
    /// does not settle that side.
    #[must_use]
    pub const fn opposed(&self) -> Option<bool> {
        match self.finding {
            Finding::Holds(Sign::Negative) => Some(true),
            Finding::Fails { negative: true, .. } => Some(false),
            Finding::Decided { opposed, .. } => Some(opposed),
            _ => None,
        }
    }
}
