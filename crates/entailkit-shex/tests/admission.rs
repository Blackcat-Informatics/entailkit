// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Admission of a schema by its inclusions. A diamond of inclusions has
//! exponentially many paths, so an admission that expanded them would exceed
//! any fixed limit. Admission must charge work linear in the schema.

use entailkit_core::Digest;
use entailkit_shex::{Refusal, Schema, SchemaError, ShapeId, admit};

/// Shapes in layers of two, where each shape includes both shapes of the next
/// layer. The last layer includes nothing. Returns the schema.
#[cfg(test)]
fn diamond(layers: usize) -> Schema {
    let mut builder = Schema::builder();
    let mut layer: Vec<ShapeId> = Vec::new();
    for depth in 0..layers {
        let next: Vec<ShapeId> = (0..2)
            .map(|side| builder.shape(&format!("s{depth}_{side}")).unwrap())
            .collect();
        for &from in &layer {
            for &to in &next {
                builder.include(from, to).unwrap();
            }
        }
        layer = next;
    }
    builder.finish()
}

#[test]
fn a_diamond_of_sixty_layers_is_admitted_in_linear_work() {
    let schema = diamond(60);
    let plan = admit(&schema, 1_000, Digest::of(b"resolver")).expect("admitted");
    assert_eq!(plan.shapes(), 120);
    assert_eq!(plan.inclusions(), 2 * 2 * 59);
    assert_eq!(plan.steps(), (120 + 2 * 2 * 59) as u64);
    assert_eq!(plan.cycles(), 0);
}

#[test]
fn work_above_the_limit_is_refused_with_the_limit() {
    let schema = diamond(60);
    let steps = admit(&schema, u64::MAX, Digest::of(b"resolver"))
        .expect("admitted")
        .steps();
    assert_eq!(
        admit(&schema, steps - 1, Digest::of(b"resolver")).err(),
        Some(Refusal::Steps { limit: steps - 1 })
    );
    assert!(admit(&schema, steps, Digest::of(b"resolver")).is_ok());
}

#[test]
fn a_chain_of_two_hundred_thousand_shapes_is_admitted_without_recursion() {
    let mut builder = Schema::builder();
    let mut previous = builder.shape("c0").unwrap();
    for index in 1..200_000 {
        let next = builder.shape(&format!("c{index}")).unwrap();
        builder.include(previous, next).unwrap();
        previous = next;
    }
    let schema = builder.finish();
    let plan = admit(&schema, u64::MAX, Digest::of(b"resolver")).expect("admitted");
    assert_eq!(plan.shapes(), 200_000);
    assert_eq!(plan.cycles(), 0);
}

#[test]
fn a_cycle_is_admitted_and_counted() {
    let mut builder = Schema::builder();
    let a = builder.shape("a").unwrap();
    let b = builder.shape("b").unwrap();
    builder.include(a, b).unwrap();
    builder.include(b, a).unwrap();
    let schema = builder.finish();
    let plan = admit(&schema, 100, Digest::of(b"resolver")).expect("admitted");
    assert_eq!(plan.cycles(), 1);
}

#[test]
fn a_repeated_label_and_an_unknown_shape_are_refused() {
    let mut builder = Schema::builder();
    let a = builder.shape("a").unwrap();
    assert!(matches!(
        builder.shape("a"),
        Err(SchemaError::DuplicateLabel(label)) if &*label == "a"
    ));
    let mut elsewhere = Schema::builder();
    elsewhere.shape("y").unwrap();
    let other = elsewhere.shape("z").unwrap();
    assert_eq!(
        builder.include(a, other),
        Err(SchemaError::UnknownShape(other))
    );
}
