// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The obligations a checker discharges, named by the one that fails.

use core::fmt;

use entailkit_core::Digest;
use thin_rust_error::StructuredError;

use crate::certificate::Uncertain;
use crate::chase::ChaseFault;
use crate::result::Unsupported;

/// The first obligation that evidence fails.
///
/// A step is named by its position in the derivation, a port by the
/// position of its body literal, and a variable by its position in the
/// variable list of the rule. A table is named by its position in the
/// interpretation, and in an explanation by its position among the tables of
/// every level, from level zero on. A row is named by its position in the
/// table and an operand by its position in the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mismatch {
    /// The evidence is about another theory.
    Snapshot {
        /// The snapshot of the theory the evidence is checked against.
        expected: Digest,
        /// The snapshot the evidence names.
        found: Digest,
    },
    /// The evidence or the question holds a term or a symbol that this
    /// instance of the theory did not issue.
    Foreign,
    /// The evidence holds more steps than a premise can name.
    Length,
    /// The question names a relation that its atom does not apply.
    Question,
    /// The evidence depends on a part of the theory that checking does not
    /// cover.
    Unsupported(Unsupported),
    /// A derivation has no step.
    Empty,
    /// A step names a claim the theory does not hold.
    Claim {
        /// The step.
        step: u32,
    },
    /// A step uses a quoted claim as a premise.
    Quoted {
        /// The step.
        step: u32,
    },
    /// A step uses a claim of a scope the request does not select.
    Scope {
        /// The step.
        step: u32,
    },
    /// A step names a rule the theory does not hold.
    Rule {
        /// The step.
        step: u32,
    },
    /// A substitution does not give one term for each variable of its rule.
    Substitution {
        /// The step.
        step: u32,
        /// The number of variables of the rule.
        expected: u32,
        /// The number of terms given.
        found: u32,
    },
    /// A substitution gives a variable a term of another type.
    Sort {
        /// The step.
        step: u32,
        /// The variable.
        variable: u32,
    },
    /// A substitution gives a variable a term with a variable in it, so the
    /// conclusion would not be closed.
    Open {
        /// The step.
        step: u32,
        /// The variable.
        variable: u32,
    },
    /// A substitution gives a variable a term that is not a constant.
    Value {
        /// The step.
        step: u32,
        /// The variable.
        variable: u32,
    },
    /// A step does not give one premise for each body literal of its rule.
    Ports {
        /// The step.
        step: u32,
        /// The number of body literals of the rule.
        expected: u32,
        /// The number of premises given.
        found: u32,
    },
    /// A premise names its own step or a later one.
    Order {
        /// The step.
        step: u32,
        /// The port of the premise.
        port: u32,
    },
    /// A premise does not conclude the body literal it is used for.
    Premise {
        /// The step.
        step: u32,
        /// The port of the premise.
        port: u32,
    },
    /// The last step does not conclude the question.
    Conclusion,
    /// An explanation does not name the identity of the claim or the rule a
    /// step uses, or names one for a step the derivation does not have.
    Identity {
        /// The step.
        step: u32,
    },
    /// An explanation does not carry one level for each height below the
    /// height of its derivation less one.
    Levels {
        /// The number of levels the derivation needs.
        expected: u32,
        /// The number of levels given.
        found: u32,
    },
    /// A selected asserted claim about a relation the question depends on
    /// is not at level zero.
    Base {
        /// The position of the claim.
        claim: u32,
    },
    /// The body of a rule holds in the levels for some values and its head
    /// is not at the level after them or a lower one.
    Level {
        /// The position of the rule.
        rule: u32,
    },
    /// A claim, or a rule whose body holds in the levels, concludes the
    /// question, so the levels do not exclude a derivation lower than the
    /// one given.
    Lower {
        /// The least height of a derivation that the levels leave open at
        /// that claim or that rule.
        height: u32,
    },
    /// A table names a symbol that is not a relation.
    Table {
        /// The table.
        table: u32,
    },
    /// A row does not give one term for each operand of its relation.
    Row {
        /// The table.
        table: u32,
        /// The row.
        row: u32,
        /// The number of operands of the relation.
        expected: u32,
        /// The number of terms given.
        found: u32,
    },
    /// A row gives an operand a term that is not a constant of the type of
    /// that operand.
    Entry {
        /// The table.
        table: u32,
        /// The row.
        row: u32,
        /// The operand.
        operand: u32,
    },
    /// A selected asserted claim does not hold in the interpretation.
    Asserted {
        /// The position of the claim.
        claim: u32,
    },
    /// The interpretation has a table for the head of a rule and none for a
    /// body literal of that rule.
    Slice {
        /// The position of the rule.
        rule: u32,
        /// The position of the body literal.
        literal: u32,
    },
    /// The body of a rule holds in the interpretation for some values and
    /// its head does not.
    Law {
        /// The position of the rule.
        rule: u32,
    },
    /// The question holds in the interpretation with every sign that has a
    /// table, so the interpretation refutes nothing.
    Holds,
    /// A closure has no table for the support of the relation it is checked
    /// for, so it says nothing about that relation.
    Uncovered,
    /// A closure lists a row of one relation and sign more than once.
    Repeated {
        /// The table of the later occurrence.
        table: u32,
        /// The row of the later occurrence.
        row: u32,
    },
    /// No step of a closure concludes a row of its tables, so nothing shows
    /// that the row follows.
    Unfounded {
        /// The table.
        table: u32,
        /// The row.
        row: u32,
    },
    /// A termination certificate fails an obligation of its own.
    Termination(Uncertain),
    /// A chase fails an obligation of its own.
    Chase(ChaseFault),
}

impl From<ChaseFault> for Mismatch {
    fn from(fault: ChaseFault) -> Self {
        Self::Chase(fault)
    }
}

impl From<Uncertain> for Mismatch {
    fn from(fault: Uncertain) -> Self {
        Self::Termination(fault)
    }
}

impl fmt::Display for Mismatch {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm states each obligation, and the list of obligations is flat"
    )]
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Snapshot { expected, found } => {
                write!(formatter, "evidence about theory {found}, not {expected}")
            }
            Self::Foreign => {
                formatter.write_str("term or symbol of another instance of the theory")
            }
            Self::Length => formatter.write_str("more steps than a premise can name"),
            Self::Question => {
                formatter.write_str("question names a relation its atom does not apply")
            }
            Self::Unsupported(part) => part.fmt(formatter),
            Self::Empty => formatter.write_str("derivation has no step"),
            Self::Claim { step } => write!(formatter, "step {step} names no claim"),
            Self::Quoted { step } => write!(formatter, "step {step} uses a quoted claim"),
            Self::Scope { step } => {
                write!(formatter, "step {step} uses a claim of an unselected scope")
            }
            Self::Rule { step } => write!(formatter, "step {step} names no rule"),
            Self::Substitution {
                step,
                expected,
                found,
            } => write!(
                formatter,
                "step {step} gives {found} terms for {expected} variables"
            ),
            Self::Sort { step, variable } => write!(
                formatter,
                "step {step} gives variable {variable} a term of another type"
            ),
            Self::Open { step, variable } => write!(
                formatter,
                "step {step} gives variable {variable} a term that is not closed"
            ),
            Self::Value { step, variable } => write!(
                formatter,
                "step {step} gives variable {variable} a term that is not a constant"
            ),
            Self::Ports {
                step,
                expected,
                found,
            } => write!(
                formatter,
                "step {step} gives {found} premises for {expected} body literals"
            ),
            Self::Order { step, port } => write!(
                formatter,
                "premise {port} of step {step} is not an earlier step"
            ),
            Self::Premise { step, port } => write!(
                formatter,
                "premise {port} of step {step} concludes another literal"
            ),
            Self::Conclusion => formatter.write_str("last step does not conclude the question"),
            Self::Identity { step } => write!(
                formatter,
                "explanation names another identity than that of the claim or rule of step {step}"
            ),
            Self::Levels { expected, found } => write!(
                formatter,
                "explanation has {found} levels for a derivation that needs {expected}"
            ),
            Self::Base { claim } => write!(formatter, "claim {claim} is not at level zero"),
            Self::Level { rule } => write!(
                formatter,
                "rule {rule} concludes a literal above the level after its body"
            ),
            Self::Lower { height } => write!(
                formatter,
                "levels leave open a derivation of the question of height {height}"
            ),
            Self::Table { table } => write!(formatter, "table {table} names no relation"),
            Self::Row {
                table,
                row,
                expected,
                found,
            } => write!(
                formatter,
                "row {row} of table {table} gives {found} terms for {expected} operands"
            ),
            Self::Entry {
                table,
                row,
                operand,
            } => write!(
                formatter,
                "row {row} of table {table} gives operand {operand} a term that is not a constant of its type"
            ),
            Self::Asserted { claim } => {
                write!(formatter, "claim {claim} fails in the interpretation")
            }
            Self::Slice { rule, literal } => write!(
                formatter,
                "interpretation has no table for body literal {literal} of rule {rule}"
            ),
            Self::Law { rule } => write!(formatter, "rule {rule} fails in the interpretation"),
            Self::Holds => formatter.write_str("question holds in the interpretation"),
            Self::Uncovered => formatter.write_str("closure has no table for the relation"),
            Self::Repeated { table, row } => {
                write!(formatter, "row {row} of table {table} is listed before")
            }
            Self::Unfounded { table, row } => {
                write!(formatter, "no step concludes row {row} of table {table}")
            }
            Self::Termination(fault) => fault.fmt(formatter),
            Self::Chase(fault) => fault.fmt(formatter),
        }
    }
}

impl core::error::Error for Mismatch {}

impl StructuredError for Mismatch {
    thin_rust_error::error_visit! {
        Snapshot { expected, found } => "mismatch-snapshot" {
            "expected" => Bytes(expected.as_bytes()),
            "found" => Bytes(found.as_bytes()),
        },
        Foreign => "mismatch-foreign" {},
        Length => "mismatch-length" {},
        Question => "mismatch-question" {},
        Unsupported(part) => "mismatch-unsupported" { "part" => Record(part) },
        Empty => "mismatch-empty" {},
        Claim { step } => "mismatch-claim" { "step" => Unsigned(u128::from(*step)) },
        Quoted { step } => "mismatch-quoted" { "step" => Unsigned(u128::from(*step)) },
        Scope { step } => "mismatch-scope" { "step" => Unsigned(u128::from(*step)) },
        Rule { step } => "mismatch-rule" { "step" => Unsigned(u128::from(*step)) },
        Substitution { step, expected, found } => "mismatch-substitution" {
            "step" => Unsigned(u128::from(*step)),
            "expected" => Unsigned(u128::from(*expected)),
            "found" => Unsigned(u128::from(*found)),
        },
        Sort { step, variable } => "mismatch-sort" {
            "step" => Unsigned(u128::from(*step)),
            "variable" => Unsigned(u128::from(*variable)),
        },
        Open { step, variable } => "mismatch-open" {
            "step" => Unsigned(u128::from(*step)),
            "variable" => Unsigned(u128::from(*variable)),
        },
        Value { step, variable } => "mismatch-value" {
            "step" => Unsigned(u128::from(*step)),
            "variable" => Unsigned(u128::from(*variable)),
        },
        Ports { step, expected, found } => "mismatch-ports" {
            "step" => Unsigned(u128::from(*step)),
            "expected" => Unsigned(u128::from(*expected)),
            "found" => Unsigned(u128::from(*found)),
        },
        Order { step, port } => "mismatch-order" {
            "step" => Unsigned(u128::from(*step)),
            "port" => Unsigned(u128::from(*port)),
        },
        Premise { step, port } => "mismatch-premise" {
            "step" => Unsigned(u128::from(*step)),
            "port" => Unsigned(u128::from(*port)),
        },
        Conclusion => "mismatch-conclusion" {},
        Identity { step } => "mismatch-identity" { "step" => Unsigned(u128::from(*step)) },
        Levels { expected, found } => "mismatch-levels" {
            "expected" => Unsigned(u128::from(*expected)),
            "found" => Unsigned(u128::from(*found)),
        },
        Base { claim } => "mismatch-base" { "claim" => Unsigned(u128::from(*claim)) },
        Level { rule } => "mismatch-level" { "rule" => Unsigned(u128::from(*rule)) },
        Lower { height } => "mismatch-lower" { "height" => Unsigned(u128::from(*height)) },
        Table { table } => "mismatch-table" { "table" => Unsigned(u128::from(*table)) },
        Row { table, row, expected, found } => "mismatch-row" {
            "table" => Unsigned(u128::from(*table)),
            "row" => Unsigned(u128::from(*row)),
            "expected" => Unsigned(u128::from(*expected)),
            "found" => Unsigned(u128::from(*found)),
        },
        Entry { table, row, operand } => "mismatch-entry" {
            "table" => Unsigned(u128::from(*table)),
            "row" => Unsigned(u128::from(*row)),
            "operand" => Unsigned(u128::from(*operand)),
        },
        Asserted { claim } => "mismatch-asserted" { "claim" => Unsigned(u128::from(*claim)) },
        Slice { rule, literal } => "mismatch-slice" {
            "rule" => Unsigned(u128::from(*rule)),
            "literal" => Unsigned(u128::from(*literal)),
        },
        Law { rule } => "mismatch-law" { "rule" => Unsigned(u128::from(*rule)) },
        Holds => "mismatch-holds" {},
        Uncovered => "mismatch-uncovered" {},
        Repeated { table, row } => "mismatch-repeated" {
            "table" => Unsigned(u128::from(*table)),
            "row" => Unsigned(u128::from(*row)),
        },
        Unfounded { table, row } => "mismatch-unfounded" {
            "table" => Unsigned(u128::from(*table)),
            "row" => Unsigned(u128::from(*row)),
        },
        Termination(fault) => "mismatch-termination" { "cause" => Cause(fault) },
        Chase(fault) => "mismatch-chase" { "cause" => Cause(fault) },
    }
}
