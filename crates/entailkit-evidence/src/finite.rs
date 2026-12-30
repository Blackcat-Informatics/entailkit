// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The evidence for the truth value of a sentence in a finite structure.

use alloc::boxed::Box;
use core::fmt;

use entailkit_core::{Digest, Domain, KeyWriter};
use thin_rust_error::StructuredError;

use crate::identity::VERSION;
use crate::proof_size;

/// The version of the criterion that a [`Strategy`] is stated under: the
/// truth conditions of classical first-order logic with equality, and the
/// order in which the choices are read.
pub const SATISFACTION: u32 = 1;

/// The field that opens the key of a strategy.
const STRATEGY: u64 = 41;

/// The choices that show the truth value of a sentence.
///
/// A sentence is true, or false, when one side can always defend that value.
/// The side makes a choice where one part settles the value: the element of
/// a true `Exists` or a false `ForAll`, the part of a true `Or` or a false
/// `And`, the side of a true `Implies` that settles it, and the case of an
/// `Iff`. Everywhere else every part and every element is tried.
///
/// The choices are listed in the order in which an evaluation from the
/// inside ends them, so a check reads them from the last to the first. A
/// check visits the parts and the elements of one formula from the last to
/// the first too. The choice at an `Implies` is 0 for a false first part and
/// 1 for a true second part. The choice at an `Iff` is 0 when its first part
/// is true and 1 when it is false.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Strategy {
    /// The version of the criterion, which is [`SATISFACTION`].
    pub law: u32,
    /// The identity of the interpretation.
    pub structure: Digest,
    /// The identity of the sentence.
    pub sentence: Digest,
    /// Whether the sentence is true.
    pub holds: bool,
    /// The choices, last first.
    pub choices: Box<[u32]>,
}

impl Strategy {
    /// The content identity of the evidence: every field of it.
    #[must_use]
    pub fn identity(&self) -> Digest {
        let mut key = KeyWriter::digesting(Domain::Evidence, VERSION);
        key.uint(STRATEGY).uint(u64::from(self.law));
        key.digest(&self.structure).digest(&self.sentence);
        key.uint(u64::from(self.holds));
        key.uint(self.choices.len() as u64);
        for &choice in &self.choices {
            key.uint(u64::from(choice));
        }
        key.sum()
    }

    /// The size of the content, at [`proof_size`]: an entry for each choice
    /// and the two identities.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        Self::size(self.choices.len())
    }

    /// The size of a strategy of some choices.
    #[must_use]
    pub const fn size(choices: usize) -> u64 {
        proof_size(choices as u64, 2)
    }
}

/// The first obligation that a strategy fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrategyFault {
    /// The strategy is stated under another version of the criterion.
    Law {
        /// The version that is checked.
        expected: u32,
        /// The version the strategy states.
        found: u32,
    },
    /// The strategy is about another interpretation.
    Structure {
        /// The identity of the one that is read.
        expected: Digest,
        /// The identity the strategy names.
        found: Digest,
    },
    /// The strategy is about another sentence.
    Sentence {
        /// The identity of the one that is read.
        expected: Digest,
        /// The identity the strategy names.
        found: Digest,
    },
    /// The structure has no sentence at the position.
    NoSentence {
        /// The position.
        position: u32,
    },
    /// The choices end before every move is answered.
    Unanswered {
        /// The position of the formula that needs a choice.
        formula: u32,
    },
    /// A choice names no part or no element of its formula.
    Choice {
        /// The position of the formula.
        formula: u32,
        /// The choice.
        choice: u32,
    },
    /// An atom, an equation or an empty connective has the other value.
    Refuted {
        /// The position of the formula.
        formula: u32,
    },
    /// Some choices answer no move.
    Unused {
        /// The number of choices left.
        choices: u64,
    },
}

impl fmt::Display for StrategyFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Law { expected, found } => {
                write!(
                    formatter,
                    "the criterion has version {expected} and not {found}"
                )
            }
            Self::Structure { .. } => {
                formatter.write_str("the strategy is about another interpretation")
            }
            Self::Sentence { .. } => formatter.write_str("the strategy is about another sentence"),
            Self::NoSentence { position } => {
                write!(formatter, "the structure has no sentence {position}")
            }
            Self::Unanswered { formula } => write!(formatter, "formula {formula} has no choice"),
            Self::Choice { formula, choice } => {
                write!(formatter, "choice {choice} is outside formula {formula}")
            }
            Self::Refuted { formula } => write!(formatter, "formula {formula} has the other value"),
            Self::Unused { choices } => write!(formatter, "{choices} choices answer no move"),
        }
    }
}

impl core::error::Error for StrategyFault {}

impl StructuredError for StrategyFault {
    thin_rust_error::error_visit! {
        Law { expected, found } => "strategy-fault-law" {
            "expected" => Unsigned(u128::from(*expected)),
            "found" => Unsigned(u128::from(*found)),
        },
        Structure { expected, found } => "strategy-fault-structure" {
            "expected" => Bytes(expected.as_bytes()),
            "found" => Bytes(found.as_bytes()),
        },
        Sentence { expected, found } => "strategy-fault-sentence" {
            "expected" => Bytes(expected.as_bytes()),
            "found" => Bytes(found.as_bytes()),
        },
        NoSentence { position } => "strategy-fault-no-sentence" {
            "position" => Unsigned(u128::from(*position)),
        },
        Unanswered { formula } => "strategy-fault-unanswered" {
            "formula" => Unsigned(u128::from(*formula)),
        },
        Choice { formula, choice } => "strategy-fault-choice" {
            "formula" => Unsigned(u128::from(*formula)),
            "choice" => Unsigned(u128::from(*choice)),
        },
        Refuted { formula } => "strategy-fault-refuted" {
            "formula" => Unsigned(u128::from(*formula)),
        },
        Unused { choices } => "strategy-fault-unused" {
            "choices" => Unsigned(u128::from(*choices)),
        },
    }
}
