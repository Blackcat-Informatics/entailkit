// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Preparation of `ShEx` schemas and validation of RDF 1.2 graphs.
//!
//! A [`Schema`] stores each shape expression and each triple expression once.
//! A [`Request`] admits it as a [`Plan`]. Admission takes in the imports and
//! the external declarations, reads each expression once for each context in
//! which a shape reaches it, and refuses a schema that breaks a structural
//! requirement of `ShEx` 2.1: a dangling reference, a triple label used twice
//! or also used by a shape, an inclusion of itself, a reference cycle that
//! crosses no triple constraint, a negated reference inside a dependency
//! cycle, or a negated or `EXTRA`-forced step on a cycle of references and
//! nested shapes. It then lists the occurrences of triple expressions in each
//! shape, which are counted and paid for before they are made.
//!
//! [`Plan::validate`] checks the nodes of a map against their shapes in a
//! [`Graph`]. The graph, the actions and everything that a validation learns
//! belong to the caller and to the call. A plan keeps none of them, and the
//! package keeps no state of its own.
//!
//! Every operation charges its steps and its memory to the account of the
//! caller before it uses them, and stops when the account refuses. A stop is
//! never a verdict, also below a negation.
//!
//! No parser exists, and no evidence is produced: a report is not checked by
//! the kernel.

#![no_std]

extern crate alloc;

mod compile;
mod evaluate;
mod graph;
mod link;
mod matcher;
mod node;
mod report;
mod structure;
mod syntax;
mod work;

use alloc::borrow::Cow;
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::convert::Infallible;
use core::fmt;

use entailkit_core::{Digest, Domain, KeyWriter, bytes_of, map_bytes};
use entailkit_evidence::{Charge, Meter, Stop};
use entailkit_rdf::Term;

use compile::Body;
use work::Work;

pub use evaluate::{Actions, Inert, Interrupted, Occasion};
pub use graph::Graph;
pub use link::{Closed, Resolver};
pub use node::{
    Bound, BoundKind, Exclusion, Facet, Member, NodeConstraint, NodeKind, Pattern, PatternFacet,
    PatternFault, Patterns, Space,
};
pub use report::{Finding, Reason, ReasonId, Report, Selector, SlotCount};
pub use structure::{Dependency, StructureError};
pub use syntax::{
    Action, Builder, ExprId, Schema, SchemaError, Shape, ShapeExpr, ShapeId, TripleExpr, TripleId,
};

/// The version of the canonical form of an admission key.
const ADMISSION_VERSION: u8 = 1;

/// Why a schema is not admitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The account refused a step or some memory, or the host cancelled.
    Stopped(Stop),
    /// The resolver has no schema with the name.
    Import(Box<str>),
    /// The resolver has no definition of the external declaration.
    External(Box<str>),
    /// Two schemas define the shape in different ways.
    Conflict(Box<str>),
    /// The schema has a `pattern` facet and the host grants no engine for it.
    NoPatterns,
    /// The engine cannot prepare a `pattern` facet of the schema.
    Pattern {
        /// The expression.
        source: Box<str>,
        /// Why it is not prepared.
        fault: PatternFault,
    },
    /// The triple expression of the shape has more occurrences than a number
    /// can tell apart.
    Width(ExprId),
    /// The schema breaks structural requirements. Every violation is listed.
    Structure(Vec<StructureError>),
}

impl From<Stop> for Refusal {
    fn from(stop: Stop) -> Self {
        Self::Stopped(stop)
    }
}

/// Why a validation ends without a report. None is a verdict on a node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// The account refused a step or some memory, or the host cancelled.
    Stopped(Stop),
    /// The assignment of the triples at one node needs more states than the
    /// request admits.
    States {
        /// The most states.
        limit: u64,
    },
    /// The pattern engine gave no answer.
    Pattern {
        /// The node constraint with the pattern.
        expr: ExprId,
        /// Why.
        fault: PatternFault,
    },
    /// The node constraint depends on a literal whose value is outside the
    /// range that the library reads.
    Value(ExprId),
    /// The host could not run the action with this name.
    Interrupted(Box<str>),
    /// The choices of the triples at a node need more numbers than there are.
    Width,
    /// The plan contradicts itself. This is a defect of the library.
    Invariant,
}

impl From<Stop> for Fault {
    fn from(stop: Stop) -> Self {
        Self::Stopped(stop)
    }
}

/// What a schema is admitted under.
#[derive(Clone, Copy)]
pub struct Request<'r> {
    /// Supplies the imports and the external declarations.
    pub resolver: &'r dyn Resolver,
    /// The regular expression engine for `pattern` facets.
    pub patterns: Option<&'r dyn Patterns>,
    /// The most states that the assignment of the triples at one node may
    /// enter. A state is one prefix of an assignment. Only a triple that two
    /// constraints could take enters a search: two constraints on one
    /// predicate and direction, or a loop that a forward and an inverse
    /// constraint both name. A match that follows a failed action counts its
    /// states anew.
    pub states: u64,
}

impl fmt::Debug for Request<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Request")
            .field("resolver", &self.resolver.identity())
            .field("patterns", &self.patterns.map(Patterns::identity))
            .field("states", &self.states)
            .finish()
    }
}

impl Default for Request<'_> {
    /// No import, no external declaration, no pattern and 200,000 states.
    fn default() -> Self {
        Self {
            resolver: &Closed,
            patterns: None,
            states: 200_000,
        }
    }
}

impl Request<'_> {
    /// The identity of the plan of a schema under this request. It binds the
    /// digest of the schema, the identities of the resolver and the pattern
    /// engine, and the limit on states. It resolves nothing.
    ///
    /// The walk of the schema is not charged to an account. Admission charges
    /// the same walk, so a host that needs the key of an admitted plan reads
    /// [`Plan::key`] instead.
    #[must_use]
    pub fn key(&self, schema: &Schema) -> Digest {
        match self.key_with::<Infallible>(schema, &mut || Ok(())) {
            Ok(digest) => digest,
            Err(never) => match never {},
        }
    }

    /// The identity of the plan, with each element of the schema that the walk
    /// visits charged through `step`.
    fn key_with<E>(
        &self,
        schema: &Schema,
        step: &mut dyn FnMut() -> Result<(), E>,
    ) -> Result<Digest, E> {
        let mut key = KeyWriter::digesting(Domain::Admission, ADMISSION_VERSION);
        key.digest(&schema.digest_with(step)?);
        key.digest(&self.resolver.identity()).uint(self.states);
        match self.patterns {
            Some(patterns) => key.uint(1).digest(&patterns.identity()),
            None => key.uint(0),
        };
        Ok(key.sum())
    }

    /// Admits a schema.
    ///
    /// The imports are resolved first, then the external declarations, and
    /// then the patterns are prepared, each in the order of the schema. The
    /// memory of the plan stays held in the account, and
    /// [`Plan::memory`] states it. The key is the first walk of the schema, and
    /// each element of it is charged.
    ///
    /// # Errors
    ///
    /// Returns a [`Refusal`]. Nothing of the schema is then usable, and the
    /// account holds no memory of the admission.
    pub fn admit<'a>(
        &self,
        schema: &'a Schema,
        meter: &mut dyn Meter,
    ) -> Result<Plan<'a>, Refusal> {
        meter.attribute(Charge::Admission);
        let mut work = Work::new(meter);
        let key = self.key_with(schema, &mut || work.step())?;
        let schema = link::link(schema, self.resolver, &mut work)?;
        let analysis = structure::analyze(&schema, &mut work)?;
        let (bodies, compiled) = compile::compile(&schema, &analysis, &mut work)?;
        let patterns = self.prepare(&schema, &mut work)?;
        work.steps(schema.labels.len())?;
        work.hold(bytes_of::<ShapeId>(schema.labels.len()))?;
        let mut labels: Vec<ShapeId> = (0..schema.labels.len()).map(ShapeId).collect();
        labels.sort_unstable_by_key(|shape| schema.labels.get(shape.0));
        let owned = match &schema {
            Cow::Owned(schema) => schema.memory(),
            Cow::Borrowed(_) => 0,
        };
        let shapes = bytes_of::<(ShapeId, ShapeId, bool)>(labels.len());
        let memory = [
            owned,
            compiled,
            shapes,
            bytes_of::<Dependency>(analysis.dependencies.len()),
            bytes_of::<bool>(analysis.cyclic.len()),
            map_bytes::<(ExprId, Box<dyn Pattern>)>(patterns.len()),
        ];
        let memory = work.end(memory.into_iter().fold(0, u64::saturating_add));
        Ok(Plan {
            schema,
            dependencies: analysis.dependencies,
            order: analysis.order,
            recursive: analysis.recursive,
            cyclic: analysis.cyclic,
            labels,
            bodies,
            patterns,
            states: self.states,
            key,
            memory,
        })
    }

    /// Prepares each pattern facet of a schema.
    fn prepare(
        &self,
        schema: &Schema,
        work: &mut Work<'_>,
    ) -> Result<BTreeMap<ExprId, Box<dyn Pattern>>, Refusal> {
        let mut prepared = BTreeMap::new();
        for (at, expr) in schema.exprs.iter().enumerate() {
            work.step()?;
            let ShapeExpr::Node(NodeConstraint {
                pattern: Some(facet),
                ..
            }) = expr
            else {
                continue;
            };
            let engine = self.patterns.ok_or(Refusal::NoPatterns)?;
            let pattern = engine.prepare(&facet.source, &facet.flags);
            let pattern = pattern.map_err(|fault| Refusal::Pattern {
                source: facet.source.clone(),
                fault,
            })?;
            work.enter::<(ExprId, Box<dyn Pattern>)>(prepared.len())?;
            prepared.insert(ExprId(at), pattern);
        }
        Ok(prepared)
    }
}

/// An admitted schema, prepared for any number of validations.
///
/// It borrows the schema, or owns the one that results when the schema takes
/// in others. What the host prepares for a pattern counts in no memory here.
#[derive(Debug)]
pub struct Plan<'a> {
    schema: Cow<'a, Schema>,
    dependencies: Vec<Dependency>,
    order: Vec<ShapeId>,
    recursive: Vec<bool>,
    /// Whether each shape expression lies on a cycle of references and nested
    /// shapes.
    cyclic: Vec<bool>,
    /// The shapes, sorted by label.
    labels: Vec<ShapeId>,
    /// The body of each shape expression that has a neighbourhood.
    bodies: Vec<Option<Body>>,
    patterns: BTreeMap<ExprId, Box<dyn Pattern>>,
    states: u64,
    key: Digest,
    memory: u64,
}

impl Plan<'_> {
    /// The [identity](Request::key) of the plan.
    #[must_use]
    pub const fn key(&self) -> &Digest {
        &self.key
    }

    /// Whether the plan is the one that a request would give for a schema.
    /// A plan that serves neither changed input nor changed policy is reused
    /// only after this test. The walk of the schema is not charged, as
    /// [`Request::key`] states.
    #[must_use]
    pub fn serves(&self, request: &Request<'_>, schema: &Schema) -> bool {
        self.key == request.key(schema)
    }

    /// The bytes that stay held in the account of the admission. The caller
    /// gives them back when it drops the plan.
    #[must_use]
    pub const fn memory(&self) -> u64 {
        self.memory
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

    /// The occurrences of triple expressions, over every shape.
    #[must_use]
    pub fn occurrences(&self) -> usize {
        let bodies = self.bodies.iter().flatten();
        bodies.map(|body| body.occurrences.len()).sum()
    }

    /// The occurrences of triple constraints, over every shape.
    #[must_use]
    pub fn slots(&self) -> usize {
        let bodies = self.bodies.iter().flatten();
        bodies.map(|body| body.slots.len()).sum()
    }

    /// The schema that the plan admits, with everything that it takes in. The
    /// ids of a report are those of this schema.
    #[must_use]
    pub fn schema(&self) -> &Schema {
        &self.schema
    }

    /// Checks each node of a map against its shape, in order.
    ///
    /// The start actions run once, before the first node. When one fails, no
    /// node conforms. When an action of a triple expression fails, the triples
    /// are matched in another way. When no match is left, the reason is the
    /// first action that failed in a match. When there was no match at all, it
    /// is the triple that the shape refuses, or else the counts of the triples.
    /// A result that is settled for a node and a declared shape is kept for the
    /// rest of the call, and so is one for a shape expression on a cycle of
    /// references and nested shapes. A node that the graph does not hold has no
    /// triples.
    ///
    /// # Errors
    ///
    /// Returns a [`Fault`], with no finding, when the validation does not
    /// finish. The account then holds no memory of it.
    pub fn validate<'g>(
        &self,
        graph: &Graph<'g>,
        map: &[(Term<'g>, Selector<'g>)],
        actions: &mut dyn Actions,
        meter: &mut dyn Meter,
    ) -> Result<Report<'g>, Fault> {
        evaluate::validate(self, graph, map, actions, meter)
    }

    /// The declared shape with a label.
    fn shape(&self, label: &str) -> Option<ShapeId> {
        let of = |shape: &ShapeId| self.schema.label(*shape).unwrap_or_default().cmp(label);
        let at = self.labels.binary_search_by(of).ok()?;
        self.labels.get(at).copied()
    }

    /// Whether the shape expression lies on a cycle of references and nested
    /// shapes.
    fn cyclic(&self, expr: ExprId) -> bool {
        self.cyclic.get(expr.0) == Some(&true)
    }

    fn body(&self, expr: ExprId) -> Option<&Body> {
        self.bodies.get(expr.0)?.as_ref()
    }

    fn pattern(&self, expr: ExprId) -> Option<&dyn Pattern> {
        self.patterns.get(&expr).map(Box::as_ref)
    }

    const fn states(&self) -> u64 {
        self.states
    }
}
