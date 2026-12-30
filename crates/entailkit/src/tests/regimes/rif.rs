// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Materializations under the rules of a caller.
//!
//! A frame is written as a line of a graph, in which `?name` is a variable.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{GRANT, Graph, WIDE, full, line, lines, plain, tagged, term};
use crate::entailment::{Built, Frame, RifFault, RifRule, RifRules, RifTerm, Term, Triple};
use crate::{
    Cancellation, Completeness, Digest, Engine, Evaluation, Grounds, Input, Mismatch, Quantity,
    ResourceEnvelope, RifMaterialized, Stop, StratumStatus, Unverified,
};

/// A rule with the text its frames borrow, as `body => head` with the frames
/// of each part separated by a comma.
struct Text(Vec<[Vec<[String; 3]>; 2]>);

impl Text {
    fn new<'t>(rules: impl IntoIterator<Item = &'t str>) -> Self {
        let frames = |part: &str| {
            let frames = part.split(',').map(str::trim);
            let frames = frames.filter(|frame| !frame.is_empty());
            let words = |frame: &str| frame.split(' ').map(full).collect::<Vec<_>>();
            let frames = frames.map(|frame| words(frame).try_into().expect("three words"));
            frames.collect()
        };
        let rule = |rule: &str| {
            let (body, head) = rule.split_once("=>").expect("a rule has an arrow");
            [frames(body), frames(head)]
        };
        Self(rules.into_iter().map(rule).collect())
    }

    fn frames(&self) -> Vec<[Vec<Frame<'_>>; 2]> {
        self.0
            .iter()
            .map(|parts| parts.each_ref().map(|part| framed(part)))
            .collect()
    }
}

fn framed(part: &[[String; 3]]) -> Vec<Frame<'_>> {
    part.iter().map(frame).collect()
}

fn place(word: &str) -> RifTerm<'_> {
    match word.strip_prefix('?') {
        Some(name) => RifTerm::Variable(name),
        None => RifTerm::Constant(term(word)),
    }
}

fn frame([object, attribute, value]: &[String; 3]) -> Frame<'_> {
    Frame {
        object: place(object),
        attribute: place(attribute),
        value: place(value),
    }
}

fn rules<'a>(frames: &'a [[Vec<Frame<'a>>; 2]]) -> Vec<RifRule<'a>> {
    let rule = |[body, head]: &'a [Vec<Frame<'a>>; 2]| RifRule { body, head };
    frames.iter().map(rule).collect()
}

/// Runs some rules over a graph and gives the result to `read`.
fn run<R>(
    texts: &[&str],
    graph: &[&str],
    resource: ResourceEnvelope,
    read: impl FnOnce(RifMaterialized<'_, '_>) -> R,
) -> R {
    let (text, graph) = (
        Text::new(texts.iter().copied()),
        Graph::new(graph.iter().copied()),
    );
    let (frames, graph) = (text.frames(), graph.triples());
    let rules = rules(&frames);
    let rules = RifRules::new(&rules).expect("the rules are admitted");
    let engine = Engine::new(GRANT);
    read(engine.materialize_rif(&graph, &rules, &resource, &Cancellation::new()))
}

/// The output of a complete run, whose counts account for each triple, with
/// the conclusions of each rule.
fn written(done: &RifMaterialized<'_, '_>) -> (BTreeSet<String>, Vec<u64>) {
    let report = &done.report;
    assert_eq!(report.input, Input::Valid);
    assert_eq!(report.evaluation, Evaluation::Completed);
    let fragment = RifRules::FRAGMENT;
    assert_eq!(report.completeness, Completeness::Complete { fragment });
    let certificate = done.certificate.as_ref().expect("evidence");
    assert!(Engine::new(GRANT).verify_closure(certificate).is_ok());
    let triples = done.triples.as_ref().expect("triples");
    let held: BTreeSet<_> = triples.iter().map(|triple| line(&triple)).collect();
    assert_eq!(held.len(), triples.len());
    let tally = report.tally.as_ref().expect("counts");
    let places = tally.fired.iter().map(|fired| fired.rule);
    assert!(places.eq(0..u32::try_from(tally.fired.len()).expect("few rules")));
    let concluded: Vec<_> = tally.fired.iter().map(|fired| fired.concluded).collect();
    let sum = tally.graph + concluded.iter().sum::<u64>() - tally.withheld.total();
    assert_eq!(held.len() as u64, sum);
    (held, concluded)
}

/// The triples that some rules add to a graph.
fn added(texts: &[&str], graph: &[&str]) -> BTreeSet<String> {
    let (held, _) = run(texts, graph, WIDE, |done| written(&done));
    held.difference(&lines(graph.iter().copied()))
        .cloned()
        .collect()
}

/// A rule, the least graph on which it concludes, what it concludes there and
/// a graph of the same size on which it does not.
type Case = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
    &'static [&'static str],
);

/// COUNTEREXAMPLE: each form of a rule concludes on the least graph that
/// holds its premises, and concludes nothing when any one premise is gone or
/// a term of it is another. An evaluation that ignored a premise, a constant
/// or a repeated variable would conclude there too.
#[test]
fn each_form_of_a_rule_needs_every_premise() {
    let cases: [Case; 6] = [
        // A join through a variable.
        (
            "?x parent ?y, ?y brother ?z => ?x uncle ?z",
            &["a parent b", "b brother c"],
            &["a uncle c"],
            &["a parent b", "d brother c"],
        ),
        // A constant in the place of the value.
        (
            "?x status \"gold\" => ?x discount \"10\"",
            &["a status \"gold\""],
            &["a discount \"10\""],
            &["a status \"silver\""],
        ),
        // A variable in the place of the attribute.
        (
            "?x ?p ?y, ?p rdf:type Symmetric => ?y ?p ?x",
            &["a p b", "p rdf:type Symmetric"],
            &["b p a"],
            &["a p b", "q rdf:type Symmetric"],
        ),
        // One variable in two places of a frame.
        (
            "?x p ?x => ?x rdf:type Loop",
            &["a p a"],
            &["a rdf:type Loop"],
            &["a p b"],
        ),
        // A head of several frames.
        (
            "?x p ?y => ?x q ?y, ?y r ?x",
            &["a p b"],
            &["a q b", "b r a"],
            &["a s b"],
        ),
        // A body with no variable.
        ("a p b => c q d", &["a p b"], &["c q d"], &["a p c"]),
    ];
    for (rule, graph, expected, other) in cases {
        assert_eq!(added(&[rule], graph), lines(expected.iter().copied()));
        assert_eq!(added(&[rule], other), BTreeSet::new(), "{rule}");
        for gone in graph {
            let rest: Vec<_> = graph.iter().filter(|line| *line != gone).copied().collect();
            assert_eq!(added(&[rule], &rest), BTreeSet::new(), "{rule}");
        }
    }
}

/// INVARIANT: rules feed each other to the least model, a blank node of the
/// graph binds a variable and keeps its label, and no rule or axiom of
/// another regime runs. An empty body states facts.
#[test]
fn rules_reach_the_least_model_and_no_further() {
    let reach = ["?x p ?y => ?x r ?y", "?x r ?y, ?y r ?z => ?x r ?z"];
    let graph = [
        "a p _:b",
        "_:b p c",
        "c p a",
        "C rdfs:subClassOf D",
        "a rdf:type C",
    ];
    let nodes = ["a", "_:b", "c"];
    let pairs = nodes
        .iter()
        .flat_map(|x| nodes.map(|y| format!("{x} r {y}")));
    assert_eq!(added(&reach, &graph), pairs.collect());
    assert_eq!(
        added(&["=> a p b, c p \"x\""], &[]),
        lines(["a p b", "c p \"x\""])
    );
}

/// INVARIANT: the counts name each rule of the caller by its position, also
/// beside a rule that concludes nothing, a rule with several frames in its
/// head and a rule that is stated twice. Counts by the clauses of the theory
/// would move the later ones.
#[test]
fn the_counts_follow_the_rules_of_the_caller() {
    let texts = [
        "?x p ?y =>",
        "?x p ?y => ?x q ?y, ?y q ?x",
        "?x never ?y => ?x q ?y",
        "?x q a => ?x s a",
        "?x q a => ?x s a",
    ];
    let counts = run(&texts, &["a p b"], WIDE, |done| written(&done).1);
    assert_eq!(counts[..3], [0, 2, 0]);
    assert_eq!(counts[3] + counts[4], 1);
}

/// COUNTEREXAMPLE: a conclusion with a literal as its object takes part in
/// the closure and is withheld from the output. A reading that dropped it at
/// once would lose what follows from it.
#[test]
fn a_frame_that_rdf_cannot_state_is_withheld_and_still_used() {
    let texts = ["?x p ?y => ?y of ?x", "?y of ?x => ?x held yes"];
    let (held, withheld) = run(&texts, &["a p \"v\""], WIDE, |done| {
        let tally = done.report.tally.clone().expect("counts");
        (written(&done).0, tally.withheld)
    });
    assert_eq!(held, lines(["a p \"v\"", "a held yes"]));
    assert_eq!((withheld.literal_subject, withheld.total()), (1, 1));
}

/// COUNTEREXAMPLE: a constant of a rule matches the equal RDF term, whatever
/// the case of its language tag, and no other term of the same value, which
/// the fragment states.
#[test]
fn a_constant_is_compared_as_an_rdf_term() {
    let (language, integer) = (
        full("rdf:langString"),
        "http://www.w3.org/2001/XMLSchema#integer",
    );
    let number = |lexical| {
        let datatype = integer;
        Term::Literal(crate::entailment::Literal {
            datatype,
            ..plain(lexical)
        })
    };
    let word = |tag| Term::Literal(tagged(&language, tag));
    for (stated, asked, matches) in [
        (word("en"), word("EN"), true),
        (word("en"), word("de"), false),
        (number("1"), number("1"), true),
        (number("1"), number("01"), false),
    ] {
        let frame = |attribute, value| Frame {
            object: RifTerm::Variable("x"),
            attribute: RifTerm::Constant(Term::Iri(attribute)),
            value: RifTerm::Constant(value),
        };
        let (body, head) = ([frame("p", asked)], [frame("q", Term::Iri("yes"))]);
        let rules = [RifRule {
            body: &body,
            head: &head,
        }];
        let rules = RifRules::new(&rules).expect("admitted");
        // Rules with equal terms have one identity.
        let same = [frame("p", stated)];
        let same = [RifRule {
            body: &same,
            head: &head,
        }];
        let same = RifRules::new(&same).expect("admitted");
        assert_eq!(same.identity() == rules.identity(), matches);
        let graph = [Triple {
            subject: Term::Iri("a"),
            predicate: "p",
            object: stated,
        }];
        let engine = Engine::new(GRANT);
        let done = engine.materialize_rif(&graph, &rules, &WIDE, &Cancellation::new());
        assert_eq!(written(&done).0.contains("a q yes"), matches);
    }
}

/// COUNTEREXAMPLE: each constant that RIF Core cannot state and each variable
/// that no body frame binds is refused at its place, all in one pass. A rule
/// with a free variable in its head would conclude about every term.
#[test]
fn a_rule_outside_the_fragment_is_refused_at_its_place() {
    let text = Text::new([
        "?x p ?y => ?x q ?y",
        "_:b p ?y => ?y ?free ?other",
        "=> a p ?z",
    ]);
    let mut frames = text.frames();
    let inner = Triple {
        subject: Term::Iri("a"),
        predicate: "p",
        object: Term::Iri("b"),
    };
    frames[0][1][0].value = RifTerm::Constant(Term::Triple(&inner));
    let rules = rules(&frames);
    let faults = RifRules::new(&rules).expect_err("no rule is admitted");
    let free = |variable: &str| RifFault::Unsafe {
        variable: variable.into(),
    };
    let found: Vec<_> = faults
        .iter()
        .map(|fault| (fault.path().to_string(), fault.cause().clone()))
        .collect();
    let expected = [
        ("rules[0].head[0].value", RifFault::TripleTerm),
        ("rules[1].body[0].object", RifFault::Blank),
        ("rules[1].head[0].attribute", free("free")),
        ("rules[1].head[0].value", free("other")),
        ("rules[2].head[0].value", free("z")),
    ];
    assert_eq!(
        found,
        expected.map(|(path, fault)| (path.to_string(), fault))
    );
}

#[test]
fn a_built_triple_term_is_no_constant_of_a_rule() {
    let text = Text::new(["?x p a => ?x q a"]);
    let mut frames = text.frames();
    assert!(RifRules::new(&rules(&frames)).is_ok());

    let within = Triple {
        subject: Term::Iri("a"),
        predicate: "p",
        object: Term::Iri("b"),
    };
    let built = RifTerm::Constant(Term::Built(Built {
        within: &within,
        depth: 0,
        node: "n",
    }));
    frames[0][0][0].value = built;
    frames[0][1][0].value = built;
    let rules = rules(&frames);
    let faults = RifRules::new(&rules).expect_err("the rule is refused");
    let found: Vec<_> = faults
        .iter()
        .map(|fault| (fault.path().to_string(), fault.cause().clone()))
        .collect();
    let expected = ["rules[0].body[0].value", "rules[0].head[0].value"];
    assert_eq!(
        found,
        expected.map(|path| (path.to_string(), RifFault::TripleTerm))
    );
}

fn identity(rule: &str) -> Digest {
    let text = Text::new([rule]);
    let frames = text.frames();
    let rules = rules(&frames);
    RifRules::new(&rules).expect("admitted").identity()
}

/// INVARIANT: the identity of the rules does not depend on the names of the
/// variables, and it tells apart rules that differ in which places share a
/// variable, in a constant, in its kind or in the part that holds a frame.
#[test]
fn the_identity_names_what_the_rules_state() {
    let rule = identity("?x p ?y => ?x q ?y");
    assert_eq!(rule, identity("?y p ?z => ?y q ?z"));
    let others = [
        "?x p ?x => ?x q ?x",
        "?x p ?y => ?y q ?x",
        "?x p ?y => ?x r ?y",
        "?x p ?y, ?x q ?y =>",
        "?x p \"y\" => ?x q \"y\"",
        "?x p y => ?x q y",
    ];
    let distinct: BTreeSet<_> = others.into_iter().map(identity).chain([rule]).collect();
    assert_eq!(distinct.len(), others.len() + 1);
}

/// COUNTEREXAMPLE: the checker refuses a closure of the rules with a row
/// removed, with a conclusion that no step derives and with a step that names
/// another rule.
#[test]
fn a_corrupted_closure_of_the_rules_is_refused() {
    let texts = ["?x p ?y => ?x q ?y", "?x q ?y => ?y r ?x"];
    let refusal = |change: &dyn Fn(&mut crate::Closure)| -> Mismatch {
        run(&texts, &["a p b"], WIDE, |done| {
            let mut certificate = done.certificate.expect("evidence");
            let Grounds::Closure(closure) = &mut certificate.grounds else {
                panic!("no rule creates a node");
            };
            change(closure);
            match Engine::new(GRANT).verify_closure(&certificate) {
                Err(Unverified::Mismatch(mismatch)) => mismatch,
                other => panic!("the certificate is corrupted: {other:?}"),
            }
        })
    };
    let missing = refusal(&|closure| {
        let table = &mut closure.interpretation.tables[0];
        table.rows = table.rows[1..].into();
    });
    assert!(matches!(
        missing,
        Mismatch::Asserted { .. } | Mismatch::Law { .. }
    ));
    refusal(&|closure| {
        let steps = &mut closure.derivation.steps;
        *steps = steps[..steps.len() - 1].into();
    });
    refusal(&|closure| {
        for step in &mut closure.derivation.steps {
            if let crate::Step::Rule { rule, .. } = step {
                *rule = 1 - *rule;
            }
        }
    });
}

/// INVARIANT: a run that stops at any ceiling of the steps or of a quantity
/// returns no triple and continues to the result of one run. At the ceiling
/// that a complete run states as its need, it ends.
#[test]
fn a_run_resumed_from_any_ceiling_is_the_uninterrupted_one() {
    let texts = [
        "?x p ?y => ?x r ?y",
        "?x r ?y, ?y r ?z => ?x r ?z, ?z s \"v\"",
    ];
    let graph = ["a p b", "b p a"];
    let quantities = Quantity::ALL.into_iter().map(Some);
    let result = |done: &RifMaterialized<'_, '_>| {
        let run = done.report.run.expect("a run");
        (written(done), done.report.closure, run.snapshot)
    };
    let (whole, needs) = run(&texts, &graph, WIDE, |done| {
        let run = done.report.run.expect("a run");
        let need =
            |limit: Option<Quantity>| limit.map_or(run.spend.total(), |limit| run.peak.of(limit));
        let limits = [None].into_iter().chain(quantities);
        let needs: Vec<_> = limits.map(|limit| (limit, need(limit))).collect();
        (result(&done), needs)
    });
    for (limit, need) in needs {
        let capped = |amount| super::super::capping(WIDE, limit, amount);
        let mut ceiling = 0;
        let mut bounded = 0;
        while ceiling < need {
            ceiling = run(&texts, &graph, capped(ceiling), |stopped| {
                assert!(stopped.triples.is_none() && stopped.certificate.is_none());
                let Evaluation::Stopped(Stop::BudgetExhausted(bound)) = stopped.report.evaluation
                else {
                    panic!("the run stopped at its ceiling");
                };
                assert!(bound.observed > ceiling && bound.observed <= need);
                let partial = stopped
                    .partial()
                    .expect("a stopped run has a partial result");
                let held = partial.record.positions() > 0;
                let status = if held {
                    StratumStatus::LowerBound
                } else {
                    StratumStatus::Withheld
                };
                assert_eq!(stopped.stratum_status(), Some(status));
                let spend = stopped.report.run.expect("a run").spend;
                assert_eq!(partial.work.steps, spend.total());
                bounded += u32::from(held);
                let continuation = stopped.continuation.expect("a stopped run continues");
                let done = Engine::new(GRANT).resume_rif(&WIDE, continuation, &Cancellation::new());
                assert_eq!(result(&done), whole);
                bound.observed
            });
        }
        assert_eq!(ceiling, need);
        // The steps also end a run after it has derived a row.
        assert!(limit.is_some() || bounded > 0);
        assert_eq!(
            run(&texts, &graph, capped(need), |done| result(&done)),
            whole
        );
    }
}

/// INVARIANT: each rule takes a step of the reading, one that concludes
/// nothing included, so a ceiling stops the reading of any number of rules.
#[test]
fn a_rule_that_concludes_nothing_is_paid_for() {
    let reading = |texts: &[&str]| {
        run(texts, &["a p b"], WIDE, |done| {
            done.report.run.expect("a run").spend.reading
        })
    };
    assert_eq!(reading(&["?x p ?y =>"; 5]), reading(&[]) + 5);
}

/// INVARIANT: a variable takes a triple term of the graph as its value, and
/// the triple inside it is no premise.
#[test]
fn a_variable_binds_a_triple_term_as_one_value() {
    let text = Text::new(["?x p ?y => ?x q ?y", "?x inner ?y => ?x q ?y"]);
    let frames = text.frames();
    let rules = rules(&frames);
    let rules = RifRules::new(&rules).expect("admitted");
    let inner = Triple {
        subject: Term::Iri("c"),
        predicate: "inner",
        object: Term::Iri("d"),
    };
    let graph = [super::quoting(&inner)];
    let done = Engine::new(GRANT).materialize_rif(&graph, &rules, &WIDE, &Cancellation::new());
    let expected = ["r p <<c inner d>>", "r q <<c inner d>>"];
    assert_eq!(written(&done).0, lines(expected));
}

/// COUNTEREXAMPLE: a resumed run above the host grant is refused and returns
/// its continuation, from which an admitted run still ends.
#[test]
fn a_refused_resumption_returns_its_continuation() {
    let texts = ["?x p ?y => ?x q ?y"];
    let stopped = ResourceEnvelope { steps: 1, ..WIDE };
    run(&texts, &["a p b"], stopped, |stopped| {
        let engine = Engine::new(GRANT);
        let above = ResourceEnvelope {
            steps: WIDE.steps + 1,
            ..WIDE
        };
        let continuation = stopped.continuation.expect("a stopped run continues");
        let refused = engine.resume_rif(&above, continuation, &Cancellation::new());
        assert!(matches!(refused.report.input, Input::Invalid(_)));
        assert!(refused.report.run.is_none() && refused.triples.is_none());
        let continuation = refused.continuation.expect("the continuation is returned");
        let done = engine.resume_rif(&WIDE, continuation, &Cancellation::new());
        assert_eq!(written(&done).0, lines(["a p b", "a q b"]));
    });
}
