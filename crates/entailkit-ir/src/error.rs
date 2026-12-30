// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Why a draft was not admitted.

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::fmt;

use entailkit_core::{Bound, Diagnostic, HandleError, Kind};
use entailkit_terms::TermError;
use thin_rust_error::{ErrorValue, StructuredError};

/// A part of the theory language that no registered evaluator covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fragment {
    /// A literal whose head is not a declared relation symbol.
    VariableHead,
}

/// Why a construction of a triple term was not admitted.
#[cfg(feature = "construction-exercise")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstructionFault {
    /// The constructor does not take three arguments to the member of a
    /// sort, or the draft declares another one.
    Constructor,
    /// The construction stands outside the head of a rule.
    Place,
    /// The construction stands inside another term in the head of a rule, or
    /// the head uses the constructor without its three arguments. One that is
    /// a part of another construction is a [`Part`](Self::Part) fault.
    Nested,
    /// A part of the construction is neither a constant, a variable of the
    /// body nor an existential variable of the rule.
    Part {
        /// The position of the part.
        position: u32,
    },
    /// What the rule concludes reaches its own body.
    Recursive,
    /// The rule reads values that a recursion of other rules can create
    /// without end, so the construction is not shown to end.
    Unbounded,
    /// A declared name is no constant of the type that the constructor
    /// results in, or what it names is not the constructor applied to three
    /// constants. The constructor itself is no name.
    Name,
    /// The constant names a triple term already, or the triple term has a
    /// name already.
    Renamed,
    /// The constant is a part of itself or of a triple term named before.
    Circular,
}

#[cfg(feature = "construction-exercise")]
impl ConstructionFault {
    /// The stable code that a structured error reports for the fault.
    const fn code(self) -> &'static str {
        match self {
            Self::Constructor => "constructor",
            Self::Place => "place",
            Self::Nested => "nested",
            Self::Part { .. } => "part",
            Self::Recursive => "recursive",
            Self::Unbounded => "unbounded",
            Self::Name => "name",
            Self::Renamed => "renamed",
            Self::Circular => "circular",
        }
    }

    /// The position of the part at fault, when one part is.
    const fn position(self) -> Option<u32> {
        match self {
            Self::Part { position } => Some(position),
            _ => None,
        }
    }
}

#[cfg(feature = "construction-exercise")]
impl fmt::Display for ConstructionFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Constructor => "is not the one constructor of a member from three arguments",
            Self::Place => "is applied outside the head of a rule",
            Self::Nested => "is used in a head other than as a whole argument",
            Self::Part { position } => {
                return write!(
                    formatter,
                    "has a part {position} that is neither a constant nor a variable of the rule"
                );
            }
            Self::Recursive => "is applied in a rule whose conclusions reach its body",
            Self::Unbounded => "is applied to values that a recursion can create without end",
            Self::Name => "is not applied to three constants under the name of an item",
            Self::Renamed => "gives a second name or a second triple term",
            Self::Circular => "names a part of an earlier triple term or of itself",
        })
    }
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
    /// The head of a clause is a disjunction.
    DisjunctiveHead,
    /// The head of a clause states no atom.
    EmptyHead,
    /// A body uses negation as failure.
    NegationAsFailure,
    /// A head uses a universal variable that its body does not.
    UnboundHeadVariable {
        /// The name of the variable.
        name: Box<str>,
    },
    /// A body uses an existential variable.
    ExistentialInBody {
        /// The name of the variable.
        name: Box<str>,
    },
    /// A head does not use an existential variable of its clause.
    ExistentialNotInHead {
        /// The name of the variable.
        name: Box<str>,
    },
    /// A head concludes a relation that is declared never derived.
    ForbiddenHead {
        /// The name of the relation.
        relation: Box<str>,
    },
    /// A construction of a triple term is not admitted.
    #[cfg(feature = "construction-exercise")]
    Construction {
        /// The name of the constructor.
        constructor: Box<str>,
        /// What is at fault.
        fault: ConstructionFault,
    },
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
            Self::OrderExceeded { .. }
            | Self::OutsideFragment(_)
            | Self::DisjunctiveHead
            | Self::EmptyHead
            | Self::NegationAsFailure => Kind::Unsupported,
            #[cfg(feature = "construction-exercise")]
            Self::Construction { fault, .. } => match fault {
                ConstructionFault::Place
                | ConstructionFault::Nested
                | ConstructionFault::Part { .. }
                | ConstructionFault::Recursive
                | ConstructionFault::Unbounded => Kind::Unsupported,
                ConstructionFault::Constructor
                | ConstructionFault::Name
                | ConstructionFault::Renamed
                | ConstructionFault::Circular => Kind::InvalidInput,
            },
            Self::ForbiddenHead { .. } => Kind::Refused,
            Self::Handle(_)
            | Self::ConflictingSymbol { .. }
            | Self::IllSorted
            | Self::WrongArity { .. }
            | Self::NotProposition
            | Self::FreeVariable { .. }
            | Self::RepeatedVariable { .. }
            | Self::NegationNotSelected
            | Self::UnboundHeadVariable { .. }
            | Self::ExistentialInBody { .. }
            | Self::ExistentialNotInHead { .. } => Kind::InvalidInput,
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
            Self::DisjunctiveHead => formatter.write_str("the head is a disjunction"),
            Self::EmptyHead => formatter.write_str("the head states no atom"),
            Self::NegationAsFailure => formatter.write_str("the body uses negation as failure"),
            Self::UnboundHeadVariable { name } => write!(
                formatter,
                "head variable `{name}` is neither in the body nor existential"
            ),
            Self::ExistentialInBody { name } => {
                write!(
                    formatter,
                    "existential variable `{name}` is used in the body"
                )
            }
            Self::ExistentialNotInHead { name } => {
                write!(
                    formatter,
                    "existential variable `{name}` is not in the head"
                )
            }
            Self::ForbiddenHead { relation } => {
                write!(formatter, "relation `{relation}` is declared never derived")
            }
            #[cfg(feature = "construction-exercise")]
            Self::Construction { constructor, fault } => {
                write!(formatter, "constructor `{constructor}` {fault}")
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

/// Visits the variants of [`TheoryError`], and the variants that a build adds.
macro_rules! theory_faults {
    ($($more:tt)*) => {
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
            DisjunctiveHead => "theory-disjunctive-head" {},
            EmptyHead => "theory-empty-head" {},
            NegationAsFailure => "theory-negation-as-failure" {},
            UnboundHeadVariable { name } => "theory-unbound-head-variable" {
                "name" => Identifier(name),
            },
            ExistentialInBody { name } => "theory-existential-in-body" {
                "name" => Identifier(name),
            },
            ExistentialNotInHead { name } => "theory-existential-not-in-head" {
                "name" => Identifier(name),
            },
            ForbiddenHead { relation } => "theory-forbidden-head" {
                "relation" => Identifier(relation),
            },
            OutsideFragment(fragment) => "theory-outside-fragment" {
                "fragment" => Code(fragment.code()),
            },
            CeilingReached => "theory-ceiling-reached" {},
            $($more)*
        }
    };
}

impl StructuredError for TheoryError {
    #[cfg(not(feature = "construction-exercise"))]
    theory_faults! {}

    #[cfg(feature = "construction-exercise")]
    theory_faults! {
        Construction { constructor, fault } => "theory-construction" {
            "constructor" => Identifier(constructor),
            "fault" => Code(fault.code()),
            "position" => Value(fault.position().map_or(ErrorValue::Absent, |position| {
                ErrorValue::Unsigned(u128::from(position))
            })),
        },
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

/// Why a draft gave no theory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unprepared<S> {
    /// The draft is at fault or passes a ceiling of its admission.
    Faults(Vec<Diagnostic<TheoryError>>),
    /// The account of the admission refused, which says nothing about the
    /// draft.
    Stopped(S),
}

impl<S: StructuredError> StructuredError for Unprepared<S> {
    thin_rust_error::error_visit! {
        Stopped(stop) => "unprepared-stopped" { "cause" => Cause(stop) },
        Faults(diagnostics) => "unprepared-faults" {
            "diagnostics" => List(diagnostics.iter().map(|fault| ErrorValue::Cause(fault))),
        },
    }
}
