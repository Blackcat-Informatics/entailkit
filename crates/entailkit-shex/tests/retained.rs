// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A retained plan is reused only when its key matches. The key binds the
//! schema's canonical form, the resolver identity and the step limit, so a
//! reuse under any other source, resolver or configuration is refused.

use entailkit_core::Digest;
use entailkit_shex::{Schema, admit};

/// A root that includes two leaves, `b` and `c`, in the order named.
#[cfg(test)]
fn schema(first: &str, second: &str) -> Schema {
    let mut builder = Schema::builder();
    let root = builder.shape("a").unwrap();
    let left = builder.shape("b").unwrap();
    let right = builder.shape("c").unwrap();
    let (x, y) = match (first, second) {
        ("b", "c") => (left, right),
        _ => (right, left),
    };
    builder.include(root, x).unwrap();
    builder.include(root, y).unwrap();
    builder.finish()
}

#[test]
fn a_key_repeats_for_the_same_schema_resolver_and_limit() {
    let resolver = Digest::of(b"resolver-a");
    let first = schema("b", "c");
    let again = schema("b", "c");
    let key = *admit(&first, 100, resolver).unwrap().key();
    assert_eq!(key, *admit(&again, 100, resolver).unwrap().key());
}

#[test]
fn a_key_changes_when_the_schema_changes() {
    let resolver = Digest::of(b"resolver-a");
    let key = *admit(&schema("b", "c"), 100, resolver).unwrap().key();
    let mut other = Schema::builder();
    let root = other.shape("a").unwrap();
    let leaf = other.shape("b").unwrap();
    other.shape("c").unwrap();
    other.include(root, leaf).unwrap();
    let other = other.finish();
    assert_ne!(key, *admit(&other, 100, resolver).unwrap().key());
}

#[test]
fn a_key_changes_when_the_resolver_identity_changes() {
    let schema = schema("b", "c");
    let key = *admit(&schema, 100, Digest::of(b"resolver-a"))
        .unwrap()
        .key();
    let other = *admit(&schema, 100, Digest::of(b"resolver-b"))
        .unwrap()
        .key();
    assert_ne!(key, other);
}

#[test]
fn a_key_changes_when_the_step_limit_changes() {
    let schema = schema("b", "c");
    let resolver = Digest::of(b"resolver-a");
    let key = *admit(&schema, 100, resolver).unwrap().key();
    assert_ne!(key, *admit(&schema, 101, resolver).unwrap().key());
}

#[test]
fn reordered_inclusions_change_the_key_because_they_change_the_plan_order() {
    let resolver = Digest::of(b"resolver-a");
    let first = schema("b", "c");
    let second = schema("c", "b");
    let ordered = admit(&first, 100, resolver).unwrap();
    let reversed = admit(&second, 100, resolver).unwrap();
    assert_ne!(ordered.order(), reversed.order());
    assert_ne!(ordered.key(), reversed.key());
}
