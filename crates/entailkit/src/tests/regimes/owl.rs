// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! OWL RL through the public materialization and certificate boundary.

use super::datatypes::stated;
use super::*;
use crate::entailment::Datatype;
use alloc::boxed::Box;

mod examples;

const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const RANGE: &str = "http://www.w3.org/2000/01/rdf-schema#range";
const FUNCTIONAL: &str = "http://www.w3.org/2002/07/owl#FunctionalProperty";
const SAME: &str = "http://www.w3.org/2002/07/owl#sameAs";

fn iri<'a>(s: &'a str, p: &'a str, o: &'a str) -> Triple<'a> {
    Triple {
        subject: Term::Iri(s),
        predicate: p,
        object: Term::Iri(o),
    }
}

const RESOURCE: ResourceEnvelope = ResourceEnvelope {
    steps: 1 << 30,
    expanded_occurrences: 1 << 26,
    source_units: 1 << 24,
    ..WIDE
};

fn engine() -> Engine {
    Engine::new(HostGrant {
        resource: RESOURCE,
        ..GRANT
    })
}

fn run<'g, 'a>(profile: Profile, graph: &'g [Triple<'a>]) -> Materialized<'g, 'a> {
    let done = engine().materialize(
        graph,
        &Regime {
            profile,
            resource: RESOURCE,
        },
        &Cancellation::new(),
    );
    assert_eq!(done.report.input, Input::Valid);
    assert_eq!(
        done.report.evaluation,
        Evaluation::Completed,
        "{:?}",
        done.report.run
    );
    assert!(
        engine()
            .verify_closure(done.certificate.as_ref().unwrap())
            .is_ok()
    );
    done
}

#[test]
fn range_checks_the_inferred_type_of_a_literal() {
    let bad = [
        iri("p", RANGE, Datatype::Integer.iri()),
        stated(Datatype::String, "cat"),
    ];
    let good = [iri("p", RANGE, Datatype::String.iri()), bad[1]];
    assert!(run(Profile::OwlRl, &good).triples.is_some());
    for assertion in bad {
        assert!(run(Profile::OwlRl, &[assertion]).triples.is_some());
    }
    let done = run(Profile::OwlRl, &bad);
    assert!(done.triples.is_none());
    let clash = done.report.clash.unwrap();
    assert_eq!(clash.rule, Rule::DtNotType);
    let inferred = done
        .report
        .matched
        .iter()
        .find(|row| {
            row.terms
                == [
                    bad[1].object,
                    Term::Iri(TYPE),
                    Term::Iri(Datatype::Integer.iri()),
                ]
        })
        .expect("the internal literal type is part of the proof");
    let mut certificate = done.certificate.unwrap();
    let Grounds::Closure(closure) = &mut certificate.grounds else {
        panic!("expected a finite proof")
    };
    let Step::Rule { premises, .. } = &mut closure.derivation.steps[inferred.step as usize] else {
        panic!("expected the range rule")
    };
    let &[_, assertion] = premises.as_ref() else {
        panic!("expected the range and assertion")
    };
    *premises = Box::new([assertion]);
    assert!(matches!(
        engine().verify_closure(&certificate),
        Err(Unverified::Mismatch(_))
    ));
}

#[test]
fn a_functional_property_cannot_identify_distinct_values() {
    let functional = iri("p", TYPE, FUNCTIONAL);
    let good = [
        functional,
        stated(Datatype::Integer, "1"),
        stated(Datatype::Integer, "01"),
    ];
    assert!(run(Profile::OwlRl, &good).triples.is_some());
    let graph = [
        functional,
        stated(Datatype::Float, "1"),
        stated(Datatype::Decimal, "1"),
    ];
    for i in 0..graph.len() {
        let mut fewer = graph.to_vec();
        fewer.remove(i);
        let near = run(Profile::OwlRl, &fewer);
        assert!(near.triples.is_some());
        assert!(!fired(&near).iter().any(|&(r, _)| r == Rule::DtDiff));
    }
    let done = run(Profile::OwlRl, &graph);
    assert_eq!(done.report.clash.unwrap().rule, Rule::EqDiff1);
    for rule in [Rule::PrpFp, Rule::DtDiff, Rule::EqDiff1] {
        assert!(fired(&done).iter().any(|&(r, _)| r == rule));
    }
    let mut certificate = done.certificate.unwrap();
    let clash = certificate.clash.take();
    assert!(matches!(
        engine().verify_closure(&certificate),
        Err(Unverified::Mismatch(_))
    ));
    certificate.clash = clash;
    let difference = done
        .report
        .matched
        .iter()
        .find(|row| row.terms[1] == Term::Iri("http://www.w3.org/2002/07/owl#differentFrom"))
        .expect("the clash needs a difference");
    let Grounds::Closure(closure) = &mut certificate.grounds else {
        panic!("expected a finite proof")
    };
    let Step::Rule { rule, .. } = closure.derivation.steps[difference.step as usize] else {
        panic!("expected an inferred difference")
    };
    let head = certificate.theory.rules()[rule as usize]
        .definite_head()
        .unwrap();
    let entailkit_terms::Term::App { arguments, .. } =
        certificate.theory.terms().term(head.term).unwrap()
    else {
        panic!("expected a triple")
    };
    let table = closure
        .interpretation
        .tables
        .iter_mut()
        .find(|table| table.relation == head.relation)
        .unwrap();
    let mut rows = table.rows.to_vec();
    let at = rows.iter().position(|row| row[1] == arguments[1]).unwrap();
    rows.remove(at);
    table.rows = rows.into();
    assert!(matches!(
        engine().verify_closure(&certificate),
        Err(Unverified::Mismatch(Mismatch::Law { .. }))
    ));
}

/// The numbers of sixteen values have two digits of two bits. Each pair
/// below differs in one digit alone, and each direction of its equality
/// needs a rule of its own. A second spelling of a value has its number.
#[test]
fn a_difference_in_either_digit_is_found_in_both_directions() {
    let words: Vec<_> = (10..26).map(|i| i.to_string()).collect();
    let mut graph = alloc::vec![iri("functional", TYPE, FUNCTIONAL)];
    graph.extend(words.iter().map(|word| stated(Datatype::Integer, word)));
    let equated = |other| {
        let mut graph = graph.clone();
        for word in ["10", other] {
            graph.push(Triple {
                predicate: "functional",
                ..stated(Datatype::Integer, word)
            });
        }
        let done = run(Profile::OwlRl, &graph);
        let clash = done.report.clash.as_ref().map(|clash| clash.rule);
        let found = fired(&done);
        let found = found.iter().find(|&&(rule, _)| rule == Rule::DtDiff);
        (clash, found.map_or(0, |&(_, count)| count))
    };
    for (digit, other) in [("low", "11"), ("low", "12"), ("high", "14"), ("high", "18")] {
        assert_eq!(equated(other), (Some(Rule::EqDiff1), 2), "{digit} {other}");
    }
    assert_eq!(equated("010"), (None, 0));
}

/// The name tests cover ASCII, so `π` has an unknown membership in
/// `xsd:Name`, and so has `π x`. `a b` lies outside it, with the same known
/// memberships as `π x`, so a kind must hold what its values lie outside.
#[test]
fn an_unknown_membership_refuses_nothing() {
    let typed = |word| Triple {
        predicate: "typed",
        ..stated(Datatype::String, word)
    };
    let range = iri("typed", RANGE, Datatype::Name.iri());
    let other = stated(Datatype::String, "a b");
    for (word, refused) in [("π", None), ("π x", None), ("c d", Some(Rule::DtNotType))] {
        let clash = run(Profile::OwlRl, &[other, range, typed(word)])
            .report
            .clash;
        assert_eq!(clash.map(|clash| clash.rule), refused, "{word}");
    }
}

/// The digits of a value follow the names of the terms and not the order in
/// which the graph gives them.
#[test]
fn the_closure_of_several_values_ignores_the_order_of_the_graph() {
    let words = ["12", "3", "045", "45", "7"];
    let mut graph = words.map(|word| stated(Datatype::Integer, word));
    let forward = run(Profile::OwlRl, &graph).report.closure;
    graph.reverse();
    assert_eq!(run(Profile::OwlRl, &graph).report.closure, forward);
}

/// Values of several kinds stand in one graph. Each is refused by a range
/// that its own kind lies outside, and by none that it belongs to.
#[test]
fn a_literal_is_refused_by_what_its_own_kind_lies_outside() {
    use Datatype as D;
    let cases = [
        (D::String, "cat", D::String, D::Integer),
        (D::Integer, "1", D::Decimal, D::NegativeInteger),
        (D::Integer, "-1", D::NegativeInteger, D::NonNegativeInteger),
        (D::Double, "1", D::Double, D::Float),
        (D::Boolean, "true", D::Boolean, D::String),
    ];
    let values = cases.map(|(datatype, word, ..)| stated(datatype, word));
    for (value, (.., within, outside)) in values.into_iter().zip(cases) {
        for (range, refused) in [(within, None), (outside, Some(Rule::DtNotType))] {
            let mut graph = values.to_vec();
            graph.push(iri("typed", RANGE, range.iri()));
            graph.push(Triple {
                predicate: "typed",
                ..value
            });
            let clash = run(Profile::OwlRl, &graph).report.clash;
            assert_eq!(
                clash.map(|clash| clash.rule),
                refused,
                "{value:?} {range:?}"
            );
        }
    }
}

#[test]
fn an_empty_violation_table_is_required_evidence() {
    let mut certificate = run(Profile::OwlRl, &[]).certificate.unwrap();
    let root = Program::root(&certificate.theory).unwrap();
    let Grounds::Closure(closure) = &mut certificate.grounds else {
        panic!("expected a finite proof")
    };
    let mut tables = closure.interpretation.tables.to_vec();
    tables.retain(|table| table.relation != root);
    closure.interpretation.tables = tables.into();
    assert!(matches!(
        engine().verify_closure(&certificate),
        Err(Unverified::Mismatch(Mismatch::Uncovered))
    ));
}

#[test]
fn the_domain_projection_retains_explicit_triples_and_inferred_ranges() {
    let language = full("rdf:langString");
    let label = |lexical, tag| Triple {
        subject: Term::Iri("team"),
        predicate: "label",
        object: Term::Literal(Literal {
            lexical,
            ..tagged(&language, tag)
        }),
    };
    let graph = [
        iri("parent", RANGE, "Organization"),
        iri("team", "parent", "firm"),
        iri("team", SAME, "team"),
        iri("label", RANGE, &language),
        label("测试中文", "zh"),
        label("Test English", "en"),
    ];
    let full = run(Profile::OwlRl, &graph);
    let domain = run(Profile::OwlRlDomain, &graph);
    let tally = domain.report.tally.unwrap();
    assert_eq!(tally.domain, 1);
    assert_eq!(domain.report.datatypes.unwrap().outside, 2);
    let reflexive = iri("firm", SAME, "firm");
    let axiom = iri(
        Datatype::Double.iri(),
        TYPE,
        "http://www.w3.org/2000/01/rdf-schema#Datatype",
    );
    for consequence in [reflexive, axiom] {
        assert!(
            full.triples
                .as_ref()
                .unwrap()
                .iter()
                .any(|t| t == consequence)
        );
        assert!(
            !domain
                .triples
                .as_ref()
                .unwrap()
                .iter()
                .any(|t| t == consequence)
        );
    }
    assert_eq!(tally.omitted, tally.builtins);
    let triples = domain.triples.unwrap();
    assert_eq!(triples.len(), graph.len() + 1);
    assert_eq!(
        full.triples.unwrap().len(),
        triples.len() + usize::try_from(tally.omitted).unwrap()
    );
    for assertion in graph {
        assert!(triples.iter().any(|t| t == assertion));
    }
    assert!(
        triples
            .iter()
            .any(|t| t == iri("firm", TYPE, "Organization"))
    );
}

/// Reflexive equality must not scan the whole table for each distinct
/// literal. A single functional pair also needs a checked difference.
#[test]
fn distinct_values_keep_rows_and_steps_linear_even_with_one_clash() {
    for clash in [false, true] {
        let mut prior: Option<(usize, u64)> = None;
        for count in [8, 64, 512] {
            let spellings: Vec<_> = (0..count).map(|i| i.to_string()).collect();
            let mut graph: Vec<_> = spellings
                .iter()
                .map(|s| stated(Datatype::Double, s))
                .collect();
            if clash {
                graph[0].predicate = "functional";
                graph[1].predicate = "functional";
                graph.push(iri("functional", TYPE, FUNCTIONAL));
            }
            let done = run(Profile::OwlRl, &graph);
            assert_eq!(
                done.report.clash.map(|c| c.rule),
                clash.then_some(Rule::EqDiff1)
            );
            let Grounds::Closure(closure) = done.certificate.unwrap().grounds else {
                panic!("expected a finite proof")
            };
            let rows = closure
                .interpretation
                .tables
                .iter()
                .map(|t| t.rows.len())
                .sum::<usize>();
            let steps = done.report.run.unwrap().spend.total();
            if let Some((last_rows, last_steps)) = prior {
                assert!(
                    rows > last_rows && rows <= 10 * last_rows,
                    "{last_rows} to {rows}"
                );
                assert!(
                    steps > last_steps && steps <= 10 * last_steps,
                    "step growth outside the bound for {count} terms with clash {clash}"
                );
            }
            prior = Some((rows, steps));
        }
    }
}
