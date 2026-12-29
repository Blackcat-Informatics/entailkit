// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The values of the independent fields of a result.

use core::fmt;

use entailkit_ir::OccurrenceId;
use thin_rust_error::StructuredError;

use crate::mismatch::Mismatch;
use crate::work::Stop;

/// A part of an admitted theory that evaluation and checking do not cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsupported {
    /// An argument of an atom is an application or a function.
    Operand {
        /// The occurrence of the atom.
        atom: OccurrenceId,
        /// The position of the argument.
        position: u32,
    },
    /// No body literal of a rule binds one of its variables.
    Variable {
        /// The position of the rule.
        rule: u32,
        /// The position of the variable in the variable list of the rule.
        variable: u32,
    },
    /// A rule of the theory has an existential variable.
    Existential {
        /// The position of the first such rule.
        rule: u32,
    },
    /// No implemented criterion certifies that a chase of the rules ends, so
    /// none runs. This does not show that a chase diverges.
    Uncertified {
        /// The position of the first rule that the widest criterion fails
        /// at. The criterion does not exclude that the witnesses of the rule
        /// lead back to the values it creates them from.
        rule: u32,
    },
}

impl fmt::Display for Unsupported {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Operand { position, .. } => write!(
                formatter,
                "argument {position} of an atom is neither a constant nor a rule variable"
            ),
            Self::Variable { rule, variable } => write!(
                formatter,
                "no body literal of rule {rule} binds its variable {variable}"
            ),
            #[cfg(feature = "construction-exercise")]
            Self::Existential { rule } => {
                write!(
                    formatter,
                    "rule {rule} has an existential variable or a construction"
                )
            }
            #[cfg(not(feature = "construction-exercise"))]
            Self::Existential { rule } => {
                write!(formatter, "rule {rule} has an existential variable")
            }
            Self::Uncertified { rule } => write!(
                formatter,
                "termination is not certified: no implemented criterion covers the witnesses of rule {rule}"
            ),
        }
    }
}

impl StructuredError for Unsupported {
    thin_rust_error::error_visit! {
        Operand { atom, position } => "unsupported-operand" {
            "atom" => Record(atom),
            "position" => Unsigned(u128::from(*position)),
        },
        Variable { rule, variable } => "unsupported-variable" {
            "rule" => Unsigned(u128::from(*rule)),
            "variable" => Unsigned(u128::from(*variable)),
        },
        Existential { rule } => "unsupported-existential" { "rule" => Unsigned(u128::from(*rule)) },
        Uncertified { rule } => "unsupported-uncertified" { "rule" => Unsigned(u128::from(*rule)) },
    }
}

/// What the evidence establishes about a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Information {
    /// The question follows and its opposite does not.
    Supported,
    /// The opposite of the question follows and the question does not.
    Opposed,
    /// The question and its opposite both follow.
    Both,
    /// Neither follows, and checked evidence shows each absence.
    Neither,
    /// The attempt did not establish each side.
    Undetermined,
    /// Nothing was evaluated.
    NotEvaluated,
}

/// How an attempt ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evaluation {
    /// The input was not valid, so no attempt ran.
    Inapplicable,
    /// The attempt finished and its evidence was checked.
    Completed,
    /// The attempt stopped at a ceiling or on cancellation.
    Stopped(Stop),
    /// The theory uses a part of the language that evaluation does not
    /// cover.
    Unsupported(Unsupported),
    /// The checker refused evidence the attempt produced. This is a fault
    /// of the engine and never an answer.
    Failed(Mismatch),
}

/// Whether an answer covers its fragment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Completeness {
    /// Every question of the named fragment is decided, and the answer is
    /// checked.
    Complete {
        /// The name of the fragment.
        fragment: &'static str,
    },
    /// The attempt stopped before it covered the question.
    Incomplete,
    /// Nothing is known about coverage.
    Unknown,
}

/// How a judgment about the evaluated form transfers to the admitted
/// theory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Preservation {
    /// The attempt evaluated the admitted theory itself, so every judgment
    /// transfers unchanged.
    Exact,
    /// No form of the theory was evaluated.
    Inapplicable,
}
