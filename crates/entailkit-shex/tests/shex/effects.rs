// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The semantic actions of a host: what runs, in which order, and what a
//! refusal and an interruption do.

use core::cell::OnceCell;

use entailkit_core::Quantity;
use entailkit_rdf::{Term, Triple};
use entailkit_shex::{
    Action, Actions, Builder, Fault, Interrupted, Occasion, Reason, Report, Schema, Selector,
    Shape, ShapeExpr, TripleExpr, TripleId,
};

use super::support::{
    action, admitted, arc, bounded, directed, each, graph, one, repeat, shape, single,
};

/// Records each action with the value of its triple, fails `fail`, fails `not a`
/// for the value `a`, and interrupts at `interrupt`.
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
        let refused = entry == "not a a";
        self.0.push(entry);
        match &*action.name {
            "interrupt" => Err(Interrupted),
            name => Ok(name != "fail" && !refused),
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
    // No case here needs near this many steps, and one that goes on without end
    // fails.
    let mut account = bounded(100_000, u64::MAX);
    let before = account.levels().held().of(Quantity::Memory);
    let report = plan.validate(&graph(triples), &map, &mut host, &mut account);
    if report.is_err() {
        assert_eq!(account.levels().held().of(Quantity::Memory), before);
    }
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

/// A shape for one constraint or else another, each with one action, and an
/// action of its own.
#[cfg(test)]
fn either(first: (bool, &str, &str), second: (bool, &str, &str), last: &str) -> Schema {
    single(|builder| {
        let parts = [first, second].map(|(inverse, predicate, name)| {
            let constraint = TripleExpr::Constraint {
                inverse,
                predicate: predicate.into(),
                value: None,
                actions: [action(name)].into(),
            };
            builder.triple(None, constraint).unwrap()
        });
        let either = one(builder, &parts);
        let shape = Shape {
            expression: Some(either),
            actions: [action(last)].into(),
            ..Shape::default()
        };
        builder.expr(ShapeExpr::Shape(shape)).unwrap()
    })
}

#[test]
fn an_alternative_whose_action_fails_gives_way_to_the_next() {
    let leaving = either((false, "p", "fail"), (false, "p", "second"), "last");
    let (report, ran) = run(&leaving, &[("n", "p", "a")], &["n"]);
    assert!(report.unwrap().conforms());
    assert_eq!(ran, ["fail a", "second a", "last"]);

    let entering = either((true, "p", "fail"), (true, "q", "second"), "last");
    let triples = [("a", "p", "n"), ("b", "q", "n")];
    let (report, ran) = run(&entering, &triples, &["n"]);
    assert!(report.unwrap().conforms());
    assert_eq!(ran, ["fail a", "second b", "last"]);
}

#[test]
fn a_node_fails_by_its_first_action_when_no_assignment_passes() {
    let both = either((false, "p", "fail"), (false, "p", "not a"), "last");
    let (report, ran) = run(&both, &[("n", "p", "a")], &["n"]);
    let report = report.unwrap();
    let reason = report.findings()[0].reason.and_then(|id| report.reason(id));
    let named = matches!(reason, Some(Reason::Action { name, .. }) if &**name == "fail");
    assert!(named, "{reason:?}");
    assert_eq!(ran, ["fail a", "not a a"]);

    // A triple that leaves the node has to be matched, even where the
    // expression asks for none.
    let optional = single(|builder| {
        let refused = acting(builder, false, "fail");
        let any = repeat(builder, refused, 0, None);
        shape(builder, &[], any)
    });
    let (report, ran) = run(&optional, &[("n", "p", "a")], &["n"]);
    assert!(!report.unwrap().conforms());
    assert_eq!(ran, ["fail a"]);

    // The action of the shape is the same for each assignment.
    let shape = either((false, "p", "first"), (false, "p", "second"), "fail");
    let (report, ran) = run(&shape, &[("n", "p", "a")], &["n"]);
    assert!(!report.unwrap().conforms());
    assert_eq!(ran, ["first a", "fail"]);
}

/// A constraint on `p` with an action.
#[cfg(test)]
fn acting(builder: &mut Builder, inverse: bool, name: &str) -> TripleId {
    let constraint = TripleExpr::Constraint {
        inverse,
        predicate: "p".into(),
        value: None,
        actions: [action(name)].into(),
    };
    builder.triple(None, constraint).unwrap()
}

#[test]
fn a_failed_action_rules_out_its_own_triple_alone() {
    // `b` has to stay at the first constraint, and `a` has to leave it.
    let schema = single(|builder| {
        let picky = acting(builder, false, "not a");
        let other = arc(builder, "p", None);
        let parts = [
            repeat(builder, picky, 1, None),
            repeat(builder, other, 0, None),
        ];
        let both = each(builder, &parts);
        shape(builder, &[], both)
    });
    let (report, ran) = run(&schema, &[("n", "p", "a"), ("n", "p", "b")], &["n"]);
    assert!(report.unwrap().conforms());
    assert_eq!(ran, ["not a a", "not a b"]);
    let (report, _) = run(&schema, &[("n", "p", "a")], &["n"]);
    assert!(!report.unwrap().conforms());
}

#[test]
fn a_group_whose_action_fails_gives_way_whole() {
    // The alternatives repeat, so each triple could change group alone.
    let schema = single(|builder| {
        let [first, second, third, last] = ["p", "q", "p", "q"].map(|predicate| {
            let part = arc(builder, predicate, None);
            repeat(builder, part, 0, None)
        });
        let group = TripleExpr::EachOf {
            parts: [first, second].into(),
            actions: [action("fail")].into(),
        };
        let group = builder.triple(None, group).unwrap();
        let plain = each(builder, &[third, last]);
        let either = one(builder, &[group, plain]);
        let any = repeat(builder, either, 0, None);
        shape(builder, &[], any)
    });
    let (report, ran) = run(&schema, &[("n", "p", "a"), ("n", "q", "b")], &["n"]);
    assert!(report.unwrap().conforms());
    assert_eq!(ran, ["fail"]);
}

#[test]
fn each_refused_incoming_triple_is_left_without_a_search() {
    // The choices of 64 triples have more combinations than any limit.
    let names: Vec<String> = (0..64).map(|at| format!("v{at:02}")).collect();
    let triples: Vec<_> = names.iter().map(|name| (&**name, "p", "n")).collect();
    let schema = single(|builder| {
        let refused = acting(builder, true, "fail");
        let any = repeat(builder, refused, 0, None);
        shape(builder, &[], any)
    });
    let (report, ran) = run(&schema, &triples, &["n"]);
    assert!(report.unwrap().conforms());
    assert_eq!(ran.len(), names.len());

    // The one triple that the action admits is found among the others.
    let schema = single(|builder| {
        let parts = [
            acting(builder, true, "not a"),
            directed(builder, true, "q", None),
        ];
        let both = each(builder, &parts);
        shape(builder, &[], both)
    });
    let triples = [("a", "p", "n"), ("b", "p", "n"), ("c", "q", "n")];
    let (report, ran) = run(&schema, &triples, &["n"]);
    assert!(report.unwrap().conforms());
    assert_eq!(ran, ["not a a", "not a b"]);
}

#[test]
fn a_triple_that_an_action_refuses_may_stay_as_extra() {
    // `p` with the action, zero or more times, or as one of two alternatives.
    let optional = |builder: &mut Builder, name: &str| {
        let part = acting(builder, false, name);
        repeat(builder, part, 0, None)
    };
    let schema = |negated: bool, name: &str| {
        single(|builder| {
            let any = optional(builder, name);
            let shape = shape(builder, &["p"], any);
            if negated {
                builder.expr(ShapeExpr::Not(shape)).unwrap()
            } else {
                shape
            }
        })
    };
    let triples = [("n", "p", "a"), ("n", "p", "b")];
    let conforms = |schema: &Schema, triples: &[(&'static str, &'static str, &'static str)]| {
        run(schema, triples, &["n"]).0.unwrap().conforms()
    };
    for name in ["fail", "not a", "ok"] {
        assert!(conforms(&schema(false, name), &triples), "{name}");
        assert!(!conforms(&schema(true, name), &triples), "not {name}");
    }

    // No match exists before `a` is left, so no match chooses its constraint.
    let choice = |name: &str| {
        single(|builder| {
            let parts = [acting(builder, false, name), arc(builder, "q", None)];
            let either = one(builder, &parts);
            shape(builder, &["p"], either)
        })
    };
    let triples = [("n", "p", "a"), ("n", "q", "b")];
    let (report, ran) = run(&choice("fail"), &triples, &["n"]);
    assert!(report.unwrap().conforms());
    assert_eq!(ran, ["fail a"]);
    let (report, ran) = run(&choice("ok"), &triples, &["n"]);
    assert!(!report.unwrap().conforms());
    assert_eq!(ran, ["ok a"]);
}

#[test]
fn a_triple_that_satisfies_a_constraint_is_no_extra_when_its_group_fails() {
    let schema = |parts: &[&str]| {
        single(|builder| {
            let parts: Vec<TripleId> = parts
                .iter()
                .map(|name| {
                    let part = acting(builder, false, name);
                    repeat(builder, part, 0, None)
                })
                .collect();
            let group = TripleExpr::EachOf {
                parts: parts.into(),
                actions: [action("fail")].into(),
            };
            let group = builder.triple(None, group).unwrap();
            shape(builder, &["p"], group)
        })
    };
    let conforms = |parts: &[&str]| {
        let (report, _) = run(&schema(parts), &[("n", "p", "a")], &["n"]);
        report.unwrap().conforms()
    };
    // One constraint admits the triple and the other refuses it.
    assert!(!conforms(&["ok"]));
    assert!(!conforms(&["not a", "ok"]));
    assert!(!conforms(&["ok", "not a"]));
    // Both refuse it, so the group is asked for nothing.
    assert!(conforms(&["not a", "fail"]));
}

#[test]
fn a_shape_action_that_fails_without_a_triple_runs_once() {
    let schema = single(|builder| {
        let shape = Shape {
            actions: [action("fail")].into(),
            ..Shape::default()
        };
        builder.expr(ShapeExpr::Shape(shape)).unwrap()
    });
    let (report, ran) = run(&schema, &[], &["n"]);
    assert!(!report.unwrap().conforms());
    assert_eq!(ran, ["fail"]);
}

#[test]
fn a_node_without_a_match_fails_by_its_counts_and_not_by_an_action() {
    // `EXTRA` lets `a` stay when the action refuses it. What is missing is `q`.
    let schema = single(|builder| {
        let part = acting(builder, false, "fail");
        let parts = [repeat(builder, part, 0, None), arc(builder, "q", None)];
        let both = each(builder, &parts);
        shape(builder, &["p"], both)
    });
    let (report, ran) = run(&schema, &[("n", "p", "a")], &["n"]);
    let report = report.unwrap();
    let reason = report.findings()[0].reason.and_then(|id| report.reason(id));
    assert!(
        matches!(reason, Some(Reason::Cardinality { .. })),
        "{reason:?}"
    );
    assert_eq!(ran, ["fail a"]);
}

#[test]
fn a_match_that_is_tried_again_gives_back_what_the_one_before_held() {
    let names: Vec<String> = (0..64).map(|at| format!("v{at:02}")).collect();
    let triples: Vec<_> = names.iter().map(|name| (&**name, "p", "n")).collect();
    let graph = graph(&triples);
    let peak = |name: &str| {
        let schema = single(|builder| {
            let part = acting(builder, true, name);
            let any = repeat(builder, part, 0, None);
            shape(builder, &[], any)
        });
        let plan = admitted(&schema).unwrap();
        let mut account = bounded(100_000, u64::MAX);
        let before = account.levels().held().of(Quantity::Memory);
        let map = [(Term::Iri("n"), Selector::Shape("s"))];
        let report = plan.validate(&graph, &map, &mut Host::default(), &mut account);
        assert!(report.unwrap().conforms());
        account.levels().peak().of(Quantity::Memory) - before
    };
    // One match, against one for each triple that the action refuses.
    let (once, again) = (peak("ok"), peak("fail"));
    assert!(again < 2 * once, "{once} {again}");
}
