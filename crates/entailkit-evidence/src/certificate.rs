// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The certificate that a chase ends, and the obligations of its check.

use alloc::boxed::Box;
use core::fmt;

use entailkit_core::Digest;
use entailkit_ir::Sign;
use entailkit_terms::{SymbolId, TermId};

/// The schedule a certificate is stated for and a chase follows.
///
/// A pass closes the rows under the rules without an existential variable
/// and then tests every existential trigger against that closed instance.
/// It adds the heads of the triggers that fire together. The passes repeat
/// until none fires.
pub const SCHEDULE: &str = "datalog-first/snapshot/v1";

/// A condition on rules under which a chase of them ends from every finite
/// set of claims.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Criterion {
    /// Weak acyclicity over positions refined by constants: no value at a
    /// position leads back to that position through the creation of a
    /// witness.
    WeakAcyclicity,
}

impl Criterion {
    /// The name of the criterion.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::WeakAcyclicity => "weak-acyclicity",
        }
    }

    /// The version of the obligations that a certificate under this
    /// criterion states. It changes when an obligation or the notion of a
    /// position does.
    #[must_use]
    pub const fn law(self) -> u32 {
        match self {
            Self::WeakAcyclicity => 1,
        }
    }
}

/// A place that a variable of a rule stands at: a slot of a signed relation
/// in the rows that hold some constants at other slots.
///
/// Two positions of one slot are compatible when no slot holds different
/// constants in the two. A row can be read at one and written at the other
/// only then.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    /// The sign the relation is read or concluded with.
    pub sign: Sign,
    /// The relation.
    pub relation: SymbolId,
    /// The operand the variable stands at.
    pub slot: u32,
    /// For each operand of the relation, the constant the atom has there,
    /// or `None` for a variable.
    pub constants: Box<[Option<TermId>]>,
}

/// The rank of a position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rank {
    /// The position.
    pub position: Position,
    /// A bound on the number of witnesses that a value at the position
    /// rests on, one on another.
    pub rank: u32,
}

/// A proposal that the chase of the rules of a theory ends under one
/// schedule, whatever the claims.
///
/// The certificate is about every rule and every never-derive declaration
/// of the theory together. It says nothing about another set of rules, a
/// larger one included. It holds nothing about a source beside the theory,
/// so `sources` is empty.
///
/// The ranks give each position one number. A value that a rule carries
/// from its body to its head goes to no lower rank, a witness goes to a
/// higher rank than every value it is created for, and a value that is
/// written at one position is read at no lower one. By induction on the
/// rank, finitely many values reach each position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminationCertificate {
    /// The criterion.
    pub criterion: Criterion,
    /// The version of the obligations, which is [`Criterion::law`].
    pub law: u32,
    /// The identity of the rules and the never-derive declarations, which
    /// is [`PreparedTheory::program`](entailkit_ir::PreparedTheory::program).
    pub program: Digest,
    /// The name of the schedule, which is [`SCHEDULE`].
    pub schedule: Box<str>,
    /// The identities of the sources the argument reads beside the rules.
    pub sources: Box<[Digest]>,
    /// The rank of each position at which a body holds a variable that its
    /// head uses, and of each position at which a head holds a variable.
    pub ranks: Box<[Rank]>,
}

/// The first obligation that a termination certificate fails.
///
/// An entry is named by its position in the ranks and a rule by its
/// position in the theory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uncertain {
    /// The certificate is stated under another version of its criterion.
    Law {
        /// The version that is checked.
        expected: u32,
        /// The version the certificate states.
        found: u32,
    },
    /// The certificate is about other rules or never-derive declarations.
    Program {
        /// The identity of those of the theory.
        expected: Digest,
        /// The identity the certificate names.
        found: Digest,
    },
    /// The certificate is stated for another schedule.
    Schedule,
    /// The certificate rests on a source beside the rules.
    Source,
    /// An entry ranks a position that an earlier entry ranks or that no
    /// rule has.
    Position {
        /// The entry.
        entry: u32,
    },
    /// A position of a rule has no rank.
    Unranked {
        /// The rule.
        rule: u32,
    },
    /// The ranks of the positions of a rule are not in the order its
    /// variables need.
    Order {
        /// The rule.
        rule: u32,
    },
    /// A position that a rule writes has a higher rank than a compatible
    /// position that a rule reads.
    Flow {
        /// The entry of the position written.
        written: u32,
        /// The entry of the position read.
        read: u32,
    },
}

impl fmt::Display for Uncertain {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Law { expected, found } => write!(
                formatter,
                "termination certificate states version {found} of its criterion, not {expected}"
            ),
            Self::Program { expected, found } => write!(
                formatter,
                "termination certificate about program {found}, not {expected}"
            ),
            Self::Schedule => {
                formatter.write_str("termination certificate is stated for another schedule")
            }
            Self::Source => {
                formatter.write_str("termination certificate rests on a source beside the rules")
            }
            Self::Position { entry } => write!(
                formatter,
                "rank {entry} is of a repeated position or of one that no rule has"
            ),
            Self::Unranked { rule } => write!(formatter, "a position of rule {rule} has no rank"),
            Self::Order { rule } => write!(
                formatter,
                "the ranks of rule {rule} do not rise as its variables need"
            ),
            Self::Flow { written, read } => write!(
                formatter,
                "rank {written} of a written position is above rank {read} of a compatible read position"
            ),
        }
    }
}
