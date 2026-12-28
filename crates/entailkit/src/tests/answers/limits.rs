// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Attempts, resumed attempts and checks under a ceiling on each quantity,
//! just below, at and above what the work needs.

use alloc::vec::Vec;
use core::mem::size_of;

use entailkit_core::bytes_of;
use entailkit_datalog::{Halt, Proofs};
use entailkit_evidence::Meter;
use entailkit_kernel::{Refusal, check};
use entailkit_session::{CONTROL, Carried, Ledger};

use super::super::capping;
use super::budget::{answer, attempt, open, scopes};
use super::chase::stated;
use super::recursion::{BACK, FACTS, FAR, LINE, line, place, resumed};
use super::selections::Refusing;
use super::{Relation, WIDE, asked, chosen, engine, generated, investigate};
use crate::engine::{Delivery, Settled, inputs, run};
use crate::held::Held;
use crate::report::Checked;
use crate::{
    Amounts, Cancellation, Completeness, Continuation, Evaluation, Evidence, Information,
    MaterializationContinuation, Materialized, PreparedTheory, Quantity, Report, Request, Stop,
    Unverified,
};

/// A question with a recursive proof, one with a countermodel and one that
/// is chased.
fn questions() -> Vec<(PreparedTheory, Request)> {
    let (rows, queries) = line();
    let (again, others) = line();
    let rules = ["c x > s x y, d y", "s x y > e y"];
    let (chased, asks) = stated(&rules, &["c a", "c b"], &["e a"]);
    let request = |query| asked(query, &["survey"], WIDE.steps);
    Vec::from([
        (rows, request(queries[FAR])),
        (again, request(others[BACK])),
        (chased, request(asks[0])),
    ])
}

fn limited(request: &Request, quantity: Quantity, amount: u64) -> Request {
    let mut request = request.clone();
    let resource = &mut request.envelopes.resource;
    *resource = capping(*resource, Some(quantity), amount);
    request
}

/// The amount that would have been held, of a stop at the ceiling of a
/// quantity. Every ceiling below it stops the work at the same place.
fn reached(stop: Stop, quantity: Quantity, ceiling: u64) -> u64 {
    let Stop::BudgetExhausted(bound) = stop else {
        panic!("the work stops at its ceiling");
    };
    assert_eq!(stop.quantity(), Some(quantity));
    assert_eq!((bound.name, bound.limit), (quantity.name(), ceiling));
    assert!(bound.observed > ceiling);
    bound.observed
}

fn evidence(report: &Report) -> Vec<&Evidence> {
    let pieces = [
        &report.proof,
        &report.counterproof,
        &report.countermodel,
        &report.closure,
    ];
    pieces.into_iter().flatten().collect()
}

/// INVARIANT: at every ceiling on a quantity below what an attempt needs,
/// the attempt stops, names that quantity, decides nothing and returns no
/// evidence, and the attempt that resumes it ends as one that was never
/// interrupted. At the amount a complete attempt states, and one above it,
/// the attempt ends with the same answer. An amount that was used and not
/// reserved would let an attempt end below what it states. Each fact is held
/// by itself, so a stop on facts asks for one more than its ceiling.
#[test]
fn an_attempt_ends_at_the_amount_it_states_and_at_no_ceiling_below_it() {
    for (theory, request) in questions() {
        let whole = investigate(&theory, &request);
        assert_eq!(whole.evaluation, Evaluation::Completed);
        let peak = whole.attempt.unwrap().peak;
        let built = evidence(&whole).into_iter().map(Evidence::bytes);
        assert_eq!(peak.of(Quantity::ProofBytes), built.sum());
        for quantity in Quantity::ALL {
            let mut ceiling = 0;
            while ceiling < peak.of(quantity) {
                let stopped = investigate(&theory, &limited(&request, quantity, ceiling));
                let Evaluation::Stopped(stop) = stopped.evaluation else {
                    panic!("a ceiling of {ceiling} on {} did not stop", quantity.name());
                };
                let before = ceiling;
                ceiling = reached(stop, quantity, ceiling);
                assert!(quantity != Quantity::Facts || ceiling == before + 1);
                assert_eq!(stopped.information, Information::Undetermined);
                assert_eq!(stopped.completeness, Completeness::Incomplete);
                assert_eq!(evidence(&stopped), Vec::<&Evidence>::new());
                let held = stopped.continuation.unwrap();
                let done = resumed(&theory, &request, held);
                assert_eq!(answer(&done), answer(&whole));
            }
            assert_eq!(ceiling, peak.of(quantity));
            for enough in [ceiling, ceiling + 1] {
                let done = investigate(&theory, &limited(&request, quantity, enough));
                assert_eq!(answer(&done), answer(&whole));
            }
        }
    }
}

/// The memory of the evidence and the judgments that an attempt returns.
fn delivered(settled: &Settled) -> u64 {
    let pieces = settled.checked.iter();
    let pieces = pieces.map(|held| held.evidence.memory() + held.judgment.memory());
    bytes_of::<Checked>(settled.checked.capacity()) + pieces.sum::<u64>()
}

/// INVARIANT: an attempt that ends holds the memory of the facts it keeps, of
/// the evidence it returns and of the control space, and nothing else. One that stops holds at least that.
/// A list that was dropped and not given back would leave more, and one that
/// was given back twice would leave less.
#[test]
fn an_attempt_leaves_the_memory_of_what_it_keeps() {
    for (theory, request) in questions() {
        let asked = engine().admit(&theory, &request).unwrap().asked;
        let names = || request.envelopes.epistemic.scopes.iter().map(AsRef::as_ref);
        let mut steps = 0;
        loop {
            let mut ledger = Ledger::new(steps, Amounts::UNBOUNDED, &Cancellation::new());
            let ran = run(
                &theory,
                &asked,
                Held::new(&theory, names()),
                Proofs::Kept,
                (Ok(()), Delivery::Unpriced),
                &mut ledger,
            );
            let held = ledger.levels().held().of(Quantity::Memory);
            let kept = CONTROL + ran.state.memory() + delivered(&ran.settled);
            match ran.halt {
                None => {
                    assert_eq!(held, kept);
                    break;
                }
                Some(Halt::Stopped(Stop::BudgetExhausted(bound))) => {
                    assert!(held >= kept);
                    steps = bound.observed;
                }
                Some(halt) => panic!("{halt:?}"),
            }
        }
    }
}

/// BOUNDARY: a relation of one row whose only support is withdrawn gives back
/// the memory of its rows. The account then holds the bytes of the state and
/// the control space, before the withdrawal and after it.
#[test]
fn a_relation_that_loses_its_last_row_gives_back_its_memory() {
    let (theory, queries) = generated(&[], &chosen(&FACTS, 0b1000), &LINE);
    let query = queries[place(Relation::Lt, &[3, 0])];
    let mut state: Option<Held> = None;
    let mut left = Vec::new();
    for scopes in [["audit"], ["survey"], ["audit"]] {
        let admitted = engine().admit(&theory, &asked(query, &scopes, WIDE.steps));
        let asked = admitted.unwrap().asked;
        let carried = Carried {
            held: state.as_ref().map_or_default(Held::amounts),
            ..Carried::default()
        };
        let cancellation = Cancellation::new();
        let limits = Amounts::UNBOUNDED;
        let mut ledger = Ledger::carrying(WIDE.steps, limits, carried, &cancellation);
        let (kept, unpriced) = (Proofs::Kept, (Ok(()), Delivery::Unpriced));
        let fresh = || Held::new(&theory, scopes.into_iter());
        let begun = state.take().unwrap_or_else(fresh);
        let ran = run(&theory, &asked, begun, kept, unpriced, &mut ledger);
        assert_eq!(ran.halt, None);
        let held = ledger.levels().held();
        let kept = ran.state.memory() + delivered(&ran.settled);
        assert_eq!(held.of(Quantity::Memory), CONTROL + kept);
        left.push((ran.state.facts(), ran.state.memory()));
        state = Some(ran.state);
    }
    assert_eq!([left[0].0, left[1].0, left[2].0], [1, 0, 1]);
    assert!(left[1].1 < left[0].1);
}

/// BOUNDARY: the control space covers what states the end of an attempt, and
/// a memory ceiling below it stops the attempt before its first step.
#[test]
fn the_control_space_covers_the_report_of_a_stop() {
    let stated = size_of::<Report>() + size_of::<Continuation>() + size_of::<Held>();
    let run = size_of::<Materialized<'_, '_>>() + size_of::<MaterializationContinuation<'_, '_>>();
    assert!(stated.max(run) as u64 <= CONTROL);
    let (theory, request) = questions().swap_remove(0);
    let request = limited(&request, Quantity::Memory, CONTROL - 1);
    let attempt = investigate(&theory, &request).attempt.unwrap();
    assert_eq!(attempt.spend.total(), 0);
}

/// BOUNDARY: a chase holds its memory before it is opened, and an attempt
/// that stops before leaves nothing. With the control space alone, or
/// cancelled before it starts, an attempt states a peak of the control space
/// and a continuation of no memory. The attempt that resumes it ends as one
/// that was never interrupted, with the same peak, and only over the scopes
/// of the first. An engine that opened the chase beside the refused request
/// would leave a continuation whose memory no account held.
#[test]
fn a_chase_that_was_not_held_leaves_nothing() {
    let (theory, request) = questions().swap_remove(2);
    let whole = investigate(&theory, &request);
    let cancelled = Cancellation::new();
    cancelled.cancel();
    let engine = engine();
    let narrow = limited(&request, Quantity::Memory, CONTROL);
    let refused = investigate(&theory, &narrow);
    let Evaluation::Stopped(stop) = refused.evaluation else {
        panic!("the chase needs more than the control space");
    };
    assert!(reached(stop, Quantity::Memory, CONTROL) > CONTROL);
    let mut before = engine.investigate(&theory, &request, &cancelled);
    assert_eq!(before.evaluation, Evaluation::Stopped(Stop::Cancelled));
    let again = before.continuation.take().unwrap();
    let again = engine.resume(&theory, &request, again, &cancelled);
    for stopped in [refused, again] {
        let peak = stopped.attempt.unwrap().peak;
        assert_eq!(peak, Amounts::default().with(Quantity::Memory, CONTROL));
        let held = stopped.continuation.unwrap();
        assert_eq!((held.memory(), held.work().steps), (0, 0));
        let other = asked(request.question, &["survey", "audit"], WIDE.steps);
        let other = resumed(&theory, &other, held.try_clone().unwrap());
        assert_eq!(other.attempt, None);
        assert_eq!(other.continuation.as_ref(), Some(&held));
        let done = resumed(&theory, &request, held);
        assert_eq!(answer(&done), answer(&whole));
        assert_eq!(done.attempt.unwrap().peak, whole.attempt.unwrap().peak);
    }

    let investigation = open(&engine, &theory, &request);
    let selection = scopes(&["survey"]);
    let branch = investigation.begin(&selection, 1 << 16, &cancelled);
    assert!(branch.is_err());
    // The ceiling has room for a branch and none for its chase.
    let branch = investigation.begin(&selection, 1 << 16, &Cancellation::new());
    let admitted = investigation.statement().balance.memory;
    drop(branch);
    let narrow = limited(&request, Quantity::Memory, admitted);
    let mut investigation = open(&engine, &theory, &narrow);
    let stopped = attempt(&mut investigation, None, &["survey"], 1 << 16);
    assert!(matches!(stopped.report.evaluation, Evaluation::Stopped(_)));
    let held = stopped.report.continuation.unwrap();
    let retained = investigation.statement().balance.retained;
    assert_eq!(held.memory(), 0);
    drop(held);
    assert_eq!(investigation.statement().balance.retained, retained);
}

/// A meter that cancels one request and every later one.
struct Cancelling {
    left: usize,
}

impl Meter for Cancelling {
    fn reserve(&mut self, _: u64) -> Result<(), Stop> {
        self.left = self.left.checked_sub(1).ok_or(Stop::Cancelled)?;
        Ok(())
    }

    fn hold(&mut self, _: Quantity, amount: u64) -> Result<(), Stop> {
        self.reserve(amount)
    }

    fn release(&mut self, _: Quantity, _: u64) {}
}

/// INVARIANT: a check that is refused at any of its requests, of steps or of
/// any quantity, ends in that stop and never in a mismatch, and the same
/// evidence is accepted once nothing is refused. A check that read a table
/// it had no room for as an empty one would refuse sound evidence.
#[test]
fn a_check_refused_at_any_request_stops_and_finds_no_fault() {
    for (theory, request) in questions() {
        let whole = investigate(&theory, &request);
        let asked = engine().admit(&theory, &request).unwrap().asked;
        let inputs = inputs(&theory, &asked);
        for piece in evidence(&whole) {
            let accepted = engine().verify(&theory, &request, piece).unwrap();
            let mut requests = 0;
            loop {
                match check(&inputs, piece, &mut Cancelling { left: requests }) {
                    Ok(judgment) => {
                        assert_eq!(judgment, accepted);
                        break;
                    }
                    Err(refused) => assert_eq!(refused, Refusal::Stopped(Stop::Cancelled)),
                }
                requests += 1;
            }
            assert!(requests > 3);
        }
    }
}

/// BOUNDARY: a check of evidence takes no step below the control space, and
/// names the ceiling on memory. It accepts at the amount it stops at last.
#[test]
fn a_check_below_the_control_space_stops_on_memory() {
    for (theory, request) in questions() {
        let whole = investigate(&theory, &request);
        for piece in evidence(&whole) {
            for ceiling in [0, CONTROL - 1] {
                let request = limited(&request, Quantity::Memory, ceiling);
                let refused = engine().verify(&theory, &request, piece);
                let Err(Unverified::Stopped(stop)) = refused else {
                    panic!("a check holds the control space");
                };
                assert_eq!(reached(stop, Quantity::Memory, ceiling), CONTROL);
            }
            let request = limited(&request, Quantity::Memory, CONTROL);
            let Err(Unverified::Stopped(stop)) = engine().verify(&theory, &request, piece) else {
                panic!("the tables of the checker are held");
            };
            assert!(reached(stop, Quantity::Memory, CONTROL) > CONTROL);
        }
    }
}

/// INVARIANT: a check that reaches the ceiling of a quantity stops and
/// names it. It never refuses sound evidence for lack of room, so no caller
/// reads an exhausted check as a failed one.
#[test]
fn a_check_that_runs_out_stops_and_refuses_no_evidence() {
    for (theory, request) in questions() {
        let whole = investigate(&theory, &request);
        for (piece, quantity) in evidence(&whole)
            .into_iter()
            .flat_map(|piece| Quantity::ALL.map(|quantity| (piece, quantity)))
        {
            let accepted = engine().verify(&theory, &request, piece).unwrap();
            let mut ceiling = 0;
            loop {
                let request = limited(&request, quantity, ceiling);
                match engine().verify(&theory, &request, piece) {
                    Ok(judgment) => {
                        assert_eq!(judgment, accepted);
                        break;
                    }
                    Err(Unverified::Stopped(stop)) => {
                        ceiling = reached(stop, quantity, ceiling);
                    }
                    Err(other) => panic!("a ceiling on {} gave {other}", quantity.name()),
                }
            }
        }
    }
}

/// INVARIANT: the ceiling on joins bounds an investigation as a whole. The
/// rows that one attempt compares are gone for every branch, though each
/// lease holds the full ceiling, and a budget with none left stops the next
/// attempt that compares one.
#[test]
fn branches_share_the_ceiling_on_joins() {
    let (theory, request) = questions().swap_remove(0);
    let engine = engine();
    let mut free = open(&engine, &theory, &request);
    let whole = attempt(&mut free, None, &["survey"], 1 << 16);
    let joins = free.statement().balance.joins;
    assert_eq!(
        joins,
        whole.report.attempt.unwrap().peak.of(Quantity::Joins)
    );
    assert!(joins > 0);

    let twice = limited(&request, Quantity::Joins, 2 * joins - 1);
    let mut shared = open(&engine, &theory, &twice);
    let first = attempt(&mut shared, None, &["survey"], 1 << 16);
    assert_eq!(answer(&first.report), answer(&whole.report));
    let second = attempt(&mut shared, None, &["survey"], 1 << 16);
    let Evaluation::Stopped(stop) = second.report.evaluation else {
        panic!("the second attempt passes what the first left");
    };
    assert_eq!(stop.quantity(), Some(Quantity::Joins));
    assert_eq!(second.report.information, Information::Undetermined);
    assert!(shared.statement().balance.joins < 2 * joins);
}

/// BOUNDARY: a chase over a wide frontier ends at the peak it states. At
/// every lower ceiling on memory it stops before the step that needs more,
/// and the attempt that resumes it ends with the same evidence.
#[test]
fn a_chase_over_a_wide_frontier_stops_below_its_peak_and_ends_at_it() {
    let rule = "c u v w x y > s u v w x y z";
    let (theory, asks) = stated(&[rule], &["c a b d e f", "c b a d e f"], &["c a b d e f"]);
    let request = asked(asks[0], &["survey"], WIDE.steps);
    let whole = investigate(&theory, &request);
    let peak = whole.attempt.unwrap().peak.of(Quantity::Memory);
    let mut ceiling = CONTROL;
    while ceiling < peak {
        let stopped = investigate(&theory, &limited(&request, Quantity::Memory, ceiling));
        let Evaluation::Stopped(stop) = stopped.evaluation else {
            panic!("the chase needs {peak} bytes and ended at {ceiling}");
        };
        ceiling = reached(stop, Quantity::Memory, ceiling);
        let done = resumed(&theory, &request, stopped.continuation.unwrap());
        assert_eq!(answer(&done), answer(&whole));
    }
    assert_eq!(ceiling, peak);
    let done = investigate(&theory, &limited(&request, Quantity::Memory, peak));
    assert_eq!(answer(&done), answer(&whole));
}

/// BOUNDARY: a pass that is refused the flags of its satisfied frontiers, one
/// byte for each, stops and returns no evidence, and the attempt that
/// resumes it ends as one that was never stopped. The columns of the rows
/// can take one byte for each too, so every request of that size is refused
/// in its turn. The number of frontiers is prime, so no list of wider
/// entries is of that size. Every frontier is satisfied, so no trigger fires.
#[test]
fn a_pass_without_room_for_its_flags_commits_nothing() {
    const FRONTIERS: usize = 61;
    let named = |head: &str| {
        let fact = |at| alloc::format!("{head} a{at}");
        (0..FRONTIERS).map(fact).collect::<Vec<_>>()
    };
    let mut facts = named("c");
    facts.extend(named("s b"));
    let facts: Vec<&str> = facts.iter().map(|fact| &**fact).collect();
    let (theory, asks) = stated(&["c x > s z x"], &facts, &["c a0"]);
    let request = asked(asks[0], &["survey"], WIDE.steps);
    let asked = engine().admit(&theory, &request).unwrap().asked;
    let chase = |state: Held, meter: &mut Refusing| {
        let paid = (Ok(()), Delivery::Unpriced);
        run(&theory, &asked, state, Proofs::Kept, paid, meter)
    };
    let fresh = || {
        Held::new(
            &theory,
            request.envelopes.epistemic.scopes.iter().map(AsRef::as_ref),
        )
    };
    let mut free = Refusing::default();
    let whole = chase(fresh(), &mut free);
    assert_eq!(whole.halt, None);
    let sizes = (1..).zip(&free.requests);
    let refused = sizes.filter(|&(_, &size)| size == FRONTIERS as u64);
    let refused: Vec<usize> = refused.map(|(number, _)| number).collect();
    assert_ne!(refused, []);
    for number in refused {
        let mut full = Refusing {
            refused: Some(number),
            ..Refusing::default()
        };
        let stopped = chase(fresh(), &mut full);
        assert_eq!(stopped.halt, Some(Halt::Stopped(Stop::Cancelled)));
        assert_eq!(delivered(&stopped.settled), 0);
        let mut rest = Refusing {
            held: stopped.state.memory(),
            ..Refusing::default()
        };
        let done = chase(stopped.state, &mut rest);
        assert_eq!(done.halt, None);
        assert_eq!(done.settled.checked, whole.settled.checked);
    }
}
