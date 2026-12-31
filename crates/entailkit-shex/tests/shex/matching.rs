// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The match of a triple expression with the triples at a node: the counts
//! that each operator admits, the choice between constraints on one
//! predicate, and the triples that a shape may leave.

use entailkit_rdf::Term;
use entailkit_shex::{
    Builder, Fault, Inert, Reason, Request, Schema, Selector, Shape, ShapeExpr, TripleId,
};

use super::support::{
    admitted, among, arc, bounded, check, conforms, directed, each, graph, one, repeat, shape,
    single,
};

const VALUES: [&str; 8] = ["a", "b", "c", "d", "e", "f", "g", "h"];

/// The numbers of triples with the predicate `p`, up to seven, with which a
/// triple expression matches beside `others` triples with `q`.
#[cfg(test)]
fn counts(others: usize, expression: impl FnOnce(&mut Builder) -> TripleId) -> Vec<usize> {
    let schema = single(|builder| {
        let expression = expression(builder);
        shape(builder, &[], expression)
    });
    let count = |&count: &usize| {
        let of = |predicate, count| {
            let values = VALUES.iter().take(count);
            values.map(move |&value| ("n", predicate, value))
        };
        let triples: Vec<_> = of("p", count).chain(of("q", others)).collect();
        conforms(&schema, &triples)
    };
    (0..8).filter(count).collect()
}

#[test]
fn a_repeated_group_asks_for_whole_repetitions() {
    let pairs = |builder: &mut Builder| {
        let p = arc(builder, "p", None);
        let two = repeat(builder, p, 2, Some(2));
        let q = arc(builder, "q", None);
        let group = each(builder, &[two, q]);
        repeat(builder, group, 0, None)
    };
    assert_eq!(counts(0, pairs), [0]);
    assert_eq!(counts(2, pairs), [4]);
    assert_eq!(counts(3, pairs), [6]);
}

#[test]
fn repetitions_of_unequal_size_leave_gaps_between_the_counts() {
    // Each repetition takes three or four, so one or two of them reach
    // 3, 4, 6, 7 and 8 and never 5.
    let expression = |builder: &mut Builder| {
        let p = arc(builder, "p", None);
        let some = repeat(builder, p, 3, Some(4));
        repeat(builder, some, 1, Some(2))
    };
    assert_eq!(counts(0, expression), [3, 4, 6, 7]);
}

#[test]
fn each_repetition_of_a_choice_takes_its_own_part() {
    let expression = |builder: &mut Builder| {
        let p = arc(builder, "p", None);
        let two = repeat(builder, p, 2, Some(2));
        let q = arc(builder, "q", None);
        let either = one(builder, &[two, q]);
        repeat(builder, either, 3, Some(3))
    };
    assert_eq!(counts(0, expression), [6]);
    assert_eq!(counts(1, expression), [4]);
    assert_eq!(counts(3, expression), [0]);
    assert_eq!(counts(4, expression), [0_usize; 0]);
}

#[test]
fn an_empty_group_matches_without_end_and_an_empty_choice_never_does() {
    let empty = |builder: &mut Builder| {
        let nothing = each(builder, &[]);
        repeat(builder, nothing, 3, Some(5))
    };
    assert_eq!(
        counts(0, empty).len(),
        8,
        "no triple is named, so all are left"
    );
    let none = |builder: &mut Builder| one(builder, &[]);
    assert_eq!(counts(0, none), [0_usize; 0]);
    let optional = |builder: &mut Builder| {
        let none = one(builder, &[]);
        let optional = repeat(builder, none, 0, Some(1));
        let p = arc(builder, "p", None);
        each(builder, &[optional, p])
    };
    assert_eq!(counts(0, optional), [1]);
}

/// Two constraints on `p`, the first of which admits more than the second.
#[cfg(test)]
fn overlapping() -> Schema {
    single(|builder| {
        let wide = among(builder, &["a", "b"]);
        let narrow = among(builder, &["a"]);
        let first = arc(builder, "p", Some(wide));
        let second = arc(builder, "p", Some(narrow));
        let both = each(builder, &[first, second]);
        shape(builder, &[], both)
    })
}

#[test]
fn a_triple_gives_up_its_first_slot_for_one_that_has_no_other() {
    let schema = overlapping();
    assert!(conforms(&schema, &[("n", "p", "a"), ("n", "p", "b")]));
    assert!(!conforms(&schema, &[("n", "p", "b")]));
    assert!(!conforms(&schema, &[("n", "p", "a")]));
}

/// A loop at the node is one triple, and a forward and an inverse constraint
/// on its predicate can both take it, so its assignment is a search.
#[test]
fn a_loop_that_two_constraints_could_take_enters_a_search() {
    let schema = single(|builder| {
        let forward = directed(builder, false, "p", None);
        let inverse = directed(builder, true, "p", None);
        let either = one(builder, &[forward, inverse]);
        shape(builder, &[], either)
    });
    let loop_at_n = graph(&[("n", "p", "n")]);
    let limited = |states| {
        let request = Request {
            states,
            ..Request::default()
        };
        let plan = request
            .admit(&schema, &mut bounded(u64::MAX, u64::MAX))
            .unwrap();
        check(&plan, &loop_at_n, Term::Iri("n")).map(|report| report.conforms())
    };
    assert_eq!(limited(0), Err(Fault::States { limit: 0 }));
    assert_eq!(limited(200_000), Ok(true));
}

#[test]
fn the_limit_on_states_is_a_fault_and_admits_the_search_that_meets_it() {
    // The root, the first slot, which fails, and the second.
    let schema = overlapping();
    let graph = graph(&[("n", "p", "a"), ("n", "p", "b")]);
    let limited = |states| {
        let request = Request {
            states,
            ..Request::default()
        };
        let plan = request
            .admit(&schema, &mut bounded(u64::MAX, u64::MAX))
            .unwrap();
        check(&plan, &graph, Term::Iri("n")).map(|report| report.conforms())
    };
    assert_eq!(limited(3), Ok(true));
    assert_eq!(limited(2), Err(Fault::States { limit: 2 }));
}

#[test]
fn equal_choices_do_not_multiply_the_search() {
    // Ten triples that each of two slots could take, for nine places: the
    // assignments number two to the tenth and fail alike.
    let schema = single(|builder| {
        let value = among(builder, &["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"]);
        let first = arc(builder, "p", Some(value));
        let first = repeat(builder, first, 0, Some(4));
        let second = arc(builder, "p", Some(value));
        let second = repeat(builder, second, 0, Some(5));
        let both = each(builder, &[first, second]);
        shape(builder, &[], both)
    });
    let request = Request {
        states: 100,
        ..Request::default()
    };
    let plan = request
        .admit(&schema, &mut bounded(u64::MAX, u64::MAX))
        .unwrap();
    let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];
    let triples = names.map(|name| ("n", "p", name));
    let of = |count: usize| {
        let graph = graph(&triples[..count]);
        check(&plan, &graph, Term::Iri("n")).map(|report| report.conforms())
    };
    assert_eq!(of(10), Ok(false));
    assert_eq!(of(9), Ok(true));
}

#[test]
fn an_extra_predicate_leaves_what_no_constraint_matches() {
    let schema = |extra: &[&str]| {
        single(|builder| {
            let value = among(builder, &["a", "b"]);
            let constraint = arc(builder, "p", Some(value));
            shape(builder, extra, constraint)
        })
    };
    let unlike = [("n", "p", "a"), ("n", "p", "x")];
    assert!(!conforms(&schema(&[]), &unlike));
    assert!(conforms(&schema(&["p"]), &unlike));
    // A triple that a constraint matches has to be taken.
    let alike = [("n", "p", "a"), ("n", "p", "b")];
    assert!(!conforms(&schema(&["p"]), &alike));
}

#[test]
fn a_closed_shape_refuses_a_predicate_that_it_does_not_name() {
    let schema = |closed| {
        single(|builder| {
            let shape = Shape {
                closed,
                expression: Some(arc(builder, "p", None)),
                ..Shape::default()
            };
            builder.expr(ShapeExpr::Shape(shape)).unwrap()
        })
    };
    let other = [("n", "p", "a"), ("n", "q", "a")];
    assert!(conforms(&schema(false), &other));
    assert!(!conforms(&schema(true), &other));
    // What enters the node does not count.
    assert!(conforms(&schema(true), &[("n", "p", "a"), ("a", "q", "n")]));
}

#[test]
fn an_incoming_triple_may_be_left_even_when_it_matches() {
    let schema = |min| {
        single(|builder| {
            let value = among(builder, &["a", "b", "c"]);
            let constraint = directed(builder, true, "p", Some(value));
            let some = repeat(builder, constraint, min, Some(2));
            shape(builder, &[], some)
        })
    };
    let three = [("a", "p", "n"), ("b", "p", "n"), ("c", "p", "n")];
    assert!(conforms(&schema(2), &three));
    assert!(conforms(&schema(1), &[("a", "p", "n"), ("x", "p", "n")]));
    assert!(!conforms(&schema(2), &[("a", "p", "n"), ("x", "p", "n")]));
    assert!(!conforms(&schema(1), &[("n", "p", "a")]));
}

#[test]
fn incoming_triples_with_one_slot_enter_no_state() {
    let schema = single(|builder| {
        let p = directed(builder, true, "p", None);
        let two = repeat(builder, p, 2, Some(2));
        let q = directed(builder, true, "q", None);
        let either = one(builder, &[two, q]);
        let group = repeat(builder, either, 3, Some(3));
        shape(builder, &[], group)
    });
    let request = Request {
        states: 0,
        ..Request::default()
    };
    let plan = request
        .admit(&schema, &mut bounded(u64::MAX, u64::MAX))
        .unwrap();
    let of = |p: usize, q: usize| {
        let of = |predicate, count| {
            let values = VALUES.iter().take(count);
            values.map(move |&value| (value, predicate, "n"))
        };
        let triples: Vec<_> = of("p", p).chain(of("q", q)).collect();
        check(&plan, &graph(&triples), Term::Iri("n")).map(|report| report.conforms())
    };
    assert_eq!(of(7, 0), Ok(true));
    assert_eq!(of(3, 2), Ok(true));
    assert_eq!(of(3, 1), Ok(false));
}

#[test]
fn a_missing_triple_is_reported_with_the_count_of_each_constraint() {
    let schema = single(|builder| {
        let p = arc(builder, "p", None);
        let q = arc(builder, "q", None);
        let both = each(builder, &[p, q]);
        shape(builder, &[], both)
    });
    let plan = admitted(&schema).unwrap();
    let graph = graph(&[("n", "p", "a")]);
    let report = check(&plan, &graph, Term::Iri("n")).unwrap();
    let reason = report.findings()[0].reason.and_then(|id| report.reason(id));
    let Some(Reason::Cardinality { slots, .. }) = reason else {
        panic!("expected counts, got {reason:?}");
    };
    let counts: Vec<u64> = slots.iter().map(|slot| slot.triples).collect();
    assert_eq!(counts, [1, 0]);
}

#[test]
fn a_loop_is_one_triple_and_fills_one_part_of_an_each_of() {
    let schema = single(|builder| {
        let forward = arc(builder, "p", None);
        let inverse = directed(builder, true, "p", None);
        let both = each(builder, &[forward, inverse]);
        shape(builder, &[], both)
    });
    assert!(!conforms(&schema, &[("n", "p", "n")]));
    assert!(conforms(&schema, &[("n", "p", "n"), ("n", "p", "x")]));
}

#[test]
fn a_loop_matches_a_closed_shape_through_its_inverse_constraint() {
    let schema = single(|builder| {
        let constraint = directed(builder, true, "p", None);
        let shape = Shape {
            closed: true,
            expression: Some(constraint),
            ..Shape::default()
        };
        builder.expr(ShapeExpr::Shape(shape)).unwrap()
    });
    assert!(conforms(&schema, &[("n", "p", "n")]));
}

/// `ShEx` 2.1 §5.5.2: an outgoing triple whose predicate appears in a triple
/// constraint, in either direction, has to be matched unless `EXTRA` names
/// the predicate. The graph gives `n` an incoming and an outgoing `p`.
#[test]
fn an_outgoing_predicate_named_only_inversely_has_to_be_matched_or_extra() {
    let triples = [("m", "p", "n"), ("n", "p", "k")];
    let closed = single(|builder| {
        let constraint = directed(builder, true, "p", None);
        let shape = Shape {
            closed: true,
            expression: Some(constraint),
            ..Shape::default()
        };
        builder.expr(ShapeExpr::Shape(shape)).unwrap()
    });
    assert!(!conforms(&closed, &triples));
    let open = single(|builder| {
        let constraint = directed(builder, true, "p", None);
        shape(builder, &[], constraint)
    });
    assert!(!conforms(&open, &triples));
    let extra = single(|builder| {
        let constraint = directed(builder, true, "p", None);
        shape(builder, &["p"], constraint)
    });
    assert!(conforms(&extra, &triples));
}

/// Each of the hundred triples asks for its predicate among the hundred names
/// that are extra.
#[test]
fn the_names_that_are_extra_are_charged_for_each_triple() {
    let names: Vec<String> = (0..100).map(|at| format!("v{at}")).collect();
    let extra: Vec<&str> = names.iter().map(String::as_str).collect();
    let schema = single(|builder| {
        let constraint = arc(builder, "p", None);
        let constraint = repeat(builder, constraint, 0, None);
        shape(builder, &extra, constraint)
    });
    let plan = admitted(&schema).unwrap();
    let triples: Vec<_> = extra.iter().map(|&value| ("n", "p", value)).collect();
    let map = [(Term::Iri("n"), Selector::Shape("s"))];
    let mut account = bounded(10_000, u64::MAX);
    let report = plan.validate(&graph(&triples), &map, &mut Inert, &mut account);
    assert!(matches!(report, Err(Fault::Stopped(_))), "{report:?}");
}

#[test]
fn a_loop_takes_its_inverse_constraint_when_no_forward_one_admits_it() {
    let schema = single(|builder| {
        let value = among(builder, &["x"]);
        let forward = arc(builder, "p", Some(value));
        let forward = repeat(builder, forward, 0, None);
        let inverse = directed(builder, true, "p", None);
        let both = each(builder, &[forward, inverse]);
        shape(builder, &[], both)
    });
    assert!(conforms(&schema, &[("n", "p", "n")]));
}
