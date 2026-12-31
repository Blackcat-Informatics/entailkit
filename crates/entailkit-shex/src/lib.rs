// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Schema admission for `ShEx`.
//!
//! A [`Schema`] names its shapes and the shapes each one includes. [`admit`]
//! walks those inclusions once, with an explicit stack, and charges one step
//! for each inclusion read and each shape reached. The inclusions are not
//! expanded, so the work is linear in the size of the schema, however many
//! paths the inclusions form.

#![no_std]

extern crate alloc;

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use entailkit_core::{Digest, Domain, KeyWriter};

/// The version of the canonical form of a schema.
const SCHEMA_VERSION: u8 = 1;
/// The version of the canonical form of an admission key.
const ADMISSION_VERSION: u8 = 1;

/// The position of a shape in its schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShapeId(u32);

/// A schema: labelled shapes and the inclusions between them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schema {
    labels: Box<[Box<str>]>,
    inclusions: Box<[Box<[ShapeId]>]>,
}

impl Schema {
    /// A builder of a schema.
    #[must_use]
    pub const fn builder() -> Builder {
        Builder {
            labels: Vec::new(),
            ids: BTreeMap::new(),
            inclusions: Vec::new(),
        }
    }

    /// The SHA-256 digest of the schema's canonical form: each shape's label
    /// and inclusions, in the order the shapes and inclusions were added.
    /// Both orders are part of the form, because an admission's order follows
    /// them.
    #[must_use]
    pub fn digest(&self) -> Digest {
        let mut key = KeyWriter::digesting(Domain::Schema, SCHEMA_VERSION);
        key.uint(self.labels.len() as u64);
        for (label, edges) in self.labels.iter().zip(&self.inclusions) {
            key.text(label).uint(edges.len() as u64);
            for edge in edges {
                key.uint(u64::from(edge.0));
            }
        }
        key.sum()
    }
}

/// Builds a [`Schema`] one shape and one inclusion at a time.
#[derive(Debug, Default)]
pub struct Builder {
    labels: Vec<Box<str>>,
    ids: BTreeMap<Box<str>, ShapeId>,
    inclusions: Vec<Vec<ShapeId>>,
}

impl Builder {
    /// Adds a shape with a label that no other shape has.
    ///
    /// # Errors
    ///
    /// Returns [`SchemaError::DuplicateLabel`] when a shape has the label.
    pub fn shape(&mut self, label: &str) -> Result<ShapeId, SchemaError> {
        if self.ids.contains_key(label) {
            return Err(SchemaError::DuplicateLabel(label.into()));
        }
        let id = ShapeId(u32::try_from(self.labels.len()).unwrap_or(u32::MAX));
        self.labels.push(label.into());
        self.ids.insert(label.into(), id);
        self.inclusions.push(Vec::new());
        Ok(id)
    }

    /// Records that the shape `from` includes the shape `to`.
    ///
    /// # Errors
    ///
    /// Returns [`SchemaError::UnknownShape`] for an id that this builder did
    /// not issue.
    pub fn include(&mut self, from: ShapeId, to: ShapeId) -> Result<(), SchemaError> {
        let known = |id: ShapeId| {
            usize::try_from(id.0)
                .ok()
                .filter(|&at| at < self.labels.len())
        };
        for id in [from, to] {
            if known(id).is_none() {
                return Err(SchemaError::UnknownShape(id));
            }
        }
        if let Some(list) = known(from).and_then(|at| self.inclusions.get_mut(at)) {
            list.push(to);
        }
        Ok(())
    }

    /// The schema built so far.
    #[must_use]
    pub fn finish(self) -> Schema {
        Schema {
            labels: self.labels.into_iter().collect(),
            inclusions: self
                .inclusions
                .into_iter()
                .map(Vec::into_boxed_slice)
                .collect(),
        }
    }
}

/// A rejected schema construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchemaError {
    /// A shape with this label already exists.
    DuplicateLabel(Box<str>),
    /// The id was not issued by this builder.
    UnknownShape(ShapeId),
}

/// Why a schema is not admitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Admission needs more steps than the limit.
    Steps {
        /// The limit that the work exceeded.
        limit: u64,
    },
}

/// A schema admitted with the work its inclusions need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan<'a> {
    schema: &'a Schema,
    order: Vec<ShapeId>,
    cycles: u64,
    steps: u64,
    key: Digest,
}

impl Plan<'_> {
    /// The identity under which the plan may be reused. It binds the schema's
    /// digest, the resolver identity and the step limit. A plan kept beyond
    /// this admission serves only a request whose key is equal.
    #[must_use]
    pub const fn key(&self) -> &Digest {
        &self.key
    }

    /// The number of shapes of the schema.
    #[must_use]
    pub const fn shapes(&self) -> usize {
        self.schema.labels.len()
    }

    /// The number of inclusions of the schema, each counted once.
    #[must_use]
    pub fn inclusions(&self) -> usize {
        self.schema.inclusions.iter().map(|list| list.len()).sum()
    }

    /// The shapes in the order their inclusions were completed.
    #[must_use]
    pub fn order(&self) -> &[ShapeId] {
        &self.order
    }

    /// The inclusions that lead back to a shape still being admitted.
    #[must_use]
    pub const fn cycles(&self) -> u64 {
        self.cycles
    }

    /// The steps that admission charged: one for each inclusion read and one
    /// for each shape reached.
    #[must_use]
    pub const fn steps(&self) -> u64 {
        self.steps
    }

    /// The schema that the plan admits.
    #[must_use]
    pub const fn schema(&self) -> &Schema {
        self.schema
    }
}

/// Admits a schema, charging at most `limit` steps.
///
/// Every shape is reached from some start, so each inclusion is read once.
/// `resolver` identifies whatever declares the schema's external parts; it
/// enters the plan's [key](Plan::key) with the schema's digest and `limit`.
/// The key reads the schema once more, in time linear in its size, and that
/// read charges no steps.
///
/// # Errors
///
/// Returns [`Refusal::Steps`] when the work would exceed `limit`.
pub fn admit(schema: &Schema, limit: u64, resolver: Digest) -> Result<Plan<'_>, Refusal> {
    const UNSEEN: u8 = 0;
    const OPEN: u8 = 1;
    const DONE: u8 = 2;
    let count = schema.labels.len();
    let mut state = alloc::vec![UNSEEN; count];
    let mut order = Vec::with_capacity(count);
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut cycles = 0_u64;
    let mut steps = 0_u64;
    for start in 0..count {
        if state[start] != UNSEEN {
            continue;
        }
        state[start] = OPEN;
        steps = charge(steps, 1, limit)?;
        stack.push((start, 0));
        while let Some(&(node, next)) = stack.last() {
            let edges = &schema.inclusions[node];
            if let Some(&target) = edges.get(next) {
                if let Some(top) = stack.last_mut() {
                    top.1 += 1;
                }
                steps = charge(steps, 1, limit)?;
                let target = usize::try_from(target.0).unwrap_or(usize::MAX);
                match state.get(target).copied() {
                    Some(UNSEEN) => {
                        state[target] = OPEN;
                        steps = charge(steps, 1, limit)?;
                        stack.push((target, 0));
                    }
                    Some(OPEN) => cycles += 1,
                    _ => {}
                }
            } else {
                stack.pop();
                state[node] = DONE;
                order.push(ShapeId(u32::try_from(node).unwrap_or(u32::MAX)));
            }
        }
    }
    let mut key = KeyWriter::digesting(Domain::Admission, ADMISSION_VERSION);
    key.digest(&schema.digest()).digest(&resolver).uint(limit);
    Ok(Plan {
        schema,
        order,
        cycles,
        steps,
        key: key.sum(),
    })
}

/// Adds the cost of some work to the steps, refusing a total above the limit.
const fn charge(steps: u64, cost: u64, limit: u64) -> Result<u64, Refusal> {
    let total = steps.saturating_add(cost);
    if total > limit {
        Err(Refusal::Steps { limit })
    } else {
        Ok(total)
    }
}
