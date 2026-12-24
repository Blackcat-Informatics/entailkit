// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Semantic selections, envelopes and capability records.
//!
//! A [`Selection`] chooses one alternative for each [`Facet`] of the
//! semantic contract. [`Selection::resolve`] checks that the choices are
//! compatible and that an implementation exists for each, and returns the
//! [`Contract`] with its identity. Every alternative the design names is
//! registered with a [`Status`], and selecting one that has no
//! implementation is a typed refusal.
//!
//! [`Envelopes`] bound one attempt, and a [`HostGrant`] is the upper
//! boundary a host sets. A request broader than the grant is refused and
//! never narrowed silently.

#![no_std]

extern crate alloc;

mod capabilities;
mod envelope;
mod error;
mod facets;
mod selection;

pub use capabilities::{Capabilities, Operation};
pub use envelope::{
    ConstraintKind, Envelopes, EpistemicEnvelope, HardConstraint, HostGrant, ResourceEnvelope,
    ScopeGrant, ValueEnvelope,
};
pub use error::{ContractError, Incompatibility};
pub use facets::{
    Assurance, Change, Consequence, Context, Descriptor, Equality, Evolution, Facet, Grading,
    Models, Negation, Status, Structure, Syntax, Truth, alternatives,
};
pub use selection::{ClosureKey, Contract, Selection};
