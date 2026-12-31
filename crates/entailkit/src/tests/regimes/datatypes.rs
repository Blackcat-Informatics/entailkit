// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Checked datatype consequences and their RDF projection.

use alloc::format;
use alloc::string::ToString as _;
use alloc::vec::Vec;

use entailkit_session::Ledger;

use super::{
    Cancellation, Cause, Completeness, Engine, GRANT, GraphFault, Grounds, Input, Literal,
    Mismatch, Profile, Program, Regime, Rule, Term, Triple, Unverified, WIDE, capped, complete,
    fired, plain, quoting, withheld,
};
use crate::Amounts;
use crate::entailment::{Boundary, Datatype as D};

pub(super) fn stated(datatype: D, lexical: &str) -> Triple<'_> {
    Triple {
        subject: Term::Iri("s"),
        predicate: "p",
        object: Term::Literal(Literal {
            datatype: datatype.iri(),
            ..plain(lexical)
        }),
    }
}

/// The unconditional rule covers the entire map. An object without
/// a value gives neither a membership nor an equality.
#[test]
fn the_map_and_the_terms_outside_it_are_explicit() {
    let empty = complete(Profile::D, &[]);
    assert_eq!(fired(&empty), [(Rule::DtType1, 32)]);
    let output = empty.triples.as_ref().unwrap();
    assert_eq!(output.len(), 32);
    assert_eq!(empty.report.datatype_map, D::ALL);
    for datatype in empty.report.datatype_map {
        assert_ne!(datatype.restriction(), "");
        assert!(output.iter().any(|row| row
            == Triple {
                subject: Term::Iri(datatype.iri()),
                predicate: "http://www.w3.org/1999/02/22-rdf-syntax-ns#type",
                object: Term::Iri("http://www.w3.org/2000/01/rdf-schema#Datatype"),
            }));
    }
    let inner = stated(D::Double, "1");
    let mut outside = inner;
    outside.object = Term::Literal(Literal {
        datatype: "urn:unknown",
        ..plain("1")
    });
    let graph = [outside, stated(D::XmlLiteral, "<a/>"), quoting(&inner)];
    let done = complete(Profile::D, &graph);
    assert_eq!(fired(&done), fired(&empty));
    assert_eq!(
        done.report.datatypes,
        Some(Boundary {
            outside: 1,
            restricted: 1,
            ..Boundary::default()
        })
    );

    let bad = [inner, stated(D::Integer, "1.0")];
    let rejected = capped(Profile::D, &bad, WIDE.steps);
    assert!(rejected.triples.is_none() && rejected.certificate.is_none());
    let Input::Invalid(faults) = rejected.report.input else {
        panic!("an invalid lexical form must fail");
    };
    let [fault] = faults.diagnostics() else {
        panic!("one bad object")
    };
    assert_eq!(fault.path().to_string(), "triples[1].object");
    assert_eq!(
        fault.cause(),
        &Cause::Graph(GraphFault::IllTyped(D::Integer))
    );
}

/// A single double supplies two types and its own representative.
/// Corrupting the literal-subject conclusions must fail even though
/// those rows never reach an RDF triple.
#[test]
fn the_certificate_covers_the_withheld_rows() {
    let graph = [stated(D::Double, "1")];
    let done = complete(Profile::D, &graph);
    assert_eq!(
        fired(&done),
        [(Rule::DtType1, 32), (Rule::DtType2, 2), (Rule::DtEq, 1)]
    );
    assert_eq!(withheld(&done).literal_subject, 3);
    let mut certificate = done.certificate.unwrap();
    let triples = Program::relation(&certificate.theory).unwrap();
    let Grounds::Closure(closure) = &mut certificate.grounds else {
        panic!("D creates no node")
    };
    let tables = &mut closure.interpretation.tables;
    let literal = tables
        .iter()
        .find(|table| table.relation != triples)
        .unwrap()
        .rows[0][0];
    let table = tables
        .iter_mut()
        .find(|table| table.relation == triples)
        .unwrap();
    let mut rows = table.rows.to_vec();
    rows.retain(|row| row[0] != literal);
    assert_eq!(rows.len(), 33);
    table.rows = rows.into();
    assert!(matches!(
        Engine::new(GRANT).verify_closure(&certificate),
        Err(Unverified::Mismatch(Mismatch::Law { .. }))
    ));
}

/// Value identity leaves RDF terms intact. The same value class has the
/// same representative in either input order and after a stopped run.
#[test]
fn distinct_terms_share_only_their_data_value() {
    let mut graph = [
        stated(D::Decimal, "1"),
        stated(D::Decimal, "1.0"),
        stated(D::Integer, "1"),
        stated(D::Float, "1"),
        stated(D::Double, "1"),
        stated(D::Float, "0"),
        stated(D::Float, "-0"),
        stated(D::Double, "0"),
        stated(D::Double, "-0"),
        stated(D::Double, "1"),
    ];
    let whole = complete(Profile::D, &graph);
    let counts = whole.report.datatypes.unwrap();
    assert_eq!((counts.admitted, counts.classes), (9, 7));
    assert_eq!(whole.triples.as_ref().unwrap().len(), 41);
    for triple in &graph {
        assert!(
            whole
                .triples
                .as_ref()
                .unwrap()
                .iter()
                .any(|row| *triple == row)
        );
    }
    graph.reverse();
    let reversed = complete(Profile::D, &graph);
    assert_eq!(reversed.report.closure, whole.report.closure);
    let last = reversed.report.run.unwrap().spend.total();
    let stopped = capped(Profile::D, &graph, last - 1);
    assert_eq!(stopped.report.completeness, Completeness::Incomplete);
    assert!(stopped.triples.is_none() && stopped.report.datatypes.is_none());
    let regime = Regime {
        profile: Profile::D,
        resource: WIDE,
    };
    let resumed = Engine::new(GRANT).resume_materialization(
        &graph,
        &regime,
        stopped.continuation.unwrap(),
        &Cancellation::new(),
    );
    assert_eq!(resumed.report.datatypes, Some(counts));
    assert_eq!(resumed.report.closure, whole.report.closure);
    assert_eq!(resumed.triples, whole.triples);
}

/// Every distinct double supplies one assertion, its kind, its
/// representative and three conclusions. The fixed map contributes 32 more
/// rows, and the one kind of all the doubles has two memberships.
/// A pass over every pair would also break the work bound.
#[test]
fn distinct_values_keep_rows_and_steps_linear() {
    let mut previous = None;
    for n in [8, 64, 512] {
        let text: Vec<_> = (0..n).map(|i| i.to_string()).collect();
        let graph: Vec<_> = text.iter().map(|word| stated(D::Double, word)).collect();
        let done = complete(Profile::D, &graph);
        let certificate = done.certificate.unwrap();
        let Grounds::Closure(closure) = certificate.grounds else {
            panic!("D creates no node")
        };
        let rows: usize = closure
            .interpretation
            .tables
            .iter()
            .map(|t| t.rows.len())
            .sum();
        assert_eq!(rows, 32 + 2 + 6 * n);
        assert_eq!(done.report.datatypes.unwrap().classes, n as u64);
        let steps = done.report.run.unwrap().spend.total();
        if let Some(before) = previous {
            assert!(steps > before && steps <= 10 * before);
        }
        previous = Some(steps);
    }
}

/// A common prefix must be paid for again during value comparisons.
/// Subtract the ordinary graph read to isolate the datatype work.
#[test]
fn grouping_charges_repeated_reads_of_long_prefixes() {
    let extra = |prefix: &str| {
        let words: Vec<_> = (0..32).map(|i| format!("{prefix}{i:02}")).collect();
        let graph: Vec<_> = words.iter().map(|word| stated(D::String, word)).collect();
        let cost = |profile| {
            let mut ledger = Ledger::new(WIDE.steps, Amounts::UNBOUNDED, &Cancellation::new());
            Program::read(profile, &graph, &mut ledger).unwrap();
            ledger.spend().reading
        };
        cost(Profile::D) - cost(Profile::Simple)
    };
    let prefix = "x".repeat(64 * 16);
    // Each of five levels reads at least 16 pairs of 16-block prefixes.
    assert!(extra(&prefix) >= extra("") + 5 * 16 * 2 * 16);
}
