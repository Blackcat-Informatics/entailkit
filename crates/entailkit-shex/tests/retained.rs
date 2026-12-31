// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A retained plan is reused only when its key matches. The key binds the
//! schema's canonical form, the resolver identity and the step limit, so a
//! reuse under any other source, resolver or configuration is refused.

use entailkit_core::Digest;
use entailkit_shex::{Schema, ShapeExpr, TripleExpr, admit};

/// One shape with a constraint on each predicate, in the order named.
#[cfg(test)]
fn schema(predicates: &[&str]) -> Schema {
    let mut builder = Schema::builder();
    let root = builder.declare("root").unwrap();
    let parts = predicates
        .iter()
        .map(|&predicate| {
            let constraint = TripleExpr::Constraint {
                inverse: false,
                predicate: predicate.into(),
                value: None,
            };
            builder.triple(None, constraint).unwrap()
        })
        .collect();
    let each = builder.triple(None, TripleExpr::EachOf(parts)).unwrap();
    let definition = builder
        .expr(ShapeExpr::Shape {
            extra: Box::default(),
            expression: Some(each),
        })
        .unwrap();
    builder.define(root, definition).unwrap();
    builder.finish()
}

#[cfg(test)]
fn key(schema: &Schema, limit: u64, resolver: &[u8]) -> Digest {
    *admit(schema, limit, Digest::of(resolver), None)
        .unwrap()
        .key()
}

#[test]
fn a_key_repeats_for_the_same_schema_resolver_and_limit() {
    assert_eq!(
        key(&schema(&["p", "q"]), 100, b"a"),
        key(&schema(&["p", "q"]), 100, b"a")
    );
}

#[test]
fn a_key_changes_with_the_schema_and_with_the_order_of_its_syntax() {
    let base = key(&schema(&["p", "q"]), 100, b"a");
    assert_ne!(base, key(&schema(&["p", "r"]), 100, b"a"));
    assert_ne!(base, key(&schema(&["q", "p"]), 100, b"a"));
}

#[test]
fn a_key_changes_with_the_resolver_identity_and_with_the_limit() {
    let schema = schema(&["p", "q"]);
    let base = key(&schema, 100, b"a");
    assert_ne!(base, key(&schema, 100, b"b"));
    assert_ne!(base, key(&schema, 101, b"a"));
}
