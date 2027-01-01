// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Admission of a schema. Shared syntax has exponentially many occurrences,
//! so an admission that expanded them would exceed any fixed limit. The
//! structural requirements depend on the context of each reference.

use entailkit_core::Quantity;
use entailkit_evidence::Stop;
use entailkit_shex::{
    Builder, Exclusion, ExprId, Member, NodeConstraint, Refusal, Request, Schema, SchemaError,
    ShapeExpr, ShapeId, Space, StructureError, TripleExpr, TripleId,
};

use super::support::{
    action, admitted, anything, arc, bounded, directed, each, nested_inclusion, shape,
};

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
    directed(builder, inverse, "p", Some(value))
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
    let empty = anything(&mut builder);
    builder.define(leaf, empty).unwrap();
    let mut expr = reference(&mut builder, leaf);
    for _ in 0..60 {
        expr = builder.expr(ShapeExpr::And([expr, expr].into())).unwrap();
    }
    builder.define(s, expr).unwrap();
    let schema = builder.finish();
    let plan = Request::default().admit(&schema, &mut bounded(1_000, u64::MAX));
    let plan = plan.expect("admitted");
    assert_eq!(plan.dependencies().len(), 1);
    assert_eq!(plan.order(), [leaf, s]);
    assert!(!plan.recursive(s));
}

#[test]
fn an_account_one_below_the_steps_or_the_memory_of_an_admission_refuses_it() {
    let schema = recursive(0, &[], false);
    let request = Request::default();
    let mut account = bounded(u64::MAX, u64::MAX);
    let plan = request.admit(&schema, &mut account).expect("admitted");
    let needed = account.work().steps;
    let peak = account.levels().peak().of(Quantity::Memory);
    let held = account.levels().held().of(Quantity::Memory);
    let base = bounded(0, u64::MAX).levels().held().of(Quantity::Memory);
    assert_eq!(held - base, plan.memory());
    let stopped = |refusal| {
        let Some(Refusal::Stopped(Stop::BudgetExhausted(bound))) = refusal else {
            panic!("expected a stop, got {refusal:?}");
        };
        bound.limit
    };
    let refusal = request
        .admit(&schema, &mut bounded(needed - 1, u64::MAX))
        .err();
    assert_eq!(stopped(refusal), needed - 1);
    let refusal = request
        .admit(&schema, &mut bounded(u64::MAX, peak - 1))
        .err();
    assert_eq!(stopped(refusal), peak - 1);
    assert!(
        request
            .admit(&schema, &mut bounded(needed, u64::MAX))
            .is_ok()
    );
    assert!(request.admit(&schema, &mut bounded(u64::MAX, peak)).is_ok());
}

/// A shape whose triple expression doubles the one before, through
/// inclusions, some number of times.
#[cfg(test)]
fn doubled(times: usize) -> Schema {
    let mut builder = Schema::builder();
    let s = builder.declare("s").unwrap();
    let mut parts = [arc(&mut builder, "p", None); 2];
    for at in 0..times {
        let label = format!("t{at}");
        let whole = TripleExpr::EachOf {
            parts: parts.into(),
            actions: Box::default(),
        };
        builder.triple(Some(&label), whole).unwrap();
        let include = TripleExpr::Include(label.as_str().into());
        parts = [(); 2].map(|()| builder.triple(None, include.clone()).unwrap());
    }
    let root = each(&mut builder, &parts);
    let definition = shape(&mut builder, &[], root);
    builder.define(s, definition).unwrap();
    builder.finish()
}

#[test]
fn an_expansion_is_paid_for_before_it_is_made() {
    let schema = doubled(3);
    let plan = admitted(&schema).expect("admitted");
    // Sixteen constraints below the wholes of a binary tree.
    assert_eq!((plan.slots(), plan.occurrences()), (16, 31));
    // Two to the twenty-first constraints, refused with little held.
    let schema = doubled(20);
    let mut account = bounded(100_000, u64::MAX);
    let refusal = Request::default().admit(&schema, &mut account).err();
    assert!(matches!(refusal, Some(Refusal::Stopped(_))));
    assert!(account.levels().peak().of(Quantity::Memory) < 1 << 20);
}

#[test]
fn an_expansion_past_the_width_of_a_number_is_refused_at_once() {
    for times in [40, 100] {
        let schema = doubled(times);
        let refusal = Request::default()
            .admit(&schema, &mut bounded(100_000, u64::MAX))
            .err();
        assert!(matches!(refusal, Some(Refusal::Width(_))), "{refusal:?}");
    }
}

#[test]
fn an_inclusion_of_itself_is_refused_and_a_long_chain_of_them_is_not() {
    let included = |last: &str| {
        let mut builder = Schema::builder();
        let s = builder.declare("s").unwrap();
        for at in 0..10_000 {
            let next = TripleExpr::Include(format!("t{}", at + 1).into());
            builder.triple(Some(&format!("t{at}")), next).unwrap();
        }
        let end = TripleExpr::Include(last.into());
        builder.triple(Some("t10000"), end).unwrap();
        let constraint = arc(&mut builder, "p", None);
        let leaf = TripleExpr::Repeat {
            part: constraint,
            min: 1,
            max: Some(2),
        };
        builder.triple(Some("leaf"), leaf).unwrap();
        let root = builder.triple(None, TripleExpr::Include("t0".into()));
        let definition = shape(&mut builder, &[], root.unwrap());
        builder.define(s, definition).unwrap();
        builder.finish()
    };
    let schema = included("leaf");
    assert_eq!(admitted(&schema).expect("admitted").slots(), 1);
    let refused = violations(&included("t10000"));
    assert_eq!(refused, [StructureError::InclusionCycle("t10000".into())]);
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
    let empty = anything(&mut builder);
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
fn an_extra_predicate_negates_a_constraint_in_either_direction() {
    // ShEx 2.1 §5.7.4: a reference is negated when its triple constraint's
    // predicate is an `EXTRA` predicate of the shape, whatever the direction.
    let refused = [StructureError::NegatedCycle("s".into())];
    assert_eq!(violations(&recursive(0, &["p"], false)), refused);
    assert_eq!(violations(&recursive(1, &["p"], false)), refused);
    assert_eq!(violations(&recursive(2, &["p"], false)), refused);
    assert_eq!(violations(&recursive(0, &["p"], true)), refused);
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
                actions: Box::default(),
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
        let empty = TripleExpr::EachOf {
            parts: Box::default(),
            actions: Box::default(),
        };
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

#[test]
fn a_negated_or_extra_nested_cycle_through_an_inclusion_is_refused_by_name() {
    // A cycle that a negation or an `EXTRA` predicate reaches has no result
    // that a monotone reading fixes, so the inclusion is named.
    let refused = [StructureError::NegatedInclusionCycle("t".into())];
    assert_eq!(violations(&nested_inclusion(1, &[])), refused);
    assert_eq!(violations(&nested_inclusion(0, &["p"])), refused);
}

#[test]
fn a_nested_cycle_through_an_inclusion_is_admitted_without_a_negation() {
    assert!(admitted(&nested_inclusion(0, &[])).is_ok());
    // Two negations on one step are monotone, as for a declared reference.
    assert!(admitted(&nested_inclusion(2, &[])).is_ok());
}

#[test]
fn a_negated_nested_shape_that_refers_back_is_refused() {
    // `d` negates a nested shape whose inclusion reaches a constraint that
    // refers back to `d` under a second negation. The nested edge and the
    // reference lie on one cycle, so the negation is not stratified.
    let mut builder = Schema::builder();
    let d = builder.declare("d").unwrap();
    let inclusion = builder
        .triple(None, TripleExpr::Include("t".into()))
        .unwrap();
    let nested = shape(&mut builder, &[], inclusion);
    let p = arc(&mut builder, "p", Some(nested));
    let back = reference(&mut builder, d);
    let back = builder.expr(ShapeExpr::Not(back)).unwrap();
    let r = arc(&mut builder, "r", Some(back));
    let group = builder
        .triple(
            Some("t"),
            TripleExpr::EachOf {
                parts: [p, r].into(),
                actions: Box::default(),
            },
        )
        .unwrap();
    let inner = shape(&mut builder, &[], group);
    let negated = builder.expr(ShapeExpr::Not(inner)).unwrap();
    let value = anything(&mut builder);
    let z = arc(&mut builder, "z", Some(value));
    let other = shape(&mut builder, &[], z);
    let definition = builder
        .expr(ShapeExpr::And([negated, other].into()))
        .unwrap();
    builder.define(d, definition).unwrap();
    // The nested negation and the reference lie on one cycle, which crosses
    // the inclusion of `t` as well.
    assert_eq!(
        violations(&builder.finish()),
        [
            StructureError::NegatedCycle("d".into()),
            StructureError::NegatedInclusionCycle("t".into()),
        ]
    );
}

/// The constraint of `predicate` to `value`, with a label.
#[cfg(test)]
fn labelled(builder: &mut Builder, label: &str, predicate: &str, value: ExprId) -> TripleId {
    let constraint = TripleExpr::Constraint {
        inverse: false,
        predicate: predicate.into(),
        value: Some(value),
        actions: Box::default(),
    };
    builder.triple(Some(label), constraint).unwrap()
}

#[cfg(test)]
fn include(builder: &mut Builder, label: &str) -> TripleId {
    builder
        .triple(None, TripleExpr::Include(label.into()))
        .unwrap()
}

#[test]
fn a_negated_nested_shape_on_a_cycle_through_a_reference_names_the_inclusion() {
    // `a { :p NOT { &f } }` where `f` is `:q @a`: the cycle from `a` through
    // the negated nested shape crosses the inclusion of `f`.
    let mut builder = Schema::builder();
    let a = builder.declare("a").unwrap();
    let back = reference(&mut builder, a);
    labelled(&mut builder, "f", "q", back);
    let inclusion = include(&mut builder, "f");
    let nested = shape(&mut builder, &[], inclusion);
    let negated = builder.expr(ShapeExpr::Not(nested)).unwrap();
    let p = arc(&mut builder, "p", Some(negated));
    let definition = shape(&mut builder, &[], p);
    builder.define(a, definition).unwrap();
    assert_eq!(
        violations(&builder.finish()),
        [
            StructureError::NegatedCycle("a".into()),
            StructureError::NegatedInclusionCycle("f".into()),
        ]
    );
}

#[test]
fn a_negated_step_names_an_inclusion_of_its_cycle_and_not_one_that_leaves_it() {
    // `s { $t :p { :q NOT { &u ; &t } } }` where `u` is `:r { :z . }`. The
    // negated step crosses no inclusion itself. That of `t` closes its cycle,
    // and that of `u` starts on the cycle and leaves it.
    let mut builder = Schema::builder();
    let s = builder.declare("s").unwrap();
    let z = arc(&mut builder, "z", None);
    let leaf = shape(&mut builder, &[], z);
    labelled(&mut builder, "u", "r", leaf);
    let leaving = include(&mut builder, "u");
    let closing = include(&mut builder, "t");
    let both = each(&mut builder, &[leaving, closing]);
    let inner = shape(&mut builder, &[], both);
    let negated = builder.expr(ShapeExpr::Not(inner)).unwrap();
    let q = arc(&mut builder, "q", Some(negated));
    let outer = shape(&mut builder, &[], q);
    let t = labelled(&mut builder, "t", "p", outer);
    let definition = shape(&mut builder, &[], t);
    builder.define(s, definition).unwrap();
    assert_eq!(
        violations(&builder.finish()),
        [StructureError::NegatedInclusionCycle("t".into())]
    );
}

#[test]
fn a_negated_nested_cycle_that_only_the_start_expression_reaches_is_refused() {
    // The start expression is `{ $t :p NOT { &t } }`, and no shape is declared.
    let mut builder = Schema::builder();
    let inclusion = include(&mut builder, "t");
    let nested = shape(&mut builder, &[], inclusion);
    let negated = builder.expr(ShapeExpr::Not(nested)).unwrap();
    let t = labelled(&mut builder, "t", "p", negated);
    let start = shape(&mut builder, &[], t);
    builder.start(start).unwrap();
    assert_eq!(
        violations(&builder.finish()),
        [StructureError::NegatedInclusionCycle("t".into())]
    );
}

#[test]
fn a_negated_cycle_beside_an_inclusion_names_the_declared_shape_alone() {
    // `d { :p NOT { :q @d } ; &t }` where `t` is `:r { :z . }`: no inclusion
    // lies on the cycle.
    let mut builder = Schema::builder();
    let d = builder.declare("d").unwrap();
    let z = arc(&mut builder, "z", None);
    let leaf = shape(&mut builder, &[], z);
    labelled(&mut builder, "t", "r", leaf);
    let beside = include(&mut builder, "t");
    let back = reference(&mut builder, d);
    let q = arc(&mut builder, "q", Some(back));
    let nested = shape(&mut builder, &[], q);
    let negated = builder.expr(ShapeExpr::Not(nested)).unwrap();
    let p = arc(&mut builder, "p", Some(negated));
    let both = each(&mut builder, &[p, beside]);
    let definition = shape(&mut builder, &[], both);
    builder.define(d, definition).unwrap();
    assert_eq!(
        violations(&builder.finish()),
        [StructureError::NegatedCycle("d".into())]
    );
}

/// Whether admission under an account of `steps` stops on the account.
fn stopped_by_steps(schema: &Schema, steps: u64) -> bool {
    let refusal = Request::default().admit(schema, &mut bounded(steps, u64::MAX));
    matches!(refusal, Err(Refusal::Stopped(_)))
}

/// The walk of the key charges each element before admission goes on. In each
/// case here and in the next test the admission stops on the account at the
/// budget given, and would not if the walk left that kind of element uncharged.
#[test]
fn the_walk_of_the_key_charges_actions_imports_expressions_and_exclusions() {
    let mut builder = Schema::builder();
    builder.start_action(action("start"));
    assert!(stopped_by_steps(&builder.finish(), 0));

    let mut builder = Schema::builder();
    builder.import("first");
    builder.import("second");
    assert!(stopped_by_steps(&builder.finish(), 1));

    let mut builder = Schema::builder();
    for _ in 0..3 {
        anything(&mut builder);
    }
    assert!(stopped_by_steps(&builder.finish(), 6));

    let mut builder = Schema::builder();
    let exclusions = (0..1_000)
        .map(|at| Exclusion::Exact(format!("http://example.org/x{at}").into()))
        .collect();
    let member = Member::Stem {
        space: Space::Iri,
        stem: Some("http://example.org/".into()),
        except: exclusions,
    };
    let node = NodeConstraint {
        values: Some([member].into()),
        ..NodeConstraint::default()
    };
    builder.expr(ShapeExpr::Node(node)).unwrap();
    assert!(stopped_by_steps(&builder.finish(), 500));
}

#[test]
fn the_walk_of_the_key_charges_declarations_triples_parts_and_members() {
    let mut builder = Schema::builder();
    let definition = anything(&mut builder);
    for at in 0..100 {
        let label = builder.declare(&format!("s{at}")).unwrap();
        builder.define(label, definition).unwrap();
    }
    assert!(stopped_by_steps(&builder.finish(), 550));

    let mut builder = Schema::builder();
    for _ in 0..100 {
        arc(&mut builder, "p", None);
    }
    assert!(stopped_by_steps(&builder.finish(), 450));

    let mut builder = Schema::builder();
    let part = anything(&mut builder);
    builder.expr(ShapeExpr::And([part; 100].into())).unwrap();
    assert!(stopped_by_steps(&builder.finish(), 50));

    let mut builder = Schema::builder();
    let extra: Vec<String> = (0..100).map(|at| format!("p{at}")).collect();
    let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
    let expression = arc(&mut builder, "q", None);
    shape(&mut builder, &extra, expression);
    assert!(stopped_by_steps(&builder.finish(), 50));

    let mut builder = Schema::builder();
    builder
        .expr(ShapeExpr::Node(NodeConstraint::default()))
        .unwrap();
    assert!(stopped_by_steps(&builder.finish(), 5));

    let mut builder = Schema::builder();
    let values = (0..100)
        .map(|at| Member::Iri(format!("http://example.org/v{at}").into()))
        .collect();
    let node = NodeConstraint {
        values: Some(values),
        ..NodeConstraint::default()
    };
    builder.expr(ShapeExpr::Node(node)).unwrap();
    assert!(stopped_by_steps(&builder.finish(), 50));
}
