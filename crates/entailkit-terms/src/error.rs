// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Why a term store refused a value.

use alloc::boxed::Box;
use core::fmt;

use entailkit_core::HandleError;
use thin_rust_error::StructuredError;

use crate::types::TypeId;

/// Why a [`TermStore`](crate::TermStore) refused a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TermError {
    /// A handle belongs to another store, or the store is full.
    Handle(HandleError),
    /// A function type would exceed the highest admitted order.
    OrderExceeded {
        /// The order the type would have.
        order: u8,
        /// The highest admitted order.
        limit: u8,
    },
    /// A symbol name is already declared with another type.
    ConflictingSymbol {
        /// The name declared twice.
        name: Box<str>,
    },
    /// An argument has a type its position does not accept.
    IllSorted {
        /// The position of the argument among those given.
        position: u32,
        /// The type the position accepts.
        expected: TypeId,
        /// The type of the argument.
        found: TypeId,
    },
    /// More arguments were given than the head accepts.
    TooManyArguments {
        /// The number of arguments the head accepts.
        accepted: u32,
        /// The number of arguments given.
        given: u32,
    },
    /// A term has a free variable where a closed term is required.
    OpenTerm {
        /// The name of one free variable of the term.
        variable: Box<str>,
    },
    /// A variable appears twice in one telescope.
    RepeatedBinder {
        /// The name of the repeated variable.
        variable: Box<str>,
    },
}

impl fmt::Display for TermError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Handle(error) => error.fmt(formatter),
            Self::OrderExceeded { order, limit } => {
                write!(formatter, "type of order {order} exceeds order {limit}")
            }
            Self::ConflictingSymbol { name } => {
                write!(formatter, "symbol `{name}` is declared with another type")
            }
            Self::IllSorted { position, .. } => {
                write!(formatter, "argument {position} has the wrong type")
            }
            Self::TooManyArguments { accepted, given } => {
                write!(
                    formatter,
                    "{given} arguments given where {accepted} are accepted"
                )
            }
            Self::OpenTerm { variable } => write!(formatter, "variable `{variable}` is free"),
            Self::RepeatedBinder { variable } => {
                write!(formatter, "variable `{variable}` is bound twice")
            }
        }
    }
}

impl core::error::Error for TermError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Handle(error) => Some(error),
            _ => None,
        }
    }
}

impl StructuredError for TermError {
    thin_rust_error::error_visit! {
        Handle(error) => "term-handle" { "cause" => Cause(error) },
        OrderExceeded { order, limit } => "term-order-exceeded" {
            "order" => Unsigned(u128::from(*order)),
            "limit" => Unsigned(u128::from(*limit)),
        },
        ConflictingSymbol { name } => "term-conflicting-symbol" {
            "name" => Identifier(name),
        },
        IllSorted { position, expected, found } => "term-ill-sorted" {
            "position" => Unsigned(u128::from(*position)),
            "expected" => Record(expected),
            "found" => Record(found),
        },
        TooManyArguments { accepted, given } => "term-too-many-arguments" {
            "accepted" => Unsigned(u128::from(*accepted)),
            "given" => Unsigned(u128::from(*given)),
        },
        OpenTerm { variable } => "term-open" { "variable" => Identifier(variable) },
        RepeatedBinder { variable } => "term-repeated-binder" {
            "variable" => Identifier(variable),
        },
    }
}

impl From<HandleError> for TermError {
    fn from(error: HandleError) -> Self {
        Self::Handle(error)
    }
}
