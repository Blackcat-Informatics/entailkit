// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The semantic actions of a host: what runs, in which order, and what a
//! refusal and an interruption do.

use core::cell::OnceCell;

use entailkit_rdf::{Term, Triple};
use entailkit_shex::{
    Action, Actions, Builder, Fault, Interrupted, Occasion, Reason, Report, Schema, Selector,
    Shape, ShapeExpr, TripleExpr,
};

use super::support::{action, admitted, bounded, graph, single};

/// Records each action with the value of its triple, fails `fail` and
/// interrupts at `interrupt`.
#[derive(Default)]
struct Host(Vec<String>);

impl Actions for Host {
    fn run(&mut self, action: &Action, occasion: &Occasion<'_>) -> Result<bool, Interrupted> {
        let mut entry = action.name.to_string();
        if let Occasion::Triple {
            value: Term::Iri(value),
            ..
        } = occasion
        {
            entry.push(' ');
            entry.push_str(value);
        }
        self.0.push(entry);
        match &*action.name {
            "interrupt" => Err(Interrupted),
            name => Ok(name != "fail"),
        }
    }
}

/// A shape for zero or more of `p` or else one `q`, both within a whole, each
/// with an action of its own. The shape's action has the name given.
#[cfg(test)]
fn schema(start: &str, last: &str) -> Schema {
    let mut builder = Schema::builder();
    builder.start_action(action(start));
    let s = builder.declare("s").unwrap();
    let constraint = |builder: &mut Builder, predicate: &str| {
        let constraint = TripleExpr::Constraint {
            inverse: false,
            predicate: predicate.into(),
            value: None,
            actions: [action(predicate)].into(),
        };
        builder.triple(None, constraint).unwrap()
    };
    let q = constraint(&mut builder, "q");
    let part = constraint(&mut builder, "p");
    let (min, max) = (0, None);
    let p = TripleExpr::Repeat { part, min, max };
    let p = builder.triple(None, p).unwrap();
    let group = |name, part| TripleExpr::EachOf {
        parts: [part].into(),
        actions: [action(name)].into(),
    };
    let left = builder.triple(None, group("left", p)).unwrap();
    let right = builder.triple(None, group("right", q)).unwrap();
    let whole = TripleExpr::OneOf {
        parts: [left, right].into(),
        actions: [action("whole")].into(),
    };
    let shape = Shape {
        expression: Some(builder.triple(None, whole).unwrap()),
        actions: [action(last), action("end")].into(),
        ..Shape::default()
    };
    let definition = builder.expr(ShapeExpr::Shape(shape)).unwrap();
    builder.define(s, definition).unwrap();
    builder.finish()
}

#[cfg(test)]
fn run<'g>(
    schema: &Schema,
    triples: &[(&'g str, &'g str, &'g str)],
    nodes: &[&'g str],
) -> (Result<Report<'g>, Fault>, Vec<String>) {
    let plan = admitted(schema).unwrap();
    let map: Vec<_> = nodes
        .iter()
        .map(|&node| (Term::Iri(node), Selector::Shape("s")))
        .collect();
    let mut host = Host::default();
    let report = plan.validate(
        &graph(triples),
        &map,
        &mut host,
        &mut bounded(u64::MAX, u64::MAX),
    );
    (report, host.0)
}

#[test]
fn actions_run_for_triples_then_for_the_groups_that_took_part_then_for_the_shape() {
    let triples = [("n", "p", "b"), ("n", "p", "a"), ("m", "q", "c")];
    let (report, ran) = run(&schema("start", "last"), &triples, &["n", "m"]);
    assert!(report.unwrap().conforms());
    let first = ["start", "p b", "p a", "whole", "left", "last", "end"];
    let second = ["q c", "whole", "right", "last", "end"];
    assert_eq!(ran, [&first[..], &second[..]].concat());
}

#[test]
fn a_shape_that_does_not_match_runs_no_action() {
    let triples = [("n", "p", "a"), ("n", "q", "c")];
    let (report, ran) = run(&schema("start", "last"), &triples, &["n"]);
    assert!(!report.unwrap().conforms());
    assert_eq!(ran, ["start"]);
}

#[test]
fn an_action_that_fails_fails_its_shape_and_ends_the_actions() {
    let (report, ran) = run(&schema("start", "fail"), &[("m", "q", "c")], &["m"]);
    let report = report.unwrap();
    let reason = report.findings()[0].reason.and_then(|id| report.reason(id));
    let (node, name) = (Term::Iri("m"), "fail".into());
    assert_eq!(reason, Some(&Reason::Action { node, name }));
    assert_eq!(ran, ["start", "q c", "whole", "right", "fail"]);
}

#[test]
fn an_absent_node_named_twice_runs_its_actions_once() {
    let mut builder = Schema::builder();
    let s = builder.declare("s").unwrap();
    let shape = Shape {
        actions: [action("end")].into(),
        ..Shape::default()
    };
    let definition = builder.expr(ShapeExpr::Shape(shape)).unwrap();
    builder.define(s, definition).unwrap();
    let (report, ran) = run(&builder.finish(), &[], &["n", "n"]);
    assert!(report.unwrap().conforms());
    assert_eq!(ran, ["end"]);
}

/// The depth is past what a comparison that follows the nesting can take on
/// the stack of a test.
#[test]
fn a_deep_absent_node_named_twice_is_checked_once() {
    let cells: Vec<OnceCell<Triple<'_>>> = vec![OnceCell::new(); 100_000];
    let mut node = Term::Iri("n");
    for cell in &cells {
        node = Term::Triple(cell.get_or_init(|| Triple {
            subject: Term::Iri("s"),
            predicate: "p",
            object: node,
        }));
    }
    let schema = single(|builder| {
        let shape = Shape {
            actions: [action("end")].into(),
            ..Shape::default()
        };
        builder.expr(ShapeExpr::Shape(shape)).unwrap()
    });
    let plan = admitted(&schema).unwrap();
    let map = [(node, Selector::Shape("s")); 2];
    let mut host = Host::default();
    let mut account = bounded(u64::MAX, u64::MAX);
    let report = plan.validate(&graph(&[]), &map, &mut host, &mut account);
    assert!(report.unwrap().conforms());
    assert_eq!(host.0, ["end"]);
}

#[test]
fn a_start_action_that_fails_leaves_every_node_unchecked() {
    let (report, ran) = run(&schema("fail", "last"), &[("m", "q", "c")], &["m", "n"]);
    let report = report.unwrap();
    assert_eq!(report.findings().len(), 2);
    let nodes: Vec<Term<'_>> = report
        .findings()
        .iter()
        .map(|finding| finding.node)
        .collect();
    assert_eq!(nodes, [Term::Iri("m"), Term::Iri("n")]);
    for finding in report.findings() {
        let reason = finding.reason.and_then(|id| report.reason(id));
        assert_eq!(reason, Some(&Reason::Start));
    }
    assert_eq!(ran, ["fail"]);
}

#[test]
fn an_interrupted_action_ends_the_validation_without_a_verdict() {
    let (report, _) = run(&schema("start", "interrupt"), &[("m", "q", "c")], &["m"]);
    assert_eq!(report, Err(Fault::Interrupted("interrupt".into())));
}
