// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Schema admission for `ShEx`.
//!
//! [`admit`] reads a [`Schema`] once for each declared shape and context,
//! with an explicit stack, and derives the dependencies between shapes. It
//! refuses a schema that breaks a structural requirement of `ShEx` 2.1: a
//! dangling reference, a triple label used twice or also used by a shape, a
//! reference cycle that crosses no triple constraint, or a negated reference
//! inside a dependency cycle. Inclusions are never expanded into new syntax.

#![no_std]

extern crate alloc;

mod structure;
mod syntax;

use alloc::vec::Vec;

use entailkit_core::{Digest, Domain, KeyWriter};

pub use structure::{Dependency, StructureError};
pub use syntax::{Builder, ExprId, Schema, SchemaError, ShapeExpr, ShapeId, TripleExpr, TripleId};

/// The version of the canonical form of an admission key.
const ADMISSION_VERSION: u8 = 1;

/// Why a schema is not admitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Admission needs more steps than the limit.
    Steps {
        /// The limit that the work exceeded.
        limit: u64,
    },
    /// The schema breaks structural requirements. Every violation is listed.
    Structure(Vec<StructureError>),
}

/// An admitted schema with its dependencies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan<'a> {
    schema: &'a Schema,
    dependencies: Vec<Dependency>,
    order: Vec<ShapeId>,
    recursive: Vec<bool>,
    steps: u64,
    key: Digest,
}

impl<'a> Plan<'a> {
    /// The identity under which the plan may be reused. It binds the schema's
    /// digest, the resolver identity and the step limit. A plan kept beyond
    /// this admission serves only a request whose key is equal.
    #[must_use]
    pub const fn key(&self) -> &Digest {
        &self.key
    }

    /// The dependencies between shapes, by declaring shape.
    #[must_use]
    pub fn dependencies(&self) -> &[Dependency] {
        &self.dependencies
    }

    /// The shapes, each after every shape it depends on outside its own cycle.
    #[must_use]
    pub fn order(&self) -> &[ShapeId] {
        &self.order
    }

    /// Whether the shape depends on itself, directly or through other shapes.
    #[must_use]
    pub fn recursive(&self, shape: ShapeId) -> bool {
        self.recursive.get(shape.0) == Some(&true)
    }

    /// The steps that admission charged: one for each expression read in a
    /// context, one for each dependency and one for each step of the search
    /// for cycles.
    #[must_use]
    pub const fn steps(&self) -> u64 {
        self.steps
    }

    /// The schema that the plan admits.
    #[must_use]
    pub const fn schema(&self) -> &'a Schema {
        self.schema
    }
}

/// Admits a schema, charging at most `limit` steps.
///
/// `resolver` identifies whatever declares the schema's external parts; it
/// enters the plan's [key](Plan::key) with the schema's digest and `limit`.
/// The key reads the schema once more, in time linear in its size, and that
/// read charges no steps.
///
/// # Errors
///
/// Returns [`Refusal::Steps`] when the work would exceed `limit`, and
/// [`Refusal::Structure`] when the schema breaks a structural requirement.
pub fn admit(schema: &Schema, limit: u64, resolver: Digest) -> Result<Plan<'_>, Refusal> {
    let mut meter = Meter { steps: 0, limit };
    let analysis = structure::analyze(schema, &mut meter)?;
    let mut key = KeyWriter::digesting(Domain::Admission, ADMISSION_VERSION);
    key.digest(&schema.digest()).digest(&resolver).uint(limit);
    Ok(Plan {
        schema,
        dependencies: analysis.dependencies,
        order: analysis.order,
        recursive: analysis.recursive,
        steps: meter.steps,
        key: key.sum(),
    })
}

/// The steps charged so far and the most that may be charged.
struct Meter {
    steps: u64,
    limit: u64,
}

impl Meter {
    /// Charges one step.
    fn step(&mut self) -> Result<(), Refusal> {
        if self.steps >= self.limit {
            return Err(Refusal::Steps { limit: self.limit });
        }
        self.steps += 1;
        Ok(())
    }
}
