// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Why a draft was not admitted.

use alloc::boxed::Box;
use core::fmt;

use entailkit_core::{Bound, HandleError, Kind};
use entailkit_terms::TermError;
use thin_rust_error::StructuredError;

/// A part of the theory language that no registered evaluator covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fragment {
    /// A literal whose head is not a declared relation symbol.
    VariableHead,
}

/// Why a draft was not admitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TheoryError {
    /// A handle belongs to another draft, or a store is full.
    Handle(HandleError),
    /// A type is above the highest admitted order.
    OrderExceeded {
        /// The order of the type.
        order: u8,
        /// The highest admitted order.
        limit: u8,
    },
    /// A symbol name is declared with two types.
    ConflictingSymbol {
        /// The name declared twice.
        name: Box<str>,
    },
    /// An argument has a type its position does not accept.
    IllSorted,
    /// A relation is applied to the wrong number of arguments.
    WrongArity {
        /// The number of arguments the head accepts.
        accepted: u32,
        /// The number of arguments given.
        given: u32,
    },
    /// A term stands where a proposition is required and is not one.
    NotProposition,
    /// A variable is used outside every binder that could bind it.
    FreeVariable {
        /// The name of the variable.
        name: Box<str>,
    },
    /// A rule lists a variable twice.
    RepeatedVariable {
        /// The name of the variable.
        name: Box<str>,
    },
    /// A literal opposes its atom and the contract does not select explicit
    /// negation.
    NegationNotSelected,
    /// The theory uses a part of the language no registered evaluator
    /// covers.
    OutsideFragment(Fragment),
    /// A resource ceiling was reached.
    CeilingReached,
}

impl TheoryError {
    /// The class of diagnostic this cause belongs to.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self {
            Self::Handle(HandleError::Full) | Self::CeilingReached => Kind::LimitExceeded,
            Self::OrderExceeded { .. } | Self::OutsideFragment(_) => Kind::Unsupported,
            Self::Handle(_)
            | Self::ConflictingSymbol { .. }
            | Self::IllSorted
            | Self::WrongArity { .. }
            | Self::NotProposition
            | Self::FreeVariable { .. }
            | Self::RepeatedVariable { .. }
            | Self::NegationNotSelected => Kind::InvalidInput,
        }
    }

    /// The bound this cause concerns, when it carries one.
    #[must_use]
    pub fn bound(&self) -> Option<Bound> {
        match self {
            Self::OrderExceeded { order, limit } => Some(Bound {
                name: "order",
                limit: u64::from(*limit),
                observed: u64::from(*order),
            }),
            _ => None,
        }
    }
}

impl fmt::Display for TheoryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Handle(error) => error.fmt(formatter),
            Self::OrderExceeded { order, limit } => {
                write!(formatter, "type of order {order} exceeds order {limit}")
            }
            Self::ConflictingSymbol { name } => {
                write!(formatter, "symbol `{name}` is declared with two types")
            }
            Self::IllSorted => formatter.write_str("argument has the wrong type"),
            Self::WrongArity { accepted, given } => {
                write!(
                    formatter,
                    "{given} arguments given where {accepted} are accepted"
                )
            }
            Self::NotProposition => formatter.write_str("term is not a proposition"),
            Self::FreeVariable { name } => write!(formatter, "variable `{name}` is free"),
            Self::RepeatedVariable { name } => {
                write!(formatter, "variable `{name}` is listed twice")
            }
            Self::NegationNotSelected => {
                formatter.write_str("the contract does not select explicit negation")
            }
            Self::OutsideFragment(Fragment::VariableHead) => formatter.write_str(
                "literal head is not a relation symbol, outside the first-order fragment",
            ),
            Self::CeilingReached => formatter.write_str("resource ceiling reached"),
        }
    }
}

impl core::error::Error for TheoryError {}

impl Fragment {
    /// The stable code that a structured error reports for the part.
    const fn code(&self) -> &'static str {
        match self {
            Self::VariableHead => "variable-head",
        }
    }
}

impl StructuredError for TheoryError {
    thin_rust_error::error_visit! {
        Handle(error) => "theory-handle" { "cause" => Cause(error) },
        OrderExceeded { order, limit } => "theory-order-exceeded" {
            "order" => Unsigned(u128::from(*order)),
            "limit" => Unsigned(u128::from(*limit)),
        },
        ConflictingSymbol { name } => "theory-conflicting-symbol" {
            "name" => Identifier(name),
        },
        IllSorted => "theory-ill-sorted" {},
        WrongArity { accepted, given } => "theory-wrong-arity" {
            "accepted" => Unsigned(u128::from(*accepted)),
            "given" => Unsigned(u128::from(*given)),
        },
        NotProposition => "theory-not-proposition" {},
        FreeVariable { name } => "theory-free-variable" { "name" => Identifier(name) },
        RepeatedVariable { name } => "theory-repeated-variable" {
            "name" => Identifier(name),
        },
        NegationNotSelected => "theory-negation-not-selected" {},
        OutsideFragment(fragment) => "theory-outside-fragment" {
            "fragment" => Code(fragment.code()),
        },
        CeilingReached => "theory-ceiling-reached" {},
    }
}

impl From<HandleError> for TheoryError {
    fn from(error: HandleError) -> Self {
        Self::Handle(error)
    }
}

impl From<TermError> for TheoryError {
    fn from(error: TermError) -> Self {
        match error {
            TermError::Handle(error) => Self::Handle(error),
            TermError::OrderExceeded { order, limit } => Self::OrderExceeded { order, limit },
            TermError::ConflictingSymbol { name } => Self::ConflictingSymbol { name },
            TermError::IllSorted { .. } => Self::IllSorted,
            TermError::TooManyArguments { accepted, given } => Self::WrongArity { accepted, given },
            TermError::OpenTerm { variable } => Self::FreeVariable { name: variable },
            TermError::RepeatedBinder { variable } => Self::RepeatedVariable { name: variable },
        }
    }
}
