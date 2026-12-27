// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Materializations that stop and are continued.

use alloc::vec::Vec;

use super::{GRANT, Graph, WIDE, capped, complete};
use crate::entailment::{Profile, Triple};
use crate::{
    Cancellation, Cause, Completeness, Engine, Evaluation, Grounds, Input,
    MaterializationContinuation, Materialized, Quantity, Regime, RequestError, ResourceEnvelope,
    Stop,
};

/// A graph that fires a recursive rule under the six rules and creates a
/// node for a literal under RDF.
fn graph() -> Graph {
    Graph::new(["C rdfs:subClassOf D", "D rdfs:subClassOf C", "a p \"x\""])
}

/// The wide ceilings with one of them in place.
fn capping(quantity: Option<Quantity>, amount: u64) -> ResourceEnvelope {
    super::super::capping(WIDE, quantity, amount)
}

/// The least ceiling under which a complete run ends.
fn need(whole: &Materialized<'_>, quantity: Option<Quantity>) -> u64 {
    let run = whole.report.run.expect("a run");
    quantity.map_or(run.spend.total(), |quantity| run.peak.of(quantity))
}

fn start<'a>(
    graph: &[Triple<'a>],
    profile: Profile,
    resource: ResourceEnvelope,
) -> Materialized<'a> {
    let regime = Regime { profile, resource };
    Engine::new(GRANT).materialize(graph, &regime, &Cancellation::new())
}

fn resume<'a>(
    graph: &[Triple<'a>],
    profile: Profile,
    resource: ResourceEnvelope,
    continuation: MaterializationContinuation<'a>,
) -> Materialized<'a> {
    let regime = Regime { profile, resource };
    Engine::new(GRANT).resume_materialization(graph, &regime, continuation, &Cancellation::new())
}

/// Checks that a run that continued others returns what one run returns.
fn same(done: &Materialized<'_>, whole: &Materialized<'_>) {
    assert_eq!(done.report.evaluation, Evaluation::Completed);
    assert_eq!(done.triples, whole.triples);
    let (found, expected) = (&done.report, &whole.report);
    assert_eq!(found.completeness, expected.completeness);
    assert_eq!(found.tally, expected.tally);
    assert_eq!(found.members, expected.members);
    assert_eq!(found.closure, expected.closure);
    let snapshot = |done: &Materialized<'_>| done.report.run.expect("a run").snapshot;
    assert_eq!(snapshot(done), snapshot(whole));
    assert!(done.continuation.is_none());
}

/// The ceiling at which a stopped run would have taken one reservation
/// more. Every ceiling below it stops the run at the same place.
fn next(stopped: &Materialized<'_>, quantity: Option<Quantity>) -> u64 {
    let Evaluation::Stopped(stop @ Stop::BudgetExhausted(bound)) = stopped.report.evaluation else {
        panic!("the run stopped at its ceiling");
    };
    assert_eq!(stop.quantity(), quantity);
    bound.observed
}

/// INVARIANT: a run that stops at any ceiling below what it needs, of the
/// steps or of any quantity, returns no triple and names the ceiling, and
/// the run that continues it returns what an uninterrupted run returns. At
/// what it needs, which a complete run states, and above it the run ends. A
/// continuation that kept a half-applied step would give another closure for
/// some ceiling, and a quantity that is used and not reserved would end below
/// its need.
fn resumes_from_every_ceiling(profile: Profile) {
    let graph = graph();
    let graph = graph.triples();
    let quantities = Quantity::ALL.into_iter().map(Some);
    let limits: Vec<_> = [None].into_iter().chain(quantities).collect();
    let whole = complete(profile, &graph);
    let certificate = whole.certificate.as_ref().expect("a certificate");
    let proof = match &certificate.grounds {
        Grounds::Closure(closure) => closure.bytes(),
        Grounds::Chase(chase) => chase.bytes(),
    };
    assert_eq!(need(&whole, Some(Quantity::ProofBytes)), proof);
    let names = certificate.theory.terms().bytes();
    assert!(need(&whole, Some(Quantity::TermBytes)) >= names);
    for &limit in &limits {
        let need = need(&whole, limit);
        let (mut ceiling, mut admitted) = (0, 0);
        while ceiling < need {
            let stopped = start(&graph, profile, capping(limit, ceiling));
            let reached = next(&stopped, limit);
            assert!(reached > ceiling && reached <= need);
            ceiling = reached;
            assert!(stopped.triples.is_none() && stopped.certificate.is_none());
            assert_eq!(stopped.report.completeness, Completeness::Incomplete);
            let continuation = stopped.continuation.expect("a stopped run continues");
            let carried = continuation.work();
            admitted += u64::from(continuation.snapshot().is_some());
            let done = resume(&graph, profile, WIDE, continuation);
            same(&done, &whole);
            assert_eq!(done.report.run.expect("a run").carried, carried);
        }
        assert_eq!(ceiling, need);
        // The names of a least model are all stated with its theory.
        let stated = limit == Some(Quantity::TermBytes) && !profile.creates_nodes();
        assert_eq!(admitted > 0, !stated);
        for enough in [need, need + 1] {
            same(&start(&graph, profile, capping(limit, enough)), &whole);
        }
    }
}

#[test]
fn a_least_model_resumed_from_any_ceiling_is_the_uninterrupted_one() {
    resumes_from_every_ceiling(Profile::RdfsSix);
}

#[test]
fn a_chased_model_resumed_from_any_ceiling_is_the_uninterrupted_one() {
    resumes_from_every_ceiling(Profile::Rdf);
}

/// INVARIANT: the step ceiling bounds the runs of a chain together. Each
/// run that a ceiling stops carries every step before it, output included,
/// and a chain of several stops and a cancellation ends as one run does. A
/// run that is cancelled before it does anything states as its peak what the
/// runs before it left.
#[test]
fn a_chain_of_stops_ends_as_one_run_and_shares_one_ceiling() {
    let graph = graph();
    let graph = graph.triples();
    for profile in [Profile::RdfsSix, Profile::Rdf] {
        let whole = complete(profile, &graph);
        let need = whole.report.run.expect("a run").spend.total();
        let mut ceiling = need / 4;
        let mut further = [need / 2, 2 * need].into_iter();
        let mut done = capped(profile, &graph, ceiling);
        let mut stops = 0;
        while let Some(continuation) = done.continuation.take() {
            let carried = continuation.work();
            assert!(carried.steps <= ceiling);
            stops += 1;

            let kept = continuation.taken().held;
            let admitted = continuation.snapshot().is_some();
            assert_eq!(kept.of(Quantity::TermBytes) > 0, admitted);
            let cancellation = Cancellation::new();
            cancellation.cancel();
            let regime = Regime {
                profile,
                resource: WIDE,
            };
            let engine = Engine::new(GRANT);
            let cancelled =
                engine.resume_materialization(&graph, &regime, continuation, &cancellation);
            let stop = Evaluation::Stopped(Stop::Cancelled);
            assert_eq!(cancelled.report.evaluation, stop);
            let peak = cancelled.report.run.expect("a run").peak;
            for quantity in [Quantity::Facts, Quantity::TermBytes, Quantity::Joins] {
                assert_eq!(peak.of(quantity), kept.of(quantity));
            }
            let control = peak.of(Quantity::Memory) - kept.of(Quantity::Memory);
            assert_eq!(control, entailkit_session::CONTROL);
            let continuation = cancelled.continuation.expect("it continues");
            assert_eq!(continuation.work(), carried);

            let idle = resume(&graph, profile, capping(None, carried.steps), continuation);
            assert!(next(&idle, None) > carried.steps);
            let continuation = idle.continuation.expect("it continues");

            ceiling += further.next().expect("two extensions are enough");
            done = resume(&graph, profile, capping(None, ceiling), continuation);
            let run = done.report.run.expect("a run");
            assert_eq!(run.carried, carried);
            assert!(run.spend.total() + carried.steps <= ceiling);
        }
        assert!(stops > 1);
        same(&done, &whole);
    }
}

/// BOUNDARY: a run that stopped before its theory was admitted is continued
/// with its own graph and profile only. A graph that differs in its last
/// triple alone, the same triples in another order, triples that are no
/// graph and another profile are refused, and each returns the continuation
/// as it was given. A binding by what the stopped run had read would take
/// the first of them.
#[test]
fn a_run_that_stopped_before_admission_is_bound_to_its_graph() {
    let owned = graph();
    let graph = owned.triples();
    let last = graph.len() - 1;
    let mut tail = graph.clone();
    tail[last] = graph[0];
    let reversed: Vec<Triple<'_>> = graph.iter().rev().copied().collect();
    let mut faulty = graph.clone();
    faulty[last].subject = graph[last].object;
    for profile in [Profile::RdfsSix, Profile::Rdf] {
        let whole = complete(profile, &graph);
        let stopped = capped(profile, &graph, 1).continuation;
        let mut continuation = stopped.expect("a stopped run continues");
        assert!(continuation.snapshot().is_none());
        let work = continuation.work();
        let cases = [
            (&tail, profile, Some(RequestError::OtherGraph)),
            (&reversed, profile, Some(RequestError::OtherGraph)),
            (&faulty, profile, None),
            (&graph, Profile::Simple, Some(RequestError::OtherProfile)),
        ];
        for (graph, profile, expected) in cases {
            let done = resume(graph, profile, WIDE, continuation);
            assert!(done.triples.is_none());
            let Input::Invalid(rejection) = &done.report.input else {
                panic!("the continuation is refused");
            };
            let cause = rejection.diagnostics()[0].cause();
            match expected {
                Some(error) => assert_eq!(cause, &Cause::Request(error)),
                None => assert!(!matches!(cause, Cause::Request(_))),
            }
            continuation = done.continuation.expect("it is returned");
            assert_eq!(continuation.work(), work);
        }
        same(&resume(&graph, profile, WIDE, continuation), &whole);
    }
}

/// BOUNDARY: another profile, another graph, the same triples in another
/// order, a ceiling below the size of the admitted theory and a ceiling
/// above the grant are refused by name. Each returns the continuation as it
/// was given, and it still continues its own run.
#[test]
fn a_continuation_of_another_materialization_is_refused_and_returned() {
    let owned = graph();
    let graph = owned.triples();
    let profile = Profile::RdfsSix;
    let whole = complete(profile, &graph);
    let need = whole.report.run.expect("a run").spend.total();
    let stopped = capped(profile, &graph, need - 1).continuation;
    let mut continuation = stopped.expect("a stopped run continues");
    let work = continuation.work();
    let reversed: Vec<Triple<'_>> = graph.iter().rev().copied().collect();
    let narrow = ResourceEnvelope {
        source_units: 1,
        ..WIDE
    };
    let broad = ResourceEnvelope {
        steps: WIDE.steps + 1,
        ..WIDE
    };
    let other = Cause::Request(RequestError::OtherGraph);
    let cases = [
        (
            &graph[..],
            Profile::Simple,
            WIDE,
            Cause::Request(RequestError::OtherProfile),
        ),
        (&graph[1..], profile, WIDE, other.clone()),
        (&reversed[..], profile, WIDE, other),
        (
            &graph[..],
            profile,
            narrow,
            Cause::Request(RequestError::CeilingReached),
        ),
        (
            &graph[..],
            profile,
            broad,
            Cause::Contract(crate::ContractError::BroaderThanGrant),
        ),
    ];
    for (graph, profile, resource, cause) in cases {
        let regime = Regime { profile, resource };
        let engine = Engine::new(GRANT);
        let done =
            engine.resume_materialization(graph, &regime, continuation, &Cancellation::new());
        assert!(done.triples.is_none() && done.report.run.is_none());
        let Input::Invalid(rejection) = &done.report.input else {
            panic!("the continuation is refused");
        };
        assert_eq!(rejection.diagnostics()[0].cause(), &cause);
        continuation = done.continuation.expect("it is returned");
        assert_eq!(continuation.work(), work);
    }
    same(&resume(&graph, profile, WIDE, continuation), &whole);
}
