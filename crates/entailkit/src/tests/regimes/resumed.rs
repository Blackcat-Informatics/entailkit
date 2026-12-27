// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Materializations that stop and are continued.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{GRANT, Graph, WIDE, capped, complete, full, tagged};
use crate::entailment::{Profile, Term, Triple};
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
fn need(whole: &Materialized<'_, '_>, quantity: Option<Quantity>) -> u64 {
    let run = whole.report.run.expect("a run");
    quantity.map_or(run.spend.total(), |quantity| run.peak.of(quantity))
}

fn start<'g, 'a>(
    graph: &'g [Triple<'a>],
    profile: Profile,
    resource: ResourceEnvelope,
) -> Materialized<'g, 'a> {
    let regime = Regime { profile, resource };
    Engine::new(GRANT).materialize(graph, &regime, &Cancellation::new())
}

fn resume<'g, 'a>(
    graph: &'g [Triple<'a>],
    profile: Profile,
    resource: ResourceEnvelope,
    continuation: MaterializationContinuation<'g, 'a>,
) -> Materialized<'g, 'a> {
    let regime = Regime { profile, resource };
    Engine::new(GRANT).resume_materialization(graph, &regime, continuation, &Cancellation::new())
}

/// Checks that a run that continued others returns what one run returns.
fn same(done: &Materialized<'_, '_>, whole: &Materialized<'_, '_>) {
    assert_eq!(done.report.evaluation, Evaluation::Completed);
    assert_eq!(done.triples, whole.triples);
    let (found, expected) = (&done.report, &whole.report);
    assert_eq!(found.completeness, expected.completeness);
    assert_eq!(found.tally, expected.tally);
    assert_eq!(found.members, expected.members);
    assert_eq!(found.closure, expected.closure);
    let snapshot = |done: &Materialized<'_, '_>| done.report.run.expect("a run").snapshot;
    assert_eq!(snapshot(done), snapshot(whole));
    assert!(done.continuation.is_none());
}

/// The ceiling at which a stopped run would have taken one reservation
/// more. Every ceiling below it stops the run at the same place.
fn next(stopped: &Materialized<'_, '_>, quantity: Option<Quantity>) -> u64 {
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
/// the first of them. A copy of the graph is the graph.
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
            (&tail, profile, RequestError::OtherGraph),
            (&reversed, profile, RequestError::OtherGraph),
            (&faulty, profile, RequestError::OtherGraph),
            (&graph, Profile::Simple, RequestError::OtherProfile),
        ];
        for (graph, profile, expected) in cases {
            let done = resume(graph, profile, WIDE, continuation);
            assert!(done.triples.is_none());
            let Input::Invalid(rejection) = &done.report.input else {
                panic!("the continuation is refused");
            };
            let cause = rejection.diagnostics()[0].cause();
            assert_eq!(cause, &Cause::Request(expected));
            continuation = done.continuation.expect("it is returned");
            assert_eq!(continuation.work(), work);
        }
        let copy = graph.clone();
        same(&resume(&copy, profile, WIDE, continuation), &whole);
    }
}

/// BOUNDARY: a graph that spells a language tag in another case is the same
/// graph, before the stopped run admitted it and after. The output spells
/// the tag as an uninterrupted run over the graph of the first run does,
/// byte for byte, whatever spelling the resumed run is given.
#[test]
fn a_resumed_run_keeps_the_spelling_of_the_graph_it_began_with() {
    let language = full("rdf:langString");
    let english = |tag| Triple {
        subject: Term::Iri("a"),
        predicate: "p",
        object: Term::Literal(tagged(&language, tag)),
    };
    let (first, second) = ([english("eN"), english("en")], [english("EN"); 2]);
    let spelled = |done: &Materialized<'_, '_>| -> Vec<String> {
        let triples = done.triples.as_ref().expect("a complete run has triples");
        triples.iter().map(|triple| format!("{triple:?}")).collect()
    };
    for profile in [Profile::Simple, Profile::Rdf] {
        let whole = complete(profile, &first);
        assert_ne!(spelled(&whole), spelled(&complete(profile, &second)));
        let need = whole.report.run.expect("a run").spend.total();
        for (ceiling, admitted) in [(1, false), (need - 1, true)] {
            let stopped = capped(profile, &first, ceiling).continuation;
            let continuation = stopped.expect("a stopped run continues");
            assert_eq!(continuation.snapshot().is_some(), admitted);
            let done = resume(&second, profile, WIDE, continuation);
            same(&done, &whole);
            assert_eq!(spelled(&done), spelled(&whole));
        }
    }
}

/// BOUNDARY: a run that no step is left for, or that is cancelled before it
/// begins, does no work for its graph: it takes no step, holds the control
/// space alone and is still bound to every triple. What a comparison with
/// another copy reads is charged to the run that asks for it. That run stops
/// in the comparison at any ceiling below its size and returns the
/// continuation. A last triple that differs is found when the ceiling
/// covers the comparison, and not before.
#[test]
fn a_stop_does_no_work_for_the_graph_it_leaves() {
    let owned = graph();
    let graph = alloc::vec![owned.triples()[0]; 500];
    let mut other = graph.clone();
    *other.last_mut().unwrap() = owned.triples()[2];
    let profile = Profile::RdfsSix;
    let stopped = |done: &Materialized<'_, '_>, stop: Option<Stop>| {
        match (done.report.evaluation, stop) {
            (Evaluation::Stopped(found), Some(stop)) => assert_eq!(found, stop),
            _ => assert!(next(done, None) > 0),
        }
        let run = done.report.run.expect("a run");
        assert_eq!(run.spend.total(), 0);
        assert_eq!(run.peak.of(Quantity::Memory), entailkit_session::CONTROL);
    };
    let idle = start(&graph, profile, capping(None, 0));
    stopped(&idle, None);
    let cancellation = Cancellation::new();
    cancellation.cancel();
    let regime = Regime {
        profile,
        resource: WIDE,
    };
    let cancelled = Engine::new(GRANT).materialize(&graph, &regime, &cancellation);
    stopped(&cancelled, Some(Stop::Cancelled));

    for done in [idle, cancelled] {
        let continuation = done.continuation.expect("a stopped run continues");
        let unread = resume(&other, profile, capping(None, 0), continuation);
        stopped(&unread, None);
        let mut continuation = unread.continuation.expect("it continues");
        for ceiling in [400, 800] {
            let part = resume(&other, profile, capping(None, ceiling), continuation);
            assert!(next(&part, None) > ceiling);
            continuation = part.continuation.expect("it continues");
        }
        let refused = resume(&other, profile, WIDE, continuation);
        let Input::Invalid(rejection) = &refused.report.input else {
            panic!("the last triple differs");
        };
        let cause = Cause::Request(RequestError::OtherGraph);
        assert_eq!(rejection.diagnostics()[0].cause(), &cause);
    }
}

/// BOUNDARY: a fault in a triple is recorded once the steps of the triple are
/// reserved. A graph of many triples at fault, by a literal as the subject
/// and by one inside a triple term, stops at a ceiling of no step with no
/// diagnostic. At the ceiling that the first triple needs it stops at the
/// second, and at one that all of them need each is reported.
#[test]
fn a_fault_is_recorded_once_its_triple_is_paid_for() {
    let owned = graph();
    let mut plain = owned.triples()[2];
    plain.subject = plain.object;
    plain.object = Term::Iri("b");
    let mut nested = owned.triples()[2];
    nested.object = Term::Triple(&plain);
    for triple in [plain, nested] {
        let faulty = alloc::vec![triple; 100];
        for whole in [&faulty[..], &faulty[..1]] {
            let mut ceiling = 0;
            let mut stops = 0;
            let rejection = loop {
                let done = start(whole, Profile::RdfsSix, capping(None, ceiling));
                match done.report.input {
                    Input::Valid => {
                        let run = done.report.run.expect("a run");
                        assert!(run.spend.total() <= ceiling);
                        ceiling = next(&done, None);
                        stops += 1;
                    }
                    Input::Invalid(rejection) => break rejection,
                }
            };
            assert_eq!(rejection.diagnostics().len(), whole.len());
            assert!(stops >= whole.len() && ceiling >= 3 * whole.len() as u64);
        }
    }
}

/// BOUNDARY: a resumed run copies the list of members for its report once
/// its ceilings cover what it takes over and the steps of the copy. Below
/// that it stops with an empty list and holds no more than it took over.
#[test]
fn a_resumed_run_without_room_copies_no_member() {
    let owned = Graph::new(["a rdf:_1 b", "a rdf:_2 b", "a rdf:_3 b"]);
    let graph = owned.triples();
    for profile in [Profile::Rdf, Profile::Rdfs] {
        let whole = complete(profile, &graph);
        assert_eq!(whole.report.members.len(), 3);
        let need = whole.report.run.expect("a run").spend.total();
        let stopped = capped(profile, &graph, need - 1).continuation;
        let mut continuation = stopped.expect("a stopped run continues");
        assert!(continuation.snapshot().is_some());
        let taken = continuation.taken();
        let level = taken.held.of(Quantity::Memory) + entailkit_session::CONTROL;
        let cases = [
            (Some(Quantity::Memory), level - 1),
            (None, taken.work.steps),
            (None, taken.work.steps + 2),
        ];
        for (limit, ceiling) in cases {
            let done = resume(&graph, profile, capping(limit, ceiling), continuation);
            assert!(next(&done, limit) > ceiling);
            assert_eq!(done.report.members, Vec::<&str>::new());
            let run = done.report.run.expect("a run");
            assert_eq!(run.spend.total(), 0);
            assert_eq!(run.peak.of(Quantity::Memory), level);
            continuation = done.continuation.expect("it continues");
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
