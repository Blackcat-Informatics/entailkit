// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A chase that stops and continues: at every ceiling, on cancellation,
//! under a budget of small leases, and from a continuation that does not
//! belong to it.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use entailkit_chase::{State, certify, chase};
use entailkit_core::Quantity;
use entailkit_datalog::Halt;
use entailkit_evidence::Meter;

use super::super::super::{fault, faults};
use super::super::budget::{answer, attempt, open, rejected, scopes};
use super::super::recursion::resumed;
use super::super::{WIDE, asked, capped, engine, investigate, prepared};
use super::criteria::MUTUAL;
use super::summary::COPIED;
use super::{Text, closure, ledger, stated};
use crate::held::{Chased, Held};
use crate::{
    Argument, Cancellation, Cause, Continuation, Criterion, Evaluation, Information, Input, Kind,
    Mismatch, PreparedTheory, QueryRef, Rank, Refusals, Report, Request, RequestError, Stop,
    Uncertain, Unsupported,
};

/// Three passes. Two triggers fire together in the first pass and one is
/// satisfied by a claim. What they create fires the last rule twice.
pub(super) const RULES: [&str; 4] = [
    "c x > s x y, d y",
    "s x y > e y",
    "d x, e x > t x y",
    "t x y > f y x",
];
pub(super) const FACTS: [&str; 5] = ["c a", "c b", "c k", "s k k", "d k"];

pub(super) fn survey(query: QueryRef) -> Request {
    asked(query, &["survey"], WIDE.steps)
}

/// A theory whose certificate holds ranks, one whose certificate holds blocks
/// and takes a search over pairs of rules, and one whose certificate holds
/// a summary and follows every other search, each with a request.
fn chases() -> [(PreparedTheory, Request); 3] {
    let (ranked, asks) = stated(&RULES, &FACTS, &["e a"]);
    let (blocked, others) = stated(&MUTUAL, &["p a", "p b"], &["r a b"]);
    let (traced, last) = stated(&COPIED, &["p a", "p b"], &["r a b"]);
    [
        (ranked, survey(asks[0])),
        (blocked, survey(others[0])),
        (traced, survey(last[0])),
    ]
}

fn work(report: &Report) -> u64 {
    report.attempt.unwrap().work.steps
}

/// The ceilings below some work that a test stops at: every one for a short
/// attempt, and one in eleven for a long one, whose search for blocks takes
/// most of the steps.
fn below(work: u64) -> impl Iterator<Item = u64> {
    (0..work).step_by(if work < 1024 { 1 } else { 11 })
}

/// The chase that a continuation holds.
fn chased(held: &mut Continuation) -> &mut Chased {
    match &mut held.state {
        Held::Chase { chased, .. } => chased.as_mut().expect("an open chase"),
        Held::Facts(_) => panic!("expected a chase"),
    }
}

/// The attempt that stops with an open chase under half of the work that the
/// whole chase needs. Where the certification takes that half, the ceiling is
/// halfway from there to the whole, and so on.
pub(super) fn halfway(theory: &PreparedTheory, request: &Request) -> Continuation {
    let whole = work(&investigate(theory, request));
    let mut steps = whole / 2;
    while steps + 1 < whole {
        let report = investigate(theory, &capped(request, steps));
        let held = report.continuation.unwrap();
        if let Held::Chase {
            chased: Some(chased),
            ..
        } = &held.state
            && chased.state.begun()
        {
            return held;
        }
        steps += (whole - steps) / 2;
    }
    panic!("no ceiling stops with an open chase")
}

/// INVARIANT: a chase that stops at a ceiling below its work decides
/// nothing, and the attempt that resumes it returns the closure, the passes,
/// the witnesses and the identity of the chase that was not interrupted. A
/// pass that opened with its witnesses and without its rows, or with a part
/// of its firings, would create them twice under other names. Under the
/// ceiling that stopped it the attempt stops again.
///
/// The steps of the search that a resumed attempt takes fall as the ceiling
/// of the first attempt rises, in more parts than the chase has passes, and
/// none is left once the chase had closed. A continuation that started the
/// chase again, or a pass again from the first, would repeat them.
#[test]
fn a_resumed_chase_ends_as_an_uninterrupted_one_from_every_ceiling() {
    for (theory, request) in chases() {
        let whole = investigate(&theory, &request);
        let held = whole.continuation.as_ref().map(|held| &held.state);
        let search = whole.attempt.unwrap().spend.search;
        let evidence = whole.closure.as_ref().unwrap();
        assert!(engine().verify(&theory, &request, evidence).is_ok());
        let mut left = Vec::new();
        for steps in below(work(&whole)) {
            let stopped = investigate(&theory, &capped(&request, steps));
            let ended = matches!(
                stopped.evaluation,
                Evaluation::Stopped(Stop::BudgetExhausted(_))
            );
            assert!(ended, "a ceiling of {steps} steps did not stop the chase");
            assert_eq!(stopped.information, Information::Undetermined);
            assert_eq!(stopped.closure, None);
            let spent = stopped.attempt.unwrap();
            let continuation = stopped.continuation.unwrap();
            let again = resumed(
                &theory,
                &capped(&request, steps),
                continuation.try_clone().unwrap(),
            );
            assert!(matches!(again.evaluation, Evaluation::Stopped(_)));

            let report = resumed(&theory, &request, continuation);
            let attempt = report.attempt.unwrap();
            assert_eq!(attempt.carried, spent.work);
            assert_eq!(answer(&report), answer(&whole));
            assert_eq!(report.continuation.as_ref().map(|held| &held.state), held);
            if spent.spend.evidence > 0 {
                assert_eq!(attempt.spend.search, 0);
            }
            left.push(attempt.spend.search);
        }
        assert_eq!((left.first(), left.last()), (Some(&search), Some(&0)));
        assert!(left.is_sorted_by(|before, after| before >= after));
        let rows = closure(&whole).tables.iter().flat_map(|table| &table.rows);
        let last = rows.map(|row| row.pass).max().unwrap();
        let parts: BTreeSet<u64> = left.into_iter().collect();
        assert!(parts.len() > last as usize + 1);
    }
}

/// INVARIANT: a chase stopped before its last commit exposes exactly
/// supported rows. A row of a firing names its witness and its premises.
/// Every row occurs in the independently checked chase, and no absent row
/// gives an answer.
#[test]
fn a_partial_chase_keeps_the_support_of_its_witnesses() {
    use crate::{FactOrigin, StratumStatus, Value};

    let (theory, queries) = stated(&RULES, &FACTS, &["e a"]);
    let mut request = survey(queries[0]);
    let whole = investigate(&theory, &request);
    assert_eq!(whole.chase_status(), Some(StratumStatus::Complete));
    let chase = closure(&whole);
    let identities = chase.witness_identities(&theory).unwrap();
    let value = |value: &Value| match *value {
        Value::Constant(term) => theory.terms().digest(term).unwrap(),
        Value::Witness(number) => identities[number as usize],
        Value::Quoted(_) => panic!("no rule builds a triple term"),
    };
    let count = whole.attempt.unwrap().peak.of(Quantity::Facts);
    request.envelopes.resource.facts = count - 1;
    let stopped = investigate(&theory, &request);
    assert_eq!(stopped.information, Information::Undetermined);
    let partial = stopped.partial().unwrap();
    assert_eq!(partial.status, StratumStatus::LowerBound);
    assert_eq!(partial.snapshot, Some(theory.snapshot()));
    assert_eq!(partial.program, Some(theory.program()));
    assert!((partial.record.positions() as u64) < count);
    assert_ne!(partial.witnesses, []);
    assert!(chase.witnesses.starts_with(partial.witnesses));
    assert!(identities.starts_with(partial.record.witnesses));
    let mut given = false;
    for fact in partial.record.rows() {
        let table = chase
            .tables
            .iter()
            .find(|table| (table.sign, table.relation) == (fact.sign, fact.relation))
            .unwrap();
        let found = table.rows.iter().any(|row| {
            row.values
                .iter()
                .map(value)
                .eq(fact.arguments.iter().copied())
        });
        assert!(found);
        let premises = match fact.origin {
            FactOrigin::Stated => continue,
            FactOrigin::Rule { premises, .. } => premises,
            FactOrigin::Given(number) => {
                given = true;
                let (firing, atom) = partial.firing(*number).unwrap();
                let law = &theory.rules()[firing.rule as usize];
                assert_eq!(law.head[atom as usize].relation, fact.relation);
                &firing.premises
            }
        };
        assert!(premises.iter().all(|&number| number < fact.number));
    }
    assert!(given);
    let held = stopped.continuation.unwrap();
    let done = resumed(&theory, &survey(queries[0]), held);
    assert_eq!(answer(&done), answer(&whole));
    assert!(done.partial().is_none());
}

/// A meter that logs each step that the chase applies to its state, as the
/// facts held after it, and stops after a number of steps.
struct Commits {
    left: u64,
    taken: u64,
    facts: u64,
    log: Vec<u64>,
}

impl Commits {
    fn over(state: &State, left: u64) -> Self {
        Self {
            left,
            taken: 0,
            facts: state.facts(),
            log: Vec::new(),
        }
    }
}

impl Meter for Commits {
    fn reserve(&mut self, steps: u64) -> Result<(), Stop> {
        self.left = self.left.checked_sub(steps).ok_or(Stop::Cancelled)?;
        self.taken += steps;
        Ok(())
    }

    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Stop> {
        if quantity == Quantity::Facts {
            self.facts += amount;
        }
        Ok(())
    }

    fn release(&mut self, quantity: Quantity, amount: u64) {
        if quantity == Quantity::Facts {
            self.facts -= amount;
        }
    }

    fn applied(&mut self) {
        self.log.push(self.facts);
    }
}

/// INVARIANT: no round of a chase is committed twice across a stop. The steps
/// applied before the stop and those applied after it are together those of
/// the chase that was not interrupted, in its order: the entry of the
/// claims, each round of the rules, the firing that opens each pass and the
/// end. The log counts them where they are applied and reads no steps of the
/// search. A continuation that entered its last pass again would fire its
/// triggers a second time and end with the same rows and a longer log.
#[test]
fn a_resumed_chase_commits_each_round_once() {
    for (expected, (theory, _)) in [2, 1].into_iter().zip(chases()) {
        let premises = [theory.scope("survey").unwrap()];
        let certificate =
            certify(&theory, &premises, &mut Refusals::default(), &mut ledger()).unwrap();
        let run = |state: &mut State, left: u64| {
            let mut meter = Commits::over(state, left);
            let ran = chase(&theory, None, &premises, &certificate, state, &mut meter);
            (ran, meter)
        };
        let (whole, all) = run(&mut State::default(), u64::MAX);
        let whole = whole.unwrap();
        let rows = whole.tables.iter().flat_map(|table| &table.rows);
        let last = rows.map(|row| row.pass).max().unwrap();
        // Each pass has a firing or the claims, and a round that closes it.
        assert_eq!(last, expected);
        assert!(all.log.len() > 2 * last as usize);
        let mut kept = BTreeSet::new();
        for left in 0..all.taken {
            let mut state = State::default();
            let (stopped, before) = run(&mut state, left);
            assert_eq!(stopped, Err(Halt::Stopped(Stop::Cancelled)));
            let (done, after) = run(&mut state, u64::MAX);
            assert_eq!(done.as_ref(), Ok(&whole));
            let both = [before.log.as_slice(), &after.log].concat();
            assert_eq!(both, all.log, "a stop after {left} steps");
            kept.insert(before.log.len());
        }
        assert_eq!(kept.len(), all.log.len() + 1);
    }
}

/// INVARIANT: the steps two attempts take beyond one uninterrupted chase are
/// the steps the receipts state as replayed, to the step, wherever the first
/// attempt stops: in the certification, in the reading, in a pass, in the
/// evidence. A certificate kept from an attempt that had not read the theory
/// would make the account call the first reading of it a repeated one.
#[test]
fn a_stopped_chase_states_every_step_it_repeats() {
    let (engine, names) = (engine(), ["survey"]);
    for (theory, request) in chases() {
        let mut single = open(&engine, &theory, &request);
        let whole = attempt(&mut single, None, &names, 1 << 16);
        let ends = whole.receipt.spent.admission + 1;
        let alone = whole.receipt.spent.total();
        assert_eq!(whole.receipt.replayed, 0);
        for steps in below(alone).filter(|&steps| steps >= ends) {
            let mut chain = open(&engine, &theory, &request);
            let first = attempt(&mut chain, None, &names, steps);
            let last = attempt(&mut chain, first.report.continuation, &names, 1 << 16);
            assert_eq!(answer(&last.report), answer(&whole.report));
            assert_eq!(last.receipt.evidence, whole.receipt.evidence);
            let total = first.receipt.spent.total() + last.receipt.spent.total();
            let repeated = total - alone - ends;
            assert_eq!(chain.statement().replayed, repeated, "a lease of {steps}");
        }
    }
}

/// INVARIANT: a chain of leases, each too short for the whole chase, ends
/// with its closure. An attempt that returned the continuation it was given
/// in place of its own would not advance.
#[test]
fn a_chain_of_small_leases_ends_the_chase() {
    let (engine, names) = (engine(), ["survey"]);
    for (theory, request) in chases() {
        let mut single = open(&engine, &theory, &request);
        let whole = attempt(&mut single, None, &names, 1 << 16);
        let mut without_search = whole.receipt.spent;
        without_search.search = 0;
        let mut chain = open(&engine, &theory, &request);
        let mut last = attempt(&mut chain, None, &names, without_search.total() / 2);
        while last.report.evaluation != Evaluation::Completed {
            assert_eq!(last.report.information, Information::Undetermined);
            assert!(chain.receipts().len() < 64, "the chain does not advance");
            let next = without_search.total();
            last = attempt(&mut chain, last.report.continuation, &names, next);
        }
        assert!(chain.receipts().len() > 2);
        assert_eq!(answer(&last.report), answer(&whole.report));
    }
}

/// INVARIANT: a cancelled chase is labelled as cancelled, takes no step and
/// keeps the passes it was given, and a later attempt ends it. An engine
/// that dropped the passes on cancellation would start the chase again.
#[test]
fn a_cancelled_chase_keeps_its_passes() {
    for (theory, request) in chases() {
        let whole = investigate(&theory, &request);
        let cancellation = Cancellation::new();
        cancellation.cancel();
        let first = engine().investigate(&theory, &request, &cancellation);
        let stopped = Evaluation::Stopped(Stop::Cancelled);
        assert_eq!(first.evaluation, stopped);
        let from_nothing = resumed(&theory, &request, first.continuation.unwrap());
        assert_eq!(answer(&from_nothing), answer(&whole));

        let held = halfway(&theory, &request);
        let report = engine().resume(&theory, &request, held.try_clone().unwrap(), &cancellation);
        assert_eq!(report.evaluation, stopped);
        assert_eq!(report.information, Information::Undetermined);
        let kept = report.continuation.unwrap();
        assert_eq!((kept.work, &kept.state), (held.work, &held.state));
        assert_eq!(answer(&resumed(&theory, &request, kept)), answer(&whole));
    }
}

/// INVARIANT: an attempt that stops in the certification is stopped. It is
/// never reported as uncertified, it has run no pass, and its continuation
/// holds no certificate, so the search starts again and ends with the
/// certificate or the refusal of an attempt that was not interrupted. An
/// analysis that read the end of its steps as the end of its criteria would
/// refuse a theory that it certifies. The report of the stop names each
/// criterion that refused the rules before it with its rule, and not the
/// criterion in progress.
#[test]
fn a_stop_in_the_certification_refuses_no_theory() {
    let looping = ["q x > p x", "p x > r x y, p y", "r x y > s y x"];
    let (theory, queries) = stated(&looping, &["p a"], &["p b"]);
    let refused = investigate(&theory, &survey(queries[0]));
    let part = Unsupported::Uncertified { rule: 1 };
    assert_eq!(refused.evaluation, Evaluation::Unsupported(part));
    let all = Criterion::ALL.map(|criterion| (criterion, 1));
    assert!(refused.refusals.iter().eq(all), "{:?}", refused.refusals);
    let [_, (blocked, request), _] = chases();
    let mut stops = Vec::new();
    let mut named = BTreeSet::new();
    for (theory, request) in [(theory, survey(queries[0])), (blocked, request)] {
        let whole = investigate(&theory, &request);
        let mut searching = 0;
        for steps in below(work(&whole)) {
            let report = investigate(&theory, &capped(&request, steps));
            assert!(matches!(report.evaluation, Evaluation::Stopped(_)));
            let spend = report.attempt.unwrap().spend;
            if spend.checking > 0 {
                break;
            }
            searching += 1;
            assert_eq!(spend.search, 0);
            let known: Vec<_> = report.refusals.iter().collect();
            let first = whole.refusals.iter().take(known.len());
            assert!(first.eq(known.iter().copied()), "{known:?}");
            named.insert(known.len());
            let held = report.continuation.unwrap();
            assert_eq!(held.memory(), 0);
            let ended = resumed(&theory, &request, held);
            assert_eq!(answer(&ended), answer(&whole));
        }
        stops.push(searching);
    }
    assert!(stops.iter().all(|&searching| searching > 16), "{stops:?}");
    // Some attempt stops in each criterion, the last one included.
    assert!(named.into_iter().eq(0..Criterion::ALL.len()));
}

/// INVARIANT: a chase continues only under the question, the prepared
/// theory and the scopes it began with, and every refusal names its cause
/// and returns the continuation. A chase that took the other selection
/// would answer for scopes whose claims it had not read. An investigation
/// refuses the same, and names another snapshot.
#[test]
fn a_chase_does_not_continue_elsewhere() {
    let build = |facts: &[&str]| {
        let mut text = Text::new();
        text.order.draft.scope("audit").unwrap();
        for rule in RULES {
            text.rule(rule);
        }
        for fact in facts {
            text.fact(fact);
        }
        let queries = [text.query("e a"), text.query("e b")];
        (prepared(&text.order), queries)
    };
    let ((theory, queries), (again, agains)) = (build(&FACTS), build(&FACTS));
    let (other, others) = build(&FACTS[1..]);
    assert_eq!(theory.snapshot(), again.snapshot());
    let request = survey(queries[0]);
    let held = halfway(&theory, &request);
    let wide = asked(queries[0], &["survey", "audit"], WIDE.steps);
    let cases = [
        (&theory, survey(queries[1]), RequestError::Continuation),
        (&again, survey(agains[0]), RequestError::Continuation),
        (&other, survey(others[0]), RequestError::Continuation),
        (&theory, wide.clone(), RequestError::ChasedSelection),
    ];
    let expected = |error| {
        [fault(
            Kind::InvalidInput,
            "continuation",
            Cause::Request(error),
        )]
    };
    for (theory, request, error) in cases {
        let report = resumed(theory, &request, held.try_clone().unwrap());
        let Input::Invalid(rejection) = &report.input else {
            panic!("a chase continued from elsewhere: {error}");
        };
        assert_eq!(faults(rejection), expected(error));
        assert_eq!(report.attempt, None);
        assert_eq!(report.continuation.as_ref(), Some(&held));
    }

    let (engine, never) = (engine(), Cancellation::new());
    let mut home = open(&engine, &theory, &wide);
    let mut away = open(&engine, &other, &survey(others[0]));
    let ours = attempt(&mut home, None, &["survey"], 1 << 16);
    let theirs = attempt(&mut away, None, &["survey"], 1 << 16);
    let stale = RequestError::StaleSnapshot {
        expected: theory.snapshot(),
        found: other.snapshot(),
    };
    let both = scopes(&["survey", "audit"]);
    let cases = [(ours, RequestError::ChasedSelection), (theirs, stale)];
    for (outcome, error) in cases {
        let held = outcome.report.continuation.unwrap();
        let denied = home.extend(held.try_clone().unwrap(), &both, 1 << 16, &never);
        let denied = denied.unwrap_err();
        assert_eq!(rejected(&denied), expected(error));
        assert_eq!(denied.continuation, Some(held));
    }
}

/// INVARIANT: a resumed attempt checks the certificate it holds before any
/// pass. A certificate with an entry changed, or about the rules of another
/// theory, ends the attempt with the fault of the certificate, no pass and
/// no answer. An attempt that trusted what the continuation holds would run
/// the passes and leave the fault to the check of the evidence.
#[test]
fn a_damaged_certificate_ends_a_resumed_chase_before_any_pass() {
    let [(theory, request), (other, _), _] = chases();
    let held = halfway(&theory, &request);
    let damaged = |change: &dyn Fn(&mut crate::TerminationCertificate)| {
        let mut damaged = held.try_clone().unwrap();
        change(chased(&mut damaged).certificate.as_mut().unwrap());
        let report = resumed(&theory, &request, damaged);
        assert_eq!(report.information, Information::Undetermined);
        assert_eq!((&report.closure, &report.continuation), (&None, &None));
        assert_eq!(report.attempt.unwrap().spend.search, 0);
        report.evaluation
    };
    let flat = damaged(&|certificate| {
        let ranks = super::ranks(certificate).iter();
        let flat = ranks.map(|entry| Rank {
            rank: 0,
            ..entry.clone()
        });
        certificate.argument = Argument::Ranks(flat.collect());
    });
    let order = Uncertain::Order { rule: 0 };
    assert_eq!(flat, Evaluation::Failed(Mismatch::Termination(order)));
    let (expected, found) = (theory.program(), other.program());
    let foreign = damaged(&|certificate| certificate.program = found);
    let program = Uncertain::Program { expected, found };
    assert_eq!(foreign, Evaluation::Failed(Mismatch::Termination(program)));
}

/// INVARIANT: a direct call of the chase refuses a state of another
/// preparation or of other scopes, and leaves it as it was. The facade
/// refuses such a continuation before the call, so only a direct call
/// reaches this check. The state is of a chase over no scope that ended. It
/// holds no row that a later step could find to be foreign, so a call
/// without the check would return a chase that leaves every claim out.
#[test]
fn a_direct_call_refuses_the_passes_of_another_preparation() {
    let [ours, theirs, _] = chases();
    let run = |(theory, request): &(PreparedTheory, Request), names: &[&str], state: &mut State| {
        let premises = names.iter().map(|name| theory.scope(name).unwrap());
        let premises: Vec<_> = premises.collect();
        let certificate =
            certify(theory, &premises, &mut Refusals::default(), &mut ledger()).unwrap();
        let question = theory.query(request.question).unwrap();
        let mut meter = ledger();
        chase(
            theory,
            Some(question),
            &premises,
            &certificate,
            state,
            &mut meter,
        )
    };
    let mut held = State::default();
    run(&ours, &[], &mut held).unwrap();
    for (other, names) in [(&theirs, &[][..]), (&ours, &["survey"][..])] {
        let mut state = held.clone();
        let refused = run(other, names, &mut state).unwrap_err();
        assert_eq!(refused, Halt::Failed(Mismatch::Foreign));
        assert_eq!(state, held);
    }
    run(&ours, &[], &mut held).unwrap();
}
