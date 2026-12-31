// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Shapes that refer to one another along the triples of a graph.

use entailkit_core::{Amounts, Quantity};
use entailkit_evidence::Stop;
use entailkit_rdf::{Term, Triple};
use entailkit_session::{Cancellation, Ledger};
use entailkit_shex::{
    Action, Actions, Exclusion, Fault, Finding, Graph, Inert, Interrupted, Member, NodeConstraint,
    Occasion, Reason, Request, Schema, Selector, Shape, ShapeExpr, Space, TripleExpr,
};

use super::support::{
    action, admitted, among, anything, arc, bounded, check, conforms, each, graph,
    nested_inclusion, repeat, shape, single,
};

/// The shape `s`: each `p` leads to a node with the shape again, and `q`
/// leads to `ok` once.
#[cfg(test)]
pub(crate) fn linked() -> Schema {
    let mut builder = Schema::builder();
    let s = builder.declare("s").unwrap();
    let again = builder.expr(ShapeExpr::Ref(s)).unwrap();
    let next = arc(&mut builder, "p", Some(again));
    let next = repeat(&mut builder, next, 0, None);
    let ok = among(&mut builder, &["ok"]);
    let mark = arc(&mut builder, "q", Some(ok));
    let both = each(&mut builder, &[next, mark]);
    let definition = shape(&mut builder, &[], both);
    builder.define(s, definition).unwrap();
    builder.finish()
}

#[test]
fn a_cycle_conforms_unless_one_of_its_nodes_fails() {
    let schema = linked();
    let cycle = [("n", "p", "m"), ("m", "p", "n"), ("n", "q", "ok")];
    let with = |last| {
        let mut triples = cycle.to_vec();
        triples.push(last);
        conforms(&schema, &triples)
    };
    assert!(with(("m", "q", "ok")));
    assert!(!with(("m", "q", "no")));
}

#[test]
fn a_success_that_rests_on_a_failed_check_is_forgotten() {
    // `m` holds only if `n` does, and `n` fails after `m` was checked.
    let schema = linked();
    let plan = admitted(&schema).unwrap();
    let graph = graph(&[
        ("n", "p", "m"),
        ("m", "p", "m"),
        ("m", "p", "n"),
        ("m", "q", "ok"),
        ("n", "q", "no"),
    ]);
    let map = ["n", "m"].map(|node| (Term::Iri(node), Selector::Shape("s")));
    let report = plan.validate(&graph, &map, &mut Inert, &mut bounded(u64::MAX, u64::MAX));
    let report = report.unwrap();
    let results: Vec<bool> = report.findings().iter().map(Finding::conforms).collect();
    assert_eq!(results, [false, false]);
}

#[test]
fn a_success_two_checks_below_the_one_it_rests_on_is_forgotten_with_it() {
    // `k` rests on `n`, and `m` on `k`, so neither is settled before `n` is.
    let triples = [
        ("n", "p", "m"),
        ("m", "p", "k"),
        ("k", "p", "n"),
        ("m", "q", "ok"),
        ("k", "q", "ok"),
        ("n", "q", "no"),
    ];
    let schema = linked();
    let plan = admitted(&schema).unwrap();
    let map = ["n", "m", "k"].map(|node| (Term::Iri(node), Selector::Shape("s")));
    let mut account = bounded(u64::MAX, u64::MAX);
    let report = plan.validate(&graph(&triples), &map, &mut Inert, &mut account);
    let report = report.unwrap();
    let results: Vec<bool> = report.findings().iter().map(Finding::conforms).collect();
    assert_eq!(results, [false, false, false]);
}

#[test]
fn a_dense_cycle_is_not_walked_along_each_of_its_paths() {
    // Every node leads to every other, so the paths number twenty factorial.
    let names: Vec<String> = (0..20).map(|at| format!("n{at}")).collect();
    let mut triples = Vec::new();
    for from in &names {
        triples.push((from.as_str(), "q", "ok"));
        triples.extend(names.iter().map(|to| (from.as_str(), "p", to.as_str())));
    }
    let schema = linked();
    let plan = admitted(&schema).unwrap();
    let whole = graph(&triples);
    let map = [(Term::Iri("n0"), Selector::Shape("s"))];
    let run = |graph: &Graph<'_>| {
        let report = plan.validate(graph, &map, &mut Inert, &mut bounded(20_000, u64::MAX));
        report.map(|report| report.conforms())
    };
    assert_eq!(run(&whole), Ok(true));
    // The last node fails, and every other after it.
    if let Some(mark) = triples.iter_mut().rfind(|triple| triple.1 == "q") {
        mark.2 = "no";
    }
    assert_eq!(run(&graph(&triples)), Ok(false));
}

#[test]
fn a_long_chain_of_nodes_needs_no_host_stack() {
    let names: Vec<String> = (0..20_000).map(|at| format!("n{at}")).collect();
    let mut triples: Vec<_> = names
        .iter()
        .map(|name| (name.as_str(), "q", "ok"))
        .collect();
    triples.extend(
        names
            .windows(2)
            .map(|pair| (pair[0].as_str(), "p", pair[1].as_str())),
    );
    let schema = linked();
    let plan = admitted(&schema).unwrap();
    let start = Term::Iri("n0");
    assert_eq!(
        check(&plan, &graph(&triples), start).map(|report| report.conforms()),
        Ok(true)
    );
    triples[names.len() - 1].2 = "no";
    let graph = graph(&triples);
    let report = check(&plan, &graph, start).unwrap();
    let mut at = report.findings()[0].reason;
    let mut depth = 0;
    while let Some(Reason::Unmatched { because, .. }) = at.and_then(|id| report.reason(id)) {
        at = *because;
        depth += 1;
    }
    assert_eq!(depth, names.len());
}

#[test]
fn a_shared_expression_has_its_own_result_in_each_context() {
    // The same reference below no negation, one and two.
    let mut builder = Schema::builder();
    let s = builder.declare("s").unwrap();
    let leaf = builder.declare("leaf").unwrap();
    let ok = among(&mut builder, &["ok"]);
    builder.define(leaf, ok).unwrap();
    let plain = builder.expr(ShapeExpr::Ref(leaf)).unwrap();
    let not = builder.expr(ShapeExpr::Not(plain)).unwrap();
    let twice = builder.expr(ShapeExpr::Not(not)).unwrap();
    let parts = [("p", plain), ("q", not), ("r", twice)];
    let parts = parts.map(|(predicate, value)| arc(&mut builder, predicate, Some(value)));
    let all = each(&mut builder, &parts);
    let definition = shape(&mut builder, &[], all);
    builder.define(s, definition).unwrap();
    let schema = builder.finish();
    let of = |p, q, r| conforms(&schema, &[("n", "p", p), ("n", "q", q), ("n", "r", r)]);
    assert!(of("ok", "no", "ok"));
    assert!(!of("no", "no", "ok"));
    assert!(!of("ok", "ok", "ok"));
    assert!(!of("ok", "no", "no"));
}

#[test]
fn a_stop_below_a_negation_or_a_choice_is_no_verdict() {
    let schema = single(|builder| {
        let any = anything(builder);
        let not = builder.expr(ShapeExpr::Not(any)).unwrap();
        builder.expr(ShapeExpr::Or([not, any].into())).unwrap()
    });
    let plan = admitted(&schema).unwrap();
    let graph = graph(&[("n", "p", "a")]);
    let map = [(Term::Iri("n"), Selector::Shape("s"))];
    let mut account = bounded(u64::MAX, u64::MAX);
    let report = plan.validate(&graph, &map, &mut Inert, &mut account);
    assert!(report.unwrap().conforms());
    let needed = account.work().steps;
    for ceiling in 0..needed {
        let stopped = plan.validate(&graph, &map, &mut Inert, &mut bounded(ceiling, u64::MAX));
        let Err(Fault::Stopped(Stop::BudgetExhausted(bound))) = stopped else {
            panic!("no budget stop at the step ceiling {ceiling}");
        };
        assert_eq!(bound.limit, ceiling);
    }
    let whole = plan.validate(&graph, &map, &mut Inert, &mut bounded(needed, u64::MAX));
    assert!(whole.is_ok());
}

#[test]
fn a_validation_gives_back_all_but_what_its_report_states() {
    let schema = linked();
    let plan = admitted(&schema).unwrap();
    let graph = graph(&[("n", "p", "m"), ("m", "p", "n"), ("n", "q", "ok")]);
    let map = [(Term::Iri("n"), Selector::Shape("s"))];
    let mut account = bounded(u64::MAX, u64::MAX);
    let before = account.levels().held().of(Quantity::Memory);
    let report = plan
        .validate(&graph, &map, &mut Inert, &mut account)
        .unwrap();
    let levels = account.levels();
    let held = levels.held().of(Quantity::Memory);
    assert_eq!(held - before, report.memory());
    let peak = levels.peak().of(Quantity::Memory);
    let run = |ceiling| plan.validate(&graph, &map, &mut Inert, &mut bounded(u64::MAX, ceiling));
    assert_eq!(run(peak), Ok(report));
    assert!(matches!(
        run(peak - 1),
        Err(Fault::Stopped(Stop::BudgetExhausted(_)))
    ));
}

#[test]
fn an_operation_that_does_not_finish_gives_back_all_that_it_held() {
    let held = |account: &Ledger| account.levels().held().of(Quantity::Memory);
    let before = held(&bounded(0, u64::MAX));
    let schema = linked();
    let triples =
        [("n", "p", "m"), ("m", "p", "n"), ("n", "q", "ok")].map(|(subject, predicate, object)| {
            Triple {
                subject: Term::Iri(subject),
                predicate,
                object: Term::Iri(object),
            }
        });
    let map = [(Term::Iri("n"), Selector::Shape("s"))];
    let plan = admitted(&schema).unwrap();
    let graph = Graph::read(&triples, &mut bounded(u64::MAX, u64::MAX)).unwrap();
    let mut stops = [0; 3];
    for steps in 0..200 {
        let mut account = bounded(steps, u64::MAX);
        if Request::default().admit(&schema, &mut account).is_err() {
            assert_eq!(held(&account), before, "admission at {steps}");
            stops[0] += 1;
        }
        let mut account = bounded(steps, u64::MAX);
        if Graph::read(&triples, &mut account).is_err() {
            assert_eq!(held(&account), before, "graph at {steps}");
            stops[1] += 1;
        }
        let mut account = bounded(steps, u64::MAX);
        let report = plan.validate(&graph, &map, &mut Inert, &mut account);
        if report.is_err() {
            assert_eq!(held(&account), before, "validation at {steps}");
            stops[2] += 1;
        }
    }
    assert!(stops.iter().all(|&count| count > 0 && count < 200));
}

#[test]
fn a_value_set_check_takes_a_step_for_each_listed_value() {
    let names: Vec<String> = (0..1_000).map(|index| format!("v{index}")).collect();
    let listed: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut builder = Schema::builder();
    let s = builder.declare("s").unwrap();
    let node = among(&mut builder, &listed);
    builder.define(s, node).unwrap();
    let schema = builder.finish();
    let plan = admitted(&schema).unwrap();
    let graph = graph(&[("n", "p", "o")]);
    let map = [(Term::Iri("n"), Selector::Shape("s"))];
    let stopped = plan.validate(&graph, &map, &mut Inert, &mut bounded(100, u64::MAX));
    assert!(matches!(
        stopped,
        Err(Fault::Stopped(Stop::BudgetExhausted(_)))
    ));
}

#[test]
fn a_stem_check_takes_a_step_for_each_exclusion() {
    let exclusions: Vec<Exclusion> = (0..1_000)
        .map(|index| Exclusion::Exact(format!("http://ex/x{index}").into()))
        .collect();
    let member = Member::Stem {
        space: Space::Iri,
        stem: Some("http://ex/".into()),
        except: exclusions.into(),
    };
    let node = NodeConstraint {
        values: Some([member].into()),
        ..NodeConstraint::default()
    };
    let mut builder = Schema::builder();
    let s = builder.declare("s").unwrap();
    let expr = builder.expr(ShapeExpr::Node(node)).unwrap();
    builder.define(s, expr).unwrap();
    let schema = builder.finish();
    let plan = admitted(&schema).unwrap();
    let graph = graph(&[("n", "p", "o")]);
    let map = [(Term::Iri("n"), Selector::Shape("s"))];
    let stopped = plan.validate(&graph, &map, &mut Inert, &mut bounded(100, u64::MAX));
    assert!(matches!(
        stopped,
        Err(Fault::Stopped(Stop::BudgetExhausted(_)))
    ));
}

#[test]
fn a_cancelled_host_gets_no_verdict() {
    let schema = linked();
    let plan = admitted(&schema).unwrap();
    let cancellation = Cancellation::new();
    let mut account = Ledger::new(u64::MAX, Amounts::UNBOUNDED, &cancellation);
    cancellation.cancel();
    let map = [(Term::Iri("n"), Selector::Shape("s"))];
    let stopped = plan.validate(&graph(&[]), &map, &mut Inert, &mut account);
    assert_eq!(stopped, Err(Fault::Stopped(Stop::Cancelled)));
}

#[test]
fn a_cancellation_during_an_action_is_no_verdict_and_gives_back_memory() {
    /// Cancels the account the first time that an action runs.
    struct CancelOnFirst(Cancellation);

    impl Actions for CancelOnFirst {
        fn run(&mut self, _: &Action, _: &Occasion<'_>) -> Result<bool, Interrupted> {
            self.0.cancel();
            Ok(true)
        }
    }

    let schema = single(|builder| {
        let part = arc(builder, "p", None);
        let any = repeat(builder, part, 0, None);
        let shape = Shape {
            expression: Some(any),
            actions: [action("cancel")].into(),
            ..Shape::default()
        };
        builder.expr(ShapeExpr::Shape(shape)).unwrap()
    });
    let plan = admitted(&schema).unwrap();
    let triples = [("n", "p", "a"), ("n", "p", "b")];
    let graph = graph(&triples);
    let map = [(Term::Iri("n"), Selector::Shape("s"))];
    let cancellation = Cancellation::new();
    let mut account = Ledger::new(u64::MAX, Amounts::UNBOUNDED, &cancellation);
    let before = account.levels().held().of(Quantity::Memory);
    let mut host = CancelOnFirst(cancellation);
    let stopped = plan.validate(&graph, &map, &mut host, &mut account);
    assert_eq!(stopped, Err(Fault::Stopped(Stop::Cancelled)));
    assert_eq!(account.levels().held().of(Quantity::Memory), before);
}

#[test]
fn an_extra_predicate_outside_a_nested_cycle_does_not_refuse_it() {
    // `s EXTRA :a { $e :q { &e } }`: the nested cycle lies under the `EXTRA`
    // predicate of `s`, but no `EXTRA` predicate of its own shape.
    let mut builder = Schema::builder();
    let s = builder.declare("s").unwrap();
    let inclusion = builder
        .triple(None, TripleExpr::Include("e".into()))
        .unwrap();
    let again = shape(&mut builder, &[], inclusion);
    let e = builder
        .triple(
            Some("e"),
            TripleExpr::Constraint {
                inverse: false,
                predicate: "q".into(),
                value: Some(again),
                actions: Box::default(),
            },
        )
        .unwrap();
    let value = shape(&mut builder, &[], e);
    let a = arc(&mut builder, "a", Some(value));
    let definition = shape(&mut builder, &["a"], a);
    builder.define(s, definition).unwrap();
    let schema = builder.finish();
    assert!(admitted(&schema).is_ok());
    assert!(conforms(&schema, &[("n", "a", "m"), ("m", "q", "m")]));
}

#[test]
fn a_start_expression_that_recurs_through_an_inclusion_gets_a_verdict() {
    // The start expression has no declared shape, so its cycle must still be
    // a state, and the validation must end on a verdict within the budget.
    let mut builder = Schema::builder();
    let inclusion = builder
        .triple(None, TripleExpr::Include("t".into()))
        .unwrap();
    let value = shape(&mut builder, &[], inclusion);
    let t = builder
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
    let start = shape(&mut builder, &[], t);
    builder.start(start).unwrap();
    let schema = builder.finish();
    let plan = admitted(&schema).unwrap();
    let cycle = [("n", "p", "m"), ("m", "p", "n")];
    let chain = [("n", "p", "m")];
    for (triples, expected) in [(&cycle[..], true), (&chain[..], false)] {
        let map = [(Term::Iri("n"), Selector::Start)];
        let report = plan.validate(
            &graph(triples),
            &map,
            &mut Inert,
            &mut bounded(10_000, u64::MAX),
        );
        let report = report.expect("a verdict within the step budget");
        assert_eq!(report.conforms(), expected, "verdict on {triples:?}");
    }
}

/// The shape `s { :p @d }` with `d { :p @d }`: the declared form of the cycle
/// of nested shapes in `nested_inclusion(0, &[])`.
#[cfg(test)]
fn declared_cycle() -> Schema {
    let mut builder = Schema::builder();
    let s = builder.declare("s").unwrap();
    let d = builder.declare("d").unwrap();
    let again = builder.expr(ShapeExpr::Ref(d)).unwrap();
    let next = arc(&mut builder, "p", Some(again));
    let definition = shape(&mut builder, &[], next);
    builder.define(d, definition).unwrap();
    let to_d = builder.expr(ShapeExpr::Ref(d)).unwrap();
    let first = arc(&mut builder, "p", Some(to_d));
    let definition = shape(&mut builder, &[], first);
    builder.define(s, definition).unwrap();
    builder.finish()
}

/// Whether `n` conforms to `s` within `steps`. A stop is no verdict, so it
/// fails the test rather than being read as a result.
#[cfg(test)]
fn verdict_within(schema: &Schema, triples: &[(&str, &str, &str)], steps: u64) -> bool {
    let plan = admitted(schema).unwrap();
    let map = [(Term::Iri("n"), Selector::Shape("s"))];
    let report = plan.validate(
        &graph(triples),
        &map,
        &mut Inert,
        &mut bounded(steps, u64::MAX),
    );
    report.expect("a verdict within the step budget").conforms()
}

#[test]
fn a_nested_cycle_through_an_inclusion_has_the_verdict_of_the_declared_shapes() {
    // The nested cycle has no declared shape, so each check of it at a node
    // must be kept as a state, as the declared cycle's checks are.
    let nested = nested_inclusion(0, &[]);
    let declared = declared_cycle();
    let cycle = [("n", "p", "m"), ("m", "p", "n")];
    let chain = [("n", "p", "m")];
    let loop_at_n = [("n", "p", "n")];
    for triples in [&cycle[..], &chain[..], &loop_at_n[..]] {
        assert_eq!(
            verdict_within(&nested, triples, 10_000),
            verdict_within(&declared, triples, 10_000),
            "verdicts differ on {triples:?}"
        );
    }
    assert!(verdict_within(&nested, &cycle, 10_000));
    assert!(!verdict_within(&nested, &chain, 10_000));
}
