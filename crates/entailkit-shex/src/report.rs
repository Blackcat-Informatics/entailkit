// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The result of a validation. Reasons refer to one another by id, so a
//! report of any depth is dropped without recursion.

use alloc::boxed::Box;
use alloc::vec::Vec;

use entailkit_rdf::Term;

use crate::node::Facet;
use crate::syntax::{ExprId, TripleId};

/// The shape that a node is checked against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selector<'a> {
    /// The start of the schema.
    Start,
    /// The declared shape with this label.
    Shape(&'a str),
}

/// The result for one node of a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Finding<'a> {
    /// The node.
    pub node: Term<'a>,
    /// The shape that was asked for.
    pub shape: Selector<'a>,
    /// Why the node does not conform, or `None` when it does.
    pub reason: Option<ReasonId>,
}

impl Finding<'_> {
    /// Whether the node conforms to the shape.
    #[must_use]
    pub const fn conforms(&self) -> bool {
        self.reason.is_none()
    }
}

/// A reason of a [`Report`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReasonId(pub(crate) usize);

/// The triples that the slot of a constraint could be asked to take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotCount {
    /// The constraint.
    pub constraint: TripleId,
    /// The triples at the node with its predicate and direction.
    pub triples: u64,
}

/// Why a node does not conform. The ids are those of the schema that the
/// plan [holds](crate::Plan::schema).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason<'a> {
    /// The schema has no start, or no shape with the label.
    Unselected,
    /// A start action failed, so no node was checked.
    Start,
    /// The node breaks a node constraint.
    Node {
        /// The node.
        node: Term<'a>,
        /// The constraint.
        expr: ExprId,
        /// The first part of it that the node breaks.
        facet: Facet,
    },
    /// No part of a disjunction holds. The reasons follow its parts.
    Alternatives(Box<[ReasonId]>),
    /// The part of the negation holds.
    Negated(ExprId),
    /// A triple leaves the node with a predicate that no forward constraint
    /// names, and the shape is closed or names the predicate only in an
    /// inverse constraint without listing it as `EXTRA`.
    Closed {
        /// The node.
        node: Term<'a>,
        /// The predicate.
        predicate: &'a str,
    },
    /// A constraint names the predicate of a triple, and its value satisfies
    /// none that does.
    Unmatched {
        /// The node.
        node: Term<'a>,
        /// The first constraint with the predicate and the direction.
        constraint: TripleId,
        /// The node at the other end of the triple.
        value: Term<'a>,
        /// Why the value fails the last such constraint.
        because: Option<ReasonId>,
    },
    /// The triples at the node do not meet the numbers that the triple
    /// expression asks for.
    Cardinality {
        /// The node.
        node: Term<'a>,
        /// The shape.
        shape: ExprId,
        /// The triples for each constraint, one entry for each time that it
        /// occurs.
        slots: Box<[SlotCount]>,
        /// Why the last value that failed a constraint did.
        because: Option<ReasonId>,
    },
    /// A semantic action failed.
    Action {
        /// The node.
        node: Term<'a>,
        /// The name of the action.
        name: Box<str>,
    },
}

/// The findings of a validation, in the order of its map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report<'a> {
    pub(crate) findings: Vec<Finding<'a>>,
    pub(crate) reasons: Vec<Reason<'a>>,
    pub(crate) memory: u64,
}

impl<'a> Report<'a> {
    /// One finding for each node of the map, in its order.
    #[must_use]
    pub fn findings(&self) -> &[Finding<'a>] {
        &self.findings
    }

    /// Whether every node conforms.
    #[must_use]
    pub fn conforms(&self) -> bool {
        self.findings.iter().all(Finding::conforms)
    }

    /// A reason that a finding or another reason names.
    #[must_use]
    pub fn reason(&self, id: ReasonId) -> Option<&Reason<'a>> {
        self.reasons.get(id.0)
    }

    /// The bytes that stay held in the account of the validation. The caller
    /// gives them back when it drops the report.
    #[must_use]
    pub const fn memory(&self) -> u64 {
        self.memory
    }
}
