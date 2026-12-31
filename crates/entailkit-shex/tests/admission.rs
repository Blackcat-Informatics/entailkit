// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Admission of a schema. Shared syntax has exponentially many occurrences,
//! so an admission that expanded them would exceed any fixed limit. The
//! structural requirements depend on the context of each reference.

use entailkit_core::Digest;
use entailkit_shex::{
    Builder, ExprId, Plan, Refusal, Schema, SchemaError, ShapeExpr, ShapeId, StructureError,
    TripleExpr, TripleId, admit,
};

#[cfg(test)]
fn admitted(schema: &Schema) -> Result<Plan<'_>, Refusal> {
    admit(schema, u64::MAX, Digest::of(b"resolver"), None)
}

#[cfg(test)]
fn violations(schema: &Schema) -> Vec<StructureError> {
    match admitted(schema) {
        Err(Refusal::Structure(violations)) => violations,
        other => panic!("expected violations, got {other:?}"),
    }
}

#[cfg(test)]
fn reference(builder: &mut Builder, to: ShapeId) -> ExprId {
    builder.expr(ShapeExpr::Ref(to)).unwrap()
}

#[cfg(test)]
fn constraint(builder: &mut Builder, value: ExprId, inverse: bool) -> TripleId {
    let triple = TripleExpr::Constraint {
        inverse,
        predicate: "p".into(),
        value: Some(value),
    };
    builder.triple(None, triple).unwrap()
}

#[cfg(test)]
fn shape(builder: &mut Builder, extra: &[&str], expression: TripleId) -> ExprId {
    let shape = ShapeExpr::Shape {
        extra: extra.iter().map(|&predicate| predicate.into()).collect(),
        expression: Some(expression),
    };
    builder.expr(shape).unwrap()
}

/// One shape `s` whose only triple constraint refers back to it, with the
/// reference, the `EXTRA` list and the direction chosen by the caller.
#[cfg(test)]
fn recursive(negations: usize, extra: &[&str], inverse: bool) -> Schema {
    let mut builder = Schema::builder();
    let s = builder.declare("s").unwrap();
    let mut value = reference(&mut builder, s);
    for _ in 0..negations {
        value = builder.expr(ShapeExpr::Not(value)).unwrap();
    }
    let triple = constraint(&mut builder, value, inverse);
    let definition = shape(&mut builder, extra, triple);
    builder.define(s, definition).unwrap();
    builder.finish()
}

#[test]
fn shared_syntax_is_read_once_in_linear_work() {
    let mut builder = Schema::builder();
    let s = builder.declare("s").unwrap();
    let leaf = builder.declare("leaf").unwrap();
    let empty = builder
        .expr(ShapeExpr::Shape {
            extra: Box::default(),
            expression: None,
        })
        .unwrap();
    builder.define(leaf, empty).unwrap();
    let mut expr = reference(&mut builder, leaf);
    for _ in 0..60 {
        expr = builder.expr(ShapeExpr::And([expr, expr].into())).unwrap();
    }
    builder.define(s, expr).unwrap();
    let schema = builder.finish();
    let plan = admit(&schema, 1_000, Digest::of(b"resolver"), None).expect("admitted");
    assert_eq!(plan.dependencies().len(), 1);
    assert_eq!(plan.order(), [leaf, s]);
    assert!(!plan.recursive(s));
}

#[test]
fn a_limit_one_below_the_work_refuses_it() {
    let schema = recursive(0, &[], false);
    let steps = admitted(&schema).expect("admitted").steps();
    let resolver = Digest::of(b"resolver");
    assert_eq!(
        admit(&schema, steps - 1, resolver, None).err(),
        Some(Refusal::Steps { limit: steps - 1 })
    );
    assert!(admit(&schema, steps, resolver, None).is_ok());
}

#[test]
fn a_long_chain_of_references_needs_no_recursion() {
    let mut builder = Schema::builder();
    let shapes: Vec<ShapeId> = (0..100_000)
        .map(|at| builder.declare(&format!("s{at}")).unwrap())
        .collect();
    for pair in shapes.windows(2) {
        let next = reference(&mut builder, pair[1]);
        builder.define(pair[0], next).unwrap();
    }
    let empty = builder
        .expr(ShapeExpr::Shape {
            extra: Box::default(),
            expression: None,
        })
        .unwrap();
    builder.define(shapes[shapes.len() - 1], empty).unwrap();
    let schema = builder.finish();
    let plan = admitted(&schema).expect("admitted");
    assert_eq!(plan.order().first(), shapes.last());
    assert_eq!(plan.order().last(), shapes.first());
}

#[test]
fn recursion_through_a_triple_constraint_is_admitted() {
    let schema = recursive(0, &[], false);
    let plan = admitted(&schema).expect("admitted");
    assert!(plan.recursive(plan.dependencies()[0].from));
    assert!(!plan.dependencies()[0].reference_only);
}

#[test]
fn a_reference_cycle_across_no_constraint_is_refused() {
    let mut builder = Schema::builder();
    let first = builder.declare("first").unwrap();
    let second = builder.declare("second").unwrap();
    let to_second = reference(&mut builder, second);
    let to_first = reference(&mut builder, first);
    builder.define(first, to_second).unwrap();
    builder.define(second, to_first).unwrap();
    assert_eq!(
        violations(&builder.finish()),
        [
            StructureError::ReferenceCycle("first".into()),
            StructureError::ReferenceCycle("second".into()),
        ]
    );
}

#[test]
fn a_negated_recursion_is_refused_and_a_double_negation_is_not() {
    let refused = [StructureError::NegatedCycle("s".into())];
    assert_eq!(violations(&recursive(1, &[], false)), refused);
    assert!(admitted(&recursive(2, &[], false)).is_ok());
}

#[test]
fn an_extra_predicate_negates_a_forward_constraint_and_not_an_inverse_one() {
    let refused = [StructureError::NegatedCycle("s".into())];
    assert_eq!(violations(&recursive(0, &["p"], false)), refused);
    assert!(admitted(&recursive(0, &["p"], true)).is_ok());
    assert!(admitted(&recursive(0, &["q"], false)).is_ok());
}

#[test]
fn an_included_constraint_takes_the_extra_of_the_including_shape() {
    let mut builder = Schema::builder();
    let plain = builder.declare("plain").unwrap();
    let open = builder.declare("open").unwrap();
    let value = reference(&mut builder, open);
    let labelled = builder
        .triple(
            Some("t"),
            TripleExpr::Constraint {
                inverse: false,
                predicate: "p".into(),
                value: Some(value),
            },
        )
        .unwrap();
    let include = builder
        .triple(None, TripleExpr::Include("t".into()))
        .unwrap();
    let first = shape(&mut builder, &[], labelled);
    let second = shape(&mut builder, &["p"], include);
    builder.define(plain, first).unwrap();
    builder.define(open, second).unwrap();
    assert_eq!(
        violations(&builder.finish()),
        [StructureError::NegatedCycle("open".into())]
    );
}

#[test]
fn every_dangling_and_clashing_label_is_reported() {
    let mut builder = Schema::builder();
    builder.declare("lost").unwrap();
    for label in ["lost", "twice", "twice"] {
        let empty = TripleExpr::EachOf(Box::default());
        builder.triple(Some(label), empty).unwrap();
    }
    builder
        .triple(None, TripleExpr::Include("nowhere".into()))
        .unwrap();
    assert_eq!(
        violations(&builder.finish()),
        [
            StructureError::UndefinedShape("lost".into()),
            StructureError::UndefinedInclusion("nowhere".into()),
            StructureError::DuplicateTripleLabel("twice".into()),
            StructureError::LabelCollision("lost".into()),
        ]
    );
}

#[test]
fn a_builder_refuses_a_second_label_a_second_definition_and_a_foreign_id() {
    let mut other = Schema::builder();
    let foreign = other.declare("x").unwrap();
    let mut builder = Schema::builder();
    assert_eq!(
        builder.expr(ShapeExpr::Ref(foreign)),
        Err(SchemaError::UnknownShape(foreign))
    );
    let s = builder.declare("s").unwrap();
    assert_eq!(
        builder.declare("s"),
        Err(SchemaError::DuplicateLabel("s".into()))
    );
    let own = reference(&mut builder, s);
    builder.define(s, own).unwrap();
    assert_eq!(builder.define(s, own), Err(SchemaError::Redefined(s)));
}

#[test]
fn a_repeated_constraint_keeps_its_dependency_and_refuses_an_empty_range() {
    let mut builder = Schema::builder();
    let s = builder.declare("s").unwrap();
    let value = reference(&mut builder, s);
    let value = builder.expr(ShapeExpr::Not(value)).unwrap();
    let part = constraint(&mut builder, value, false);
    let repeat = |min, max| TripleExpr::Repeat { part, min, max };
    assert_eq!(
        builder.triple(None, repeat(2, Some(1))),
        Err(SchemaError::EmptyRepeat)
    );
    let repeated = builder.triple(None, repeat(1, None)).unwrap();
    let definition = shape(&mut builder, &[], repeated);
    builder.define(s, definition).unwrap();
    assert_eq!(
        violations(&builder.finish()),
        [StructureError::NegatedCycle("s".into())]
    );
}
