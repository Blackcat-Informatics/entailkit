// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Node constraints and the pattern capability. The engine here handles a
//! literal expression with optional `^` and `$` anchors and the `i` flag, and
//! faults on everything else.

use entailkit_core::Digest;
use entailkit_rdf::{Literal, Term, Triple};
use entailkit_shex::{
    ExprId, NodeConstraint, NodeKind, Pattern, PatternFacet, PatternFault, Patterns, Refusal,
    Schema, ShapeExpr, admit,
};

/// An engine for literal expressions, told apart by its name.
struct Anchored(&'static str);

#[derive(Debug)]
struct Prepared {
    body: String,
    start: bool,
    end: bool,
    fold: bool,
}

impl Patterns for Anchored {
    fn identity(&self) -> Digest {
        Digest::of(self.0.as_bytes())
    }

    fn prepare(&self, source: &str, flags: &str) -> Result<Box<dyn Pattern>, PatternFault> {
        let fold = match flags {
            "" => false,
            "i" => true,
            _ => return Err(PatternFault::Unsupported),
        };
        let start = source.starts_with('^');
        let body = source.strip_prefix('^').unwrap_or(source);
        let end = body.ends_with('$');
        let body = body.strip_suffix('$').unwrap_or(body);
        if body.contains(['.', '*', '+', '?', '(', '[', '{', '|', '\\']) {
            return Err(PatternFault::Unsupported);
        }
        let body = if fold {
            body.to_lowercase()
        } else {
            body.into()
        };
        Ok(Box::new(Prepared {
            body,
            start,
            end,
            fold,
        }))
    }
}

impl Pattern for Prepared {
    fn matches(&self, value: &str) -> Result<bool, PatternFault> {
        let value = if self.fold {
            value.to_lowercase()
        } else {
            value.into()
        };
        Ok(match (self.start, self.end) {
            (true, true) => value == self.body,
            (true, false) => value.starts_with(&self.body),
            (false, true) => value.ends_with(&self.body),
            (false, false) => value.contains(&self.body),
        })
    }
}

#[cfg(test)]
fn schema(constraint: NodeConstraint) -> (Schema, ExprId) {
    let mut builder = Schema::builder();
    let shape = builder.declare("s").unwrap();
    let node = builder.expr(ShapeExpr::Node(constraint)).unwrap();
    builder.define(shape, node).unwrap();
    (builder.finish(), node)
}

#[cfg(test)]
fn patterned(source: &str, flags: &str) -> NodeConstraint {
    NodeConstraint {
        pattern: Some(PatternFacet {
            source: source.into(),
            flags: flags.into(),
        }),
        ..NodeConstraint::default()
    }
}

#[cfg(test)]
fn literal(lexical: &str) -> Term<'_> {
    Term::Literal(Literal {
        lexical,
        datatype: "http://www.w3.org/2001/XMLSchema#string",
        language: None,
        direction: None,
    })
}

/// Which of the nodes satisfy the constraint.
#[cfg(test)]
fn holds(constraint: NodeConstraint, nodes: &[Term<'_>]) -> Vec<bool> {
    let (schema, expr) = schema(constraint);
    let engine = Anchored("a");
    let plan = admit(&schema, 100, Digest::of(b"r"), Some(&engine)).unwrap();
    nodes
        .iter()
        .map(|node| plan.satisfies(expr, node).unwrap().unwrap())
        .collect()
}

#[test]
fn a_node_kind_admits_its_terms_alone() {
    let inner = Triple {
        subject: Term::Iri("s"),
        predicate: "p",
        object: Term::Iri("o"),
    };
    let nodes = [
        Term::Iri("a"),
        Term::Blank("b"),
        literal("c"),
        Term::Triple(&inner),
    ];
    let of = |kind| {
        holds(
            NodeConstraint {
                kind: Some(kind),
                ..NodeConstraint::default()
            },
            &nodes,
        )
    };
    assert_eq!(of(NodeKind::Iri), [true, false, false, false]);
    assert_eq!(of(NodeKind::Blank), [false, true, false, false]);
    assert_eq!(of(NodeKind::NonLiteral), [true, true, false, true]);
    assert_eq!(of(NodeKind::Literal), [false, false, true, false]);
}

#[test]
fn lengths_count_code_points_at_each_bound() {
    let nodes = [literal("é"), literal("éé"), literal("ééé")];
    let exact = NodeConstraint {
        length: Some(2),
        ..NodeConstraint::default()
    };
    assert_eq!(holds(exact, &nodes), [false, true, false]);
    let range = NodeConstraint {
        min_length: Some(2),
        max_length: Some(3),
        ..NodeConstraint::default()
    };
    assert_eq!(holds(range, &nodes), [false, true, true]);
}

#[test]
fn a_pattern_is_unanchored_unless_it_anchors_and_takes_its_flags() {
    let nodes = [literal("ab"), literal("xaby"), literal("AB")];
    assert_eq!(holds(patterned("ab", ""), &nodes), [true, true, false]);
    assert_eq!(holds(patterned("^ab$", ""), &nodes), [true, false, false]);
    assert_eq!(holds(patterned("^ab$", "i"), &nodes), [true, false, true]);
}

#[test]
fn a_pattern_without_an_engine_or_beyond_it_refuses_the_schema() {
    let (schema, _) = schema(patterned("a+", ""));
    let resolver = Digest::of(b"r");
    assert_eq!(
        admit(&schema, 100, resolver, None).err(),
        Some(Refusal::NoPatterns)
    );
    let engine = Anchored("a");
    assert_eq!(
        admit(&schema, 100, resolver, Some(&engine)).err(),
        Some(Refusal::Pattern {
            source: "a+".into(),
            fault: PatternFault::Unsupported,
        })
    );
}

#[test]
fn the_key_binds_the_engine_of_a_schema_that_has_a_pattern() {
    let key = |constraint, name| {
        let (schema, _) = schema(constraint);
        let engine = Anchored(name);
        *admit(&schema, 100, Digest::of(b"r"), Some(&engine))
            .unwrap()
            .key()
    };
    assert_ne!(key(patterned("a", ""), "a"), key(patterned("a", ""), "b"));
    let plain = NodeConstraint::default();
    assert_eq!(key(plain.clone(), "a"), key(plain, "b"));
}
