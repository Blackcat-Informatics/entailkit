// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Deep schemas and graphs on a small host stack, results that do not depend
//! on what else a call checks, and faults below a negation or a choice.

use entailkit_core::Digest;
use entailkit_rdf::Term;
use entailkit_shex::{
    Action, Actions, Fault, Finding, Inert, Interrupted, Occasion, Request, Resolver, Schema,
    Selector, Shape, ShapeExpr, ShapeId,
};

use super::recursion::linked;
use super::support::{
    action, admitted, among, arc, bounded, check, conforms, each, graph, one, repeat, shape, single,
};

/// The host stack of each deep case.
const STACK: usize = 128 * 1024;
/// How deep each case nests. One frame of the host for each level, of the
/// least size that holds a return address and a frame pointer, would need more
/// than twice the stack.
const DEPTH: usize = 20_000;

/// Runs a case on a thread with the small stack.
#[cfg(test)]
fn on_small_stack(case: impl FnOnce() + Send) {
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().stack_size(STACK);
        thread.spawn_scoped(scope, case).unwrap().join().unwrap();
    });
}

#[test]
fn deep_expressions_need_no_host_stack() {
    on_small_stack(|| {
        // An even number of negations, with a conjunction and a choice at
        // each level.
        let nested = single(|builder| {
            let mut inner = among(builder, &["n"]);
            for _ in 0..DEPTH {
                let not = builder.expr(ShapeExpr::Not(inner)).unwrap();
                let and = builder.expr(ShapeExpr::And([not].into())).unwrap();
                inner = builder.expr(ShapeExpr::Or([and].into())).unwrap();
            }
            inner
        });
        let node = [("n", "p", "a")];
        assert!(conforms(&nested, &node));
        drop(nested);

        let groups = single(|builder| {
            let mut inner = arc(builder, "p", None);
            for _ in 0..DEPTH {
                let group = each(builder, &[inner]);
                let choice = one(builder, &[group]);
                inner = repeat(builder, choice, 1, Some(1));
            }
            shape(builder, &[], inner)
        });
        assert!(conforms(&groups, &node));
        assert!(!conforms(&groups, &[("n", "p", "a"), ("n", "p", "b")]));
    });
}

/// Shapes in a chain, each of which refers to the next, across a triple where
/// `crossing` is set. The last holds at `ok` alone.
#[cfg(test)]
fn chained(crossing: bool) -> Schema {
    let mut builder = Schema::builder();
    let names: Vec<String> = (1..DEPTH).map(|at| format!("s{at}")).collect();
    let shapes: Vec<ShapeId> = core::iter::once("s")
        .chain(names.iter().map(String::as_str))
        .map(|name| builder.declare(name).unwrap())
        .collect();
    for pair in shapes.windows(2) {
        let next = builder.expr(ShapeExpr::Ref(pair[1])).unwrap();
        let expr = if crossing {
            let next = arc(&mut builder, "p", Some(next));
            shape(&mut builder, &[], next)
        } else {
            next
        };
        builder.define(pair[0], expr).unwrap();
    }
    let last = among(&mut builder, &["ok"]);
    builder.define(shapes[DEPTH - 1], last).unwrap();
    builder.finish()
}

#[test]
fn chains_of_references_and_of_values_need_no_host_stack() {
    on_small_stack(|| {
        let direct = chained(false);
        let plan = admitted(&direct).unwrap();
        let empty = graph(&[]);
        // Neither node is in the graph.
        for (node, conforms) in [("ok", true), ("no", false)] {
            let report = check(&plan, &empty, Term::Iri(node)).unwrap();
            assert_eq!(report.conforms(), conforms, "{node}");
        }

        // Every value of the chain has its own shape and its own node.
        let nested = chained(true);
        let names: Vec<String> = (0..DEPTH - 1).map(|at| format!("n{at}")).collect();
        let mut triples: Vec<_> = names
            .windows(2)
            .map(|pair| (pair[0].as_str(), "p", pair[1].as_str()))
            .collect();
        triples.push((&names[DEPTH - 2], "p", "ok"));
        let plan = admitted(&nested).unwrap();
        let start = Term::Iri("n0");
        assert!(check(&plan, &graph(&triples), start).unwrap().conforms());
        triples[DEPTH - 2].2 = "no";
        assert!(!check(&plan, &graph(&triples), start).unwrap().conforms());
    });
}

#[test]
fn a_result_does_not_depend_on_what_the_call_checked_before() {
    // A ring that holds, and a ring in which `d` fails after `c` and `e` were
    // assumed to hold. `x` is outside the graph.
    let triples = [
        ("a", "p", "b"),
        ("b", "p", "a"),
        ("a", "q", "ok"),
        ("b", "q", "ok"),
        ("c", "p", "d"),
        ("d", "p", "e"),
        ("e", "p", "d"),
        ("c", "q", "ok"),
        ("d", "q", "no"),
        ("e", "q", "ok"),
    ];
    let schema = linked();
    let plan = admitted(&schema).unwrap();
    let graph = graph(&triples);
    let names = ["c", "e", "d", "x", "a", "b"];
    let fresh = names.map(|node| check(&plan, &graph, Term::Iri(node)).unwrap().conforms());
    assert_eq!(fresh, [false, false, false, false, true, true]);
    // Every order of two nodes, and each of them twice.
    for (first, one) in names.iter().zip(fresh) {
        for (second, two) in names.iter().zip(fresh) {
            let map =
                [first, second, first, second].map(|node| (Term::Iri(node), Selector::Shape("s")));
            let mut account = bounded(u64::MAX, u64::MAX);
            let report = plan.validate(&graph, &map, &mut Inert, &mut account);
            let report = report.unwrap();
            let found: Vec<bool> = report.findings().iter().map(Finding::conforms).collect();
            assert_eq!(found, [one, two, one, two], "{first} {second}");
        }
    }
}

/// Interrupts at each action.
struct Silent;

impl Actions for Silent {
    fn run(&mut self, _: &Action, _: &Occasion<'_>) -> Result<bool, Interrupted> {
        Err(Interrupted)
    }
}

#[test]
fn a_fault_below_a_negation_or_a_choice_is_no_verdict() {
    // Two triples, each of which two constraints could take: the search enters
    // three states. The other part of the choice holds at every node.
    let schema = |negated: bool| {
        single(|builder| {
            let first = among(builder, &["a", "b"]);
            let second = among(builder, &["a"]);
            let parts = [first, second].map(|value| arc(builder, "p", Some(value)));
            let expression = Some(each(builder, &parts));
            let actions = [action("any")].into();
            let shape = Shape {
                expression,
                actions,
                ..Shape::default()
            };
            let tried = builder.expr(ShapeExpr::Shape(shape)).unwrap();
            if negated {
                return builder.expr(ShapeExpr::Not(tried)).unwrap();
            }
            let any = builder.expr(ShapeExpr::Shape(Shape::default())).unwrap();
            builder.expr(ShapeExpr::Or([tried, any].into())).unwrap()
        })
    };
    let graph = graph(&[("n", "p", "a"), ("n", "p", "b")]);
    let map = [(Term::Iri("n"), Selector::Shape("s"))];
    for (negated, conforms) in [(true, false), (false, true)] {
        let schema = schema(negated);
        let run = |states, host: &mut dyn Actions| {
            let request = Request {
                states,
                ..Request::default()
            };
            let mut account = bounded(u64::MAX, u64::MAX);
            let plan = request.admit(&schema, &mut account).unwrap();
            let report = plan.validate(&graph, &map, host, &mut account);
            report.map(|report| report.conforms())
        };
        assert_eq!(run(3, &mut Inert), Ok(conforms));
        assert_eq!(run(2, &mut Inert), Err(Fault::States { limit: 2 }));
        assert_eq!(run(3, &mut Silent), Err(Fault::Interrupted("any".into())));
    }
}

/// Supplies one schema under every name.
struct Library(Schema);

impl Resolver for Library {
    fn identity(&self) -> Digest {
        self.0.digest()
    }

    fn import(&self, _: &str) -> Option<Schema> {
        Some(self.0.clone())
    }

    fn external(&self, _: &str) -> Option<Schema> {
        None
    }
}

#[test]
fn a_deep_plan_that_owns_its_schema_is_used_and_dropped_on_a_small_stack() {
    on_small_stack(|| {
        let mut builder = Schema::builder();
        builder.import("chain");
        let root = builder.finish();
        let library = Library(chained(false));
        let request = Request {
            resolver: &library,
            ..Request::default()
        };
        let mut account = bounded(u64::MAX, u64::MAX);
        let plan = request.admit(&root, &mut account).unwrap();
        // The plan keeps what it took in when the source is gone.
        drop(library);
        let report = check(&plan, &graph(&[]), Term::Iri("ok")).unwrap();
        assert!(report.conforms());
        drop(plan);
    });
}
