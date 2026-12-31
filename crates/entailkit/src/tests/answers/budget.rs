// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Several attempts on one question of signed rules under one budget:
//! leases and branches, small extensions, withdrawn scopes, stops and
//! refusals.

use alloc::boxed::Box;
use alloc::vec::Vec;

use entailkit_core::Quantity;
use entailkit_session::CONTROL;

use super::super::{fault, faults};
use super::recursion::{BACK, FACTS, FAR, LINE, RULES, line, place};
use super::{Relation, WIDE, asked, capped, chosen, engine, generated, investigate};
use crate::{
    Body, Cancellation, Cause, ConstraintKind, Continuation, ContractError, Denial, Derivation,
    Engine, EpistemicEnvelope, Evaluation, Evidence, HardConstraint, Information, Investigation,
    Kind, Measure, Outcome, PreparedTheory, Refused, Report, Request, RequestError, Side, Spend,
    Step, Stop, Table, Unverified,
};

/// The line `a < b < c < d` in the survey, which the audit closes into a
/// cycle, under the rules of a chain and the rule that a chain opposes the
/// converse comparison. The request asks whether `a` is below `b` over both
/// scopes. The survey alone supports it, and both scopes also oppose it.
fn signed() -> (PreparedTheory, Request) {
    let (laws, stated) = (chosen(&RULES, 0b100_0011), chosen(&FACTS, usize::MAX));
    let (theory, queries) = generated(&laws, &stated, &LINE);
    let query = queries[place(Relation::Lt, &[0, 1])];
    let request = asked(query, &["survey", "audit"], WIDE.steps);
    (theory, request)
}

pub(super) fn scopes(names: &[&str]) -> EpistemicEnvelope {
    EpistemicEnvelope {
        scopes: names.iter().map(|&name| name.into()).collect(),
    }
}

pub(super) fn open<'a>(
    engine: &'a Engine,
    theory: &'a PreparedTheory,
    request: &Request,
) -> Investigation<'a> {
    Investigation::open(engine, theory, request.clone()).unwrap()
}

/// Runs an attempt under a lease, from a continuation or from nothing.
pub(super) fn attempt(
    investigation: &mut Investigation<'_>,
    held: Option<Continuation>,
    names: &[&str],
    steps: u64,
) -> Outcome {
    let (selection, never) = (scopes(names), Cancellation::new());
    let branch = match held {
        Some(held) => investigation.extend(held, &selection, steps, &never),
        None => investigation.begin(&selection, steps, &never),
    };
    let outcome = investigation.run(branch.unwrap()).unwrap();
    assert!(outcome.receipt.spent.total() <= steps);
    outcome
}

/// Checks that the steps gone from the budget are those of the receipts and
/// the `beside` steps that no receipt holds, and that no step is lost: the
/// admission of the investigation, the step held back for a refusal, open
/// leases, refused attempts and checks.
fn conserved(investigation: &Investigation<'_>, beside: u64) {
    let balance = investigation.statement().balance;
    let receipts = investigation.receipts().iter();
    let ran: u64 = receipts.map(|receipt| receipt.spent.total()).sum();
    assert_eq!(balance.ceiling - balance.remaining, ran + beside);
}

/// The entries of the evidence a report delivers: a step or a row and each
/// term and premise it names, each table, each level and each identity.
fn delivered<'a>(evidence: impl IntoIterator<Item = &'a Evidence>) -> u64 {
    let steps = |derivation: &Derivation| -> usize {
        let named = |step: &Step| match step {
            Step::Claim(_) => 1,
            Step::Rule {
                substitution,
                premises,
                ..
            } => 1 + substitution.len() + premises.len(),
        };
        derivation.steps.iter().map(named).sum()
    };
    let rows = |tables: &[Table]| -> usize {
        let held = |table: &Table| table.rows.iter().map(|row| 1 + row.len()).sum::<usize>();
        tables.iter().map(|table| 1 + held(table)).sum()
    };
    let mut entries = 0;
    for piece in evidence {
        entries += match &piece.body {
            Body::Derivation(derivation) => steps(derivation),
            Body::Explanation(explanation) => {
                let levels = explanation.levels.iter().map(|level| 1 + rows(level));
                let named = explanation.identities.len();
                steps(&explanation.derivation) + named + levels.sum::<usize>()
            }
            Body::Interpretation(model) => rows(&model.tables),
            Body::Chase(_) => panic!("no theory here is chased"),
        };
    }
    entries as u64
}

/// The answer and the evidence of a report, without its account.
pub(super) fn answer(report: &Report) -> Report {
    Report {
        attempt: None,
        continuation: None,
        input: report.input.clone(),
        evaluation: report.evaluation,
        completeness: report.completeness,
        preservation: report.preservation,
        information: report.information,
        refusals: report.refusals,
        proof: report.proof.clone(),
        counterproof: report.counterproof.clone(),
        countermodel: report.countermodel.clone(),
        closure: report.closure.clone(),
        identities: report.identities,
    }
}

pub(super) fn rejected(refused: &Refused) -> Vec<(Kind, alloc::string::String, Cause)> {
    match &refused.denial {
        Denial::Rejected(rejection) => faults(rejection),
        Denial::Stopped(stop) => panic!("expected a rejection, found {stop}"),
    }
}

/// INVARIANT: two branches from one continuation compete for the steps the
/// first attempt left. The first attempt searches and checks, and 15 steps
/// remain. One branch leases them all. The other receives a typed stop with
/// its continuation, though the budget still holds the step that states
/// the stop, and that step is charged. The branch that ran out decides
/// nothing. A budget that gave each branch what its parent left would grant
/// both. A lease given up returns, less its admission.
#[test]
fn two_branches_compete_for_the_last_lease_and_neither_decides_by_exhaustion() {
    let (theory, request) = signed();
    let (engine, never) = (engine(), Cancellation::new());
    let mut roomy = open(&engine, &theory, &request);
    let opening = roomy.statement().balance.spent.total();
    let first = attempt(&mut roomy, None, &["survey"], 1 << 16)
        .receipt
        .spent;
    assert!(first.search > 0 && first.checking > 0);

    let ceiling = opening + first.total() + 1 + 15;
    let mut tight = open(&engine, &theory, &capped(&request, ceiling));
    let whole = attempt(&mut tight, None, &["survey"], first.total());
    assert_eq!(whole.report.evaluation, Evaluation::Completed);
    let balance = tight.statement().balance;
    assert_eq!((balance.remaining, balance.reserved), (15, 1));
    let held = whole.report.continuation.unwrap();

    let both = scopes(&["survey", "audit"]);
    let refused = |refused: Box<Refused>| {
        let stopped = matches!(
            refused.denial,
            Denial::Stopped(Stop::BudgetExhausted(bound)) if bound.limit == ceiling
        );
        assert!(stopped);
        assert_eq!(refused.continuation.as_ref(), Some(&held));
    };
    let winner = tight
        .extend(held.try_clone().unwrap(), &both, 15, &never)
        .unwrap();
    refused(
        tight
            .extend(held.try_clone().unwrap(), &both, 15, &never)
            .unwrap_err(),
    );
    refused(
        tight
            .extend(held.try_clone().unwrap(), &both, 1, &never)
            .unwrap_err(),
    );
    let balance = tight.statement().balance;
    assert_eq!((balance.remaining, balance.refused), (0, 2));
    assert_eq!(balance.spent.stop, 1);
    conserved(&tight, opening + 1 + 15);

    let stopped = tight.run(winner).unwrap();
    assert!(matches!(stopped.report.evaluation, Evaluation::Stopped(_)));
    assert_eq!(stopped.report.information, Information::Undetermined);
    let sides = (stopped.obligations.support, stopped.obligations.opposition);
    assert_eq!(sides, (Side::Open, Side::Open));
    assert_eq!(tight.receipts()[1].parent, Some(0));
    assert_eq!(tight.receipts()[0], whole.receipt);
    conserved(&tight, opening + 1);

    let given = roomy.begin(&both, 100, &never).unwrap();
    let before = roomy.statement().balance.remaining;
    assert_eq!(given.lease(), 100);
    assert_eq!(given.release(), None);
    let admission = 1 + 2 + 1;
    let after = roomy.statement().balance.remaining;
    assert_eq!(after, before + 100 - admission);
    conserved(&roomy, opening + 1 + admission);
}

/// INVARIANT: a chain of small extensions ends with the answer and the
/// evidence of one uninterrupted attempt, and the budget is charged for
/// every step of it. What the chain spends beyond that attempt is the
/// admission and the end of each extension and the replayed steps the
/// statement reports, to the step. An account that carried the work of the
/// earlier attempts for free, or that called a repeated reading new, would
/// not balance. The uninterrupted attempt takes the steps that
/// `Engine::investigate` takes.
#[test]
fn small_extensions_end_as_an_uninterrupted_attempt_and_state_their_replay() {
    let (theory, request) = signed();
    let engine = engine();
    let names = ["survey", "audit"];
    let mut single = open(&engine, &theory, &request);
    let whole = attempt(&mut single, None, &names, 1 << 16);
    assert_eq!(whole.report.information, Information::Both);
    let direct = investigate(&theory, &request);
    assert_eq!(answer(&whole.report), answer(&direct));
    let (ours, theirs) = (whole.report.attempt.unwrap(), direct.attempt.unwrap());
    assert_eq!(ours.work, theirs.work);
    assert_eq!(theirs.spend.work(), theirs.work);
    assert_eq!(single.statement().replayed, 0);
    let pieces = [&whole.report.proof, &whole.report.counterproof];
    let entries = delivered(pieces.into_iter().flatten());
    assert_eq!(whole.receipt.spent.output, 1 + entries);

    let mut chain = open(&engine, &theory, &request);
    let opening = chain.statement().balance.spent.total();
    // The last extension builds, checks and delivers the evidence whole.
    let mut without_search = whole.receipt.spent;
    without_search.search = 0;
    let lease = without_search.total();
    // A shorter lease between two of these repeats steps and gets less far.
    let leases = [lease, lease - 40, lease + 70];
    let mut last = attempt(&mut chain, None, &names, lease);
    while last.report.evaluation != Evaluation::Completed {
        assert_eq!(last.report.information, Information::Undetermined);
        assert!(chain.receipts().len() < 64, "the chain does not advance");
        let next = leases[chain.receipts().len() % leases.len()];
        last = attempt(&mut chain, last.report.continuation, &names, next);
    }
    assert!(chain.receipts().len() > 3);
    assert_eq!(answer(&last.report), answer(&whole.report));

    let statement = chain.statement();
    let spent = |receipts: &[crate::Receipt]| -> (u64, u64) {
        let total = receipts.iter().map(|receipt| receipt.spent.total()).sum();
        let ends = receipts.iter().map(|receipt| receipt.spent.admission + 1);
        (total, ends.sum())
    };
    let (total, ends) = spent(chain.receipts());
    assert_eq!(statement.balance.spent.total(), opening + total);
    let (alone, end) = spent(single.receipts());
    assert!(statement.replayed > 0);
    assert_eq!(total - ends, alone - end + statement.replayed);
}

/// The peak memory and the retained state of a statement.
fn memory(investigation: &Investigation<'_>) -> (u64, u64) {
    let statement = investigation.statement();
    let measures = (statement.peak_memory, statement.retained_state);
    let (Measure::Counted(peak), Measure::Counted(retained)) = measures else {
        panic!("the statement counts both");
    };
    (peak, retained)
}

/// INVARIANT: the retained state is the memory of every continuation that
/// exists and of the records, whoever holds it. A clone adds its facts, a
/// dropped one takes them away, a branch holds what it was made from until
/// it ends, and an attempt replaces the facts it took over by those it
/// leaves. When no continuation is left the records are, which only grow.
/// The peak covers competing branches together and never falls. A
/// statement that summed the attempts would not see the clones, and one
/// that took the greatest attempt would not see the branches beside it.
#[test]
fn a_statement_counts_every_continuation_while_it_exists() {
    let (theory, request) = signed();
    let engine = engine();
    let mut investigation = open(&engine, &theory, &request);
    assert_eq!(memory(&investigation), (CONTROL, 0));
    let (survey, never) = (scopes(&["survey"]), Cancellation::new());
    let first = attempt(&mut investigation, None, &["survey"], 1 << 16);
    let (peak, one) = memory(&investigation);
    assert!(peak >= CONTROL + first.report.attempt.unwrap().peak.of(Quantity::Memory));
    let held = first.report.continuation.unwrap();
    let facts = held.memory();
    let records = one - facts;
    assert!(facts > 0 && records > 0);

    let clones: Vec<_> = (0..3).map(|_| held.try_clone().unwrap()).collect();
    assert_eq!(memory(&investigation).1, records + 4 * facts);
    let live = |investigation: &Investigation<'_>| investigation.statement().balance.memory;
    assert_eq!(live(&investigation), CONTROL + records + 4 * facts);
    let mut branches: Vec<_> = clones
        .into_iter()
        .map(|clone| investigation.extend(clone, &survey, 1 << 16, &never))
        .map(Result::unwrap)
        .collect();
    assert_eq!(memory(&investigation).1, records + 4 * facts);
    // Each branch also holds its copies of the selection.
    let copies = live(&investigation) - (4 * CONTROL + records + 4 * facts);
    assert!(copies > 0 && copies % 3 == 0);
    drop(branches.pop());
    let back = branches.pop().unwrap().release().unwrap();
    let one = copies / 3;
    assert_eq!(
        live(&investigation),
        2 * CONTROL + records + 3 * facts + one
    );

    let ran = investigation.run(branches.pop().unwrap()).unwrap();
    let (most, retained) = memory(&investigation);
    let beside = CONTROL + records + 2 * facts;
    let alone = ran.report.attempt.unwrap().peak.of(Quantity::Memory);
    assert!(most >= beside + alone && most > peak);
    let left = ran.report.continuation.unwrap();
    let later = retained - 2 * facts - left.memory();
    assert!(later > records);
    drop((held, back, left));
    assert_eq!(memory(&investigation), (most, later));
    assert_eq!(live(&investigation), CONTROL + later);
}

/// BOUNDARY: the memory ceiling of an investigation holds for everything it
/// keeps together. At the peak it states, the same calls end in the same
/// answer. One byte below, an attempt stops, decides nothing, and is
/// answered once a clone that competes with it is dropped. A ceiling that
/// held for each attempt alone would let every attempt here end.
#[test]
fn the_memory_ceiling_holds_for_attempts_and_continuations_together() {
    let (theory, request) = signed();
    let engine = engine();
    let both = ["survey", "audit"];
    let under = |ceiling: u64| {
        let mut request = request.clone();
        request.envelopes.resource.memory = ceiling;
        let mut investigation = open(&engine, &theory, &request);
        let first = attempt(&mut investigation, None, &["survey"], 1 << 16);
        let held = first.report.continuation.unwrap();
        let competing: Vec<_> = (0..8).map(|_| held.try_clone().unwrap()).collect();
        let outcome = attempt(&mut investigation, Some(held), &both, 1 << 16);
        let peak = memory(&investigation).0;
        (investigation, competing, outcome, peak)
    };
    let (_, _, whole, peak) = under(u64::MAX);
    assert_eq!(whole.report.information, Information::Both);
    let (_, _, exact, same) = under(peak);
    assert_eq!(answer(&exact.report), answer(&whole.report));
    assert_eq!(same, peak);

    let (mut investigation, competing, stopped, most) = under(peak - 1);
    let Evaluation::Stopped(stop) = stopped.report.evaluation else {
        panic!("the ceiling holds for the clones too");
    };
    assert_eq!(stop.quantity(), Some(Quantity::Memory));
    assert_eq!(stopped.report.information, Information::Undetermined);
    assert!(most < peak);
    let guard = &competing[0];
    let balance = investigation.statement().balance;
    let room = (peak - 1 - balance.memory) / guard.memory();
    let copies: Vec<_> = (0..room).map(|_| guard.try_clone().unwrap()).collect();
    let full = investigation.statement().balance;
    let stop = guard.try_clone().unwrap_err();
    assert_eq!(stop.quantity(), Some(Quantity::Memory));
    assert_eq!(investigation.statement().balance, full);
    assert!(full.peak_memory < peak);
    drop(copies);
    drop(competing);
    let done = attempt(
        &mut investigation,
        stopped.report.continuation,
        &both,
        1 << 16,
    );
    assert_eq!(answer(&done.report), answer(&whole.report));

    let mut request = request.clone();
    request.envelopes.resource.memory = CONTROL - 1;
    let rejection = Investigation::open(&engine, &theory, request).unwrap_err();
    let cause = Cause::Request(RequestError::Unfunded);
    let expected = fault(Kind::LimitExceeded, "envelopes.resource.memory", cause);
    assert_eq!(faults(&rejection), [expected]);
}

/// INVARIANT: an extension that adds nothing is charged and is recorded as
/// having done no new useful work. A completed attempt extended under its
/// own scopes repeats its evidence, and all of its steps but the admission
/// and the end are replayed. An extension too small to pass the reading
/// adds nothing either. An extension under other scopes moves the facts
/// and is useful. An account that read usefulness from the steps spent, or
/// from the evidence a report holds, would call the first one useful.
#[test]
fn an_extension_that_adds_nothing_is_charged_and_recorded_as_idle() {
    let (theory, request) = signed();
    let engine = engine();
    let mut investigation = open(&engine, &theory, &request);
    let whole = attempt(&mut investigation, None, &["survey"], 1 << 16);
    assert!(whole.receipt.useful);
    let held = whole
        .report
        .continuation
        .as_ref()
        .map(|held| held.try_clone().unwrap());

    let again = attempt(
        &mut investigation,
        held.as_ref().map(|c| c.try_clone().unwrap()),
        &["survey"],
        1 << 16,
    );
    assert_eq!(answer(&again.report), answer(&whole.report));
    let spent = again.receipt.spent;
    assert!(!again.receipt.useful && spent.checking > 0);
    let replayed = spent.total() - spent.admission - 1;
    assert_eq!(again.receipt.replayed, replayed);

    let short = attempt(
        &mut investigation,
        held.as_ref().map(|c| c.try_clone().unwrap()),
        &["survey"],
        10,
    );
    assert!(!short.receipt.useful && short.receipt.spent.reading > 0);
    let both = ["survey", "audit"];
    let moved = attempt(&mut investigation, held, &both, 1 << 16);
    assert!(moved.receipt.useful && moved.receipt.spent.maintenance > 0);
    assert_eq!(investigation.statement().idle, 2);
}

/// INVARIANT: work is replayed when any earlier attempt paid for it, and
/// not only the attempt a later one continues. A second first attempt under
/// one selection repeats the first in full. Of two branches from one
/// continuation, one that goes no further repeats the other in full, and
/// one that goes further repeats exactly what the longest took, though a
/// shorter one ran between them. A first attempt that passes one cut short
/// in its reading repeats the part that was read. A return to
/// a selection that is already answered repeats all of its reading,
/// maintenance and search. None that adds nothing is useful. An account
/// that compared an attempt with its parent alone would call each of them
/// new work.
#[test]
fn work_that_a_sibling_or_an_earlier_first_attempt_paid_for_is_replayed() {
    let (theory, request) = signed();
    let engine = engine();
    let (survey, both) = (["survey"], ["survey", "audit"]);
    let body = |spent: Spend| spent.total() - spent.admission - 1;
    let mut twice = open(&engine, &theory, &request);
    let first = attempt(&mut twice, None, &survey, 1 << 16);
    let second = attempt(&mut twice, None, &survey, 1 << 16).receipt;
    assert_eq!(second.replayed, body(first.receipt.spent));
    assert!(first.receipt.useful && !second.useful);
    assert_eq!(second.parent, None);

    let held = first.report.continuation;
    let short = attempt(
        &mut twice,
        held.as_ref().map(|c| c.try_clone().unwrap()),
        &both,
        400,
    )
    .receipt;
    assert!(short.useful && short.replayed == short.spent.reading);
    let shorter = attempt(
        &mut twice,
        held.as_ref().map(|c| c.try_clone().unwrap()),
        &both,
        300,
    )
    .receipt;
    assert_eq!(shorter.replayed, body(shorter.spent));
    let again = attempt(
        &mut twice,
        held.as_ref().map(|c| c.try_clone().unwrap()),
        &both,
        400,
    )
    .receipt;
    assert_eq!((again.useful, again.replayed), (false, body(again.spent)));
    let further = attempt(&mut twice, held, &both, 1 << 16);
    assert_eq!(further.report.information, Information::Both);
    assert!(further.receipt.useful);
    assert_eq!(further.receipt.replayed, body(short.spent));

    let back = attempt(&mut twice, further.report.continuation, &survey, 1 << 16);
    let spent = back.receipt.spent;
    let known = spent.reading + spent.maintenance + spent.search;
    assert_eq!((back.receipt.useful, back.receipt.replayed), (false, known));
    assert_eq!(twice.statement().idle, 4);
    let anew = attempt(&mut twice, None, &both, 1 << 16).receipt;
    let known = anew.spent.reading + anew.spent.search;
    assert_eq!(anew.replayed, known);

    let mut partial = open(&engine, &theory, &request);
    let cut = attempt(&mut partial, None, &both, 40).receipt;
    assert_eq!(cut.spent.reading, body(cut.spent));
    let past = attempt(&mut partial, None, &both, 400).receipt;
    assert!(past.useful && past.spent.search > 0);
    assert_eq!(past.replayed, cut.spent.reading);
}

/// INVARIANT: an attempt that explains its answer pays for it from its
/// lease, and what it repeats is told from what it adds. It takes the steps
/// of `Engine::explain` and pays for the delivery of each step, identity
/// and level. After an attempt that kept its derivations, it repeats the
/// reading and the search and no evidence, and it is useful. After one that
/// explained, it repeats everything and is idle. An attempt that keeps its
/// derivations then repeats the first one whole. An account that took the
/// steps of any evidence for a repetition would call part of the first
/// explanation replayed.
#[test]
fn an_explanation_repeats_only_the_evidence_of_an_earlier_explanation() {
    let (theory, request) = signed();
    let (engine, never) = (engine(), Cancellation::new());
    let names = ["survey", "audit"];
    let mut investigation = open(&engine, &theory, &request);
    let mut explained = |held: Option<Continuation>| {
        let branch = match held {
            Some(held) => investigation.extend(held, &scopes(&names), 1 << 16, &never),
            None => investigation.begin(&scopes(&names), 1 << 16, &never),
        };
        investigation.run(branch.unwrap().explaining()).unwrap()
    };
    let first = explained(None);
    let direct = engine.explain(&theory, &request, None, &never);
    assert_eq!(answer(&first.report), answer(&direct));
    let work = |report: &Report| report.attempt.unwrap().work;
    assert_eq!(work(&first.report), work(&direct));
    let pieces = [&first.report.proof, &first.report.counterproof];
    let entries = delivered(pieces.into_iter().flatten());
    assert_eq!(first.receipt.spent.output, 1 + entries);

    let mut investigation = open(&engine, &theory, &request);
    let kept = attempt(&mut investigation, None, &names, 1 << 16);
    let mut explained = |held: Option<Continuation>| {
        let branch = investigation.extend(held.unwrap(), &scopes(&names), 1 << 16, &never);
        investigation.run(branch.unwrap().explaining()).unwrap()
    };
    let known = |spent: Spend| spent.reading + spent.maintenance + spent.search;
    let first = explained(kept.report.continuation);
    assert_eq!(first.receipt.replayed, known(first.receipt.spent));
    assert!(first.receipt.useful);
    let again = explained(first.report.continuation);
    let spent = again.receipt.spent;
    let whole = spent.total() - spent.admission - 1;
    assert_eq!(
        (again.receipt.useful, again.receipt.replayed),
        (false, whole)
    );
    let back = attempt(
        &mut investigation,
        again.report.continuation,
        &names,
        1 << 16,
    );
    let spent = back.receipt.spent;
    let whole = spent.total() - spent.admission - 1;
    assert_eq!((back.receipt.useful, back.receipt.replayed), (false, whole));
}

/// INVARIANT: steps buy no permission and no trust. With ample steps left,
/// an attempt that selects a scope the investigation was not opened with is
/// refused though the host grants that scope, and so is a continuation of a
/// theory that has changed, of another question, and of an attempt this
/// budget did not pay for. Each refusal searches nothing, is charged its
/// admission and its delivery, and returns the continuation. An
/// investigation that relied on `Engine::resume` alone would take the last
/// two continuations and the scope.
#[test]
fn a_leaked_scope_and_a_continuation_from_elsewhere_are_refused_and_charged() {
    let (engine, never) = (engine(), Cancellation::new());
    let (theory, queries) = line();
    let (longer, others) = {
        let stated = chosen(&FACTS, 0b1111);
        generated(&chosen(&RULES, 0b11), &stated, &super::recursion::CHAINS)
    };
    let ask = |query| asked(query, &["survey"], WIDE.steps);
    let survey = scopes(&["survey"]);
    let mut home = open(&engine, &theory, &ask(queries[FAR]));
    let own = attempt(&mut home, None, &["survey"], 1 << 16);
    let own = own.report.continuation.unwrap();
    let from = |theory: &PreparedTheory, request: &Request| {
        let mut other = open(&engine, theory, request);
        let outcome = attempt(&mut other, None, &["survey"], 1 << 16);
        outcome.report.continuation.unwrap()
    };
    let leak = |scope: &str| RequestError::OutsideInvestigation {
        scope: scope.into(),
    };
    let stale = RequestError::StaleSnapshot {
        expected: theory.snapshot(),
        found: longer.snapshot(),
    };
    let beside = investigate(&theory, &ask(queries[FAR])).continuation;
    let wide = scopes(&["survey", "audit"]);
    let at = "envelopes.epistemic.scopes[0]";
    let (held, refused) = ("continuation", Kind::Refused);
    let invalid = Kind::InvalidInput;
    let cases = [
        (own, &wide, refused, at, leak("audit")),
        (
            from(&longer, &ask(others[FAR])),
            &survey,
            invalid,
            held,
            stale,
        ),
        (
            from(&theory, &ask(queries[BACK])),
            &survey,
            invalid,
            held,
            RequestError::Continuation,
        ),
        (
            from(&theory, &ask(queries[FAR])),
            &survey,
            invalid,
            held,
            RequestError::Unaccounted,
        ),
        (
            beside.unwrap(),
            &survey,
            invalid,
            held,
            RequestError::Unaccounted,
        ),
    ];
    let mut aside = 3 + 1;
    for (continuation, selection, kind, path, error) in cases {
        let before = home.statement().balance.spent;
        let copy = continuation.try_clone().unwrap();
        let denied = home.extend(copy, selection, 1 << 16, &never).unwrap_err();
        assert_eq!(
            rejected(&denied),
            [fault(kind, path, Cause::Request(error))]
        );
        assert_eq!(denied.continuation, Some(continuation));
        let charged = Spend {
            admission: before.admission + 2 + selection.scopes.len() as u64,
            output: before.output + 1,
            ..before
        };
        assert_eq!(home.statement().balance.spent, charged);
        aside += 2 + selection.scopes.len() as u64 + 1;
        conserved(&home, aside);
    }
    assert_eq!(home.receipts().len(), 1);
}

/// BOUNDARY: the scope faults fill the list. Reporting a foreign
/// continuation as well must reserve the larger list while the first is
/// still held. A stop during this move returns the continuation unchanged.
#[test]
fn a_foreign_continuation_needs_room_beside_the_scope_faults() {
    let (theory, mut request) = signed();
    let engine = engine();
    let foreign = investigate(&theory, &request).continuation.unwrap();
    let outside = scopes(&["one", "two", "three", "four"]);
    let never = Cancellation::new();
    let reject = |home: &Investigation<'_>| {
        let denied = home
            .extend(foreign.try_clone().unwrap(), &outside, 16, &never)
            .unwrap_err();
        assert_eq!(denied.continuation.as_ref(), Some(&foreign));
        denied.denial
    };
    let whole = open(&engine, &theory, &request);
    let Denial::Rejected(reason) = reject(&whole) else {
        panic!("all five faults fit");
    };
    assert_eq!(reason.diagnostics().len(), 5);
    let peak = memory(&whole).0;
    // The foreign facts do not belong to the receiving budget. Its
    // grant covers the diagnostics alone.
    assert!(foreign.memory() + CONTROL > peak);
    request.envelopes.resource.memory = peak;
    let exact = open(&engine, &theory, &request);
    assert_eq!(reject(&exact), Denial::Rejected(reason));
    request.envelopes.resource.memory = peak - 1;
    let tight = open(&engine, &theory, &request);
    let scopes = tight.begin(&outside, 16, &never).unwrap_err();
    assert_eq!(rejected(&scopes).len(), 4);
    let Denial::Stopped(Stop::BudgetExhausted(bound)) = reject(&tight) else {
        panic!("the last fault would pass the ceiling");
    };
    assert_eq!((bound.name, bound.observed), ("memory", peak));
    assert_eq!(tight.statement().balance.memory, CONTROL);
}

/// INVARIANT: the limits of an opening request are checked apart. A hard
/// value constraint is refused at any ceiling, and a ceiling that covers
/// the admission and not a typed stop opens nothing. One step more does.
#[test]
fn an_investigation_opens_only_with_enforced_values_and_room_for_a_stop() {
    let (theory, request) = signed();
    let engine = engine();
    let admission = 1 + 2 + 1;
    let refused = |request: &Request| {
        let rejection = Investigation::open(&engine, &theory, request.clone()).unwrap_err();
        faults(&rejection)
    };
    let cause = Cause::Request(RequestError::Unfunded);
    let expected = fault(Kind::LimitExceeded, "envelopes.resource.steps", cause);
    assert_eq!(refused(&capped(&request, admission)), [expected]);
    let least = open(&engine, &theory, &capped(&request, admission + 1));
    let balance = least.statement().balance;
    assert_eq!((balance.reserved, balance.remaining), (1, 0));

    let mut bound = request;
    bound.envelopes.value.hard_constraints.push(HardConstraint {
        issuer: "registry".into(),
        scope: "survey".into(),
        kind: ConstraintKind::Prohibition,
    });
    let cause = Cause::Contract(ContractError::ValueConstraint);
    let path = "envelopes.value.hard_constraints[0]";
    assert_eq!(refused(&bound), [fault(Kind::Unsupported, path, cause)]);
}

/// INVARIANT: an attempt that stops at any step of its lease decides
/// nothing. Evidence that was built and not checked in time is not
/// delivered, and both obligations stay open. Evidence that was checked and
/// paid for survives with the contract and the scopes it was checked under:
/// `Engine::verify` accepts it, its side is settled, and the other side
/// stays open. An engine that reported its proposals at the deadline would
/// deliver evidence with no check, and one that took silence for absence
/// would report the comparison as supported once its proof was checked.
#[test]
fn only_checked_evidence_survives_a_stop_and_the_other_obligation_stays_open() {
    let (theory, request) = signed();
    let mut request = request;
    request.envelopes.epistemic = scopes(&["survey"]);
    let engine = engine();
    let mut investigation = open(&engine, &theory, &request);
    let whole = attempt(&mut investigation, None, &["survey"], 1 << 14);
    assert_eq!(whole.report.information, Information::Supported);
    assert_eq!(whole.surviving, []);
    let pieces = [&whole.report.proof, &whole.report.countermodel];
    let entries = delivered(pieces.into_iter().flatten());
    assert_eq!(whole.receipt.spent.output, 1 + entries);
    let sides = (whole.obligations.support, whole.obligations.opposition);
    assert_eq!(sides, (Side::Holds, Side::Fails));

    let (mut unchecked, mut survived) = (0, 0);
    for lease in whole.receipt.spent.admission + 1..whole.receipt.spent.total() {
        let stopped = attempt(&mut investigation, None, &["survey"], lease);
        let report = &stopped.report;
        assert!(matches!(report.evaluation, Evaluation::Stopped(_)));
        assert_eq!(report.information, Information::Undetermined);
        assert_eq!((&report.proof, &report.countermodel), (&None, &None));
        assert_eq!(stopped.receipt.spent.stop, 1);
        let sides = (stopped.obligations.support, stopped.obligations.opposition);
        let Some(checked) = stopped.surviving.first() else {
            unchecked += u32::from(stopped.receipt.spent.checking > 0);
            assert_eq!(sides, (Side::Open, Side::Open));
            continue;
        };
        survived += 1;
        let paid = delivered([&checked.evidence]);
        assert_eq!(stopped.receipt.spent.output, paid);
        assert_eq!(sides, (Side::Holds, Side::Open));
        assert_eq!(Some(checked.identity), whole.report.identities.proof);
        assert_eq!(checked.contract, theory.contract());
        let judgment = engine.verify(&theory, &request, &checked.evidence);
        assert_eq!(judgment.as_ref(), Ok(&checked.judgment));
    }
    assert!(unchecked > 0 && survived > 0);
}

/// INVARIANT: a cancelled attempt takes no step of work, still states its
/// stop from the step its lease holds back, and returns its continuation.
/// A branch asked for after the cancellation is not admitted. A lease that
/// had to reserve its stop would find the flag set and state nothing.
#[test]
fn a_cancelled_attempt_is_charged_its_stop_and_decides_nothing() {
    let (theory, request) = signed();
    let engine = engine();
    let mut investigation = open(&engine, &theory, &request);
    let (cancellation, both) = (Cancellation::new(), scopes(&["survey", "audit"]));
    let branch = investigation.begin(&both, 1 << 14, &cancellation).unwrap();
    cancellation.cancel();
    let outcome = investigation.run(branch).unwrap();
    let stopped = Evaluation::Stopped(Stop::Cancelled);
    assert_eq!(outcome.report.evaluation, stopped);
    assert_eq!(outcome.report.information, Information::Undetermined);
    assert!(outcome.report.continuation.is_some());
    let spent = Spend {
        admission: 4,
        stop: 1,
        ..Spend::default()
    };
    assert_eq!(outcome.receipt.spent, spent);

    let denied = investigation
        .begin(&both, 1 << 14, &cancellation)
        .unwrap_err();
    assert_eq!(denied.denial, Denial::Stopped(Stop::Cancelled));
    assert_eq!(investigation.statement().balance.spent.stop, 2);
    // The refused branch paid for its stop and not for its admission.
    conserved(&investigation, 4 + 1 + 1);
}

/// INVARIANT: signed rules run through one investigation with repeated
/// extensions and a scope that leaves and returns. Both scopes support and
/// oppose the comparison. The audit is withdrawn and then restored, each
/// time in extensions too small to finish at once, and each move ends with
/// the answer and the countermodel of a fresh attempt under its selection:
/// without the audit the cycle and what it opposed are gone. The moves are
/// charged as maintenance, and the receipt of the first answer stands
/// under the scopes it was given for. A budget that kept the withdrawn
/// facts would still oppose the comparison.
#[test]
fn a_withdrawn_scope_is_maintained_over_repeated_extensions_of_one_budget() {
    let (theory, request) = signed();
    let engine = engine();
    let mut investigation = open(&engine, &theory, &request);
    let both = ["survey", "audit"];
    let first = attempt(&mut investigation, None, &both, 1 << 16);
    assert_eq!(first.report.information, Information::Both);

    let mut held = first.report.continuation;
    let moves = [
        (&both[..1], Information::Supported),
        (&both[..], Information::Both),
    ];
    for (names, answered) in moves {
        let mut request = request.clone();
        request.envelopes.epistemic = scopes(names);
        let fresh = investigate(&theory, &request);
        let spent = fresh.attempt.unwrap().spend;
        let lease = spent.reading + spent.evidence + spent.checking + 64;
        let before = investigation.receipts().len();
        let last = loop {
            assert!(investigation.receipts().len() < before + 16);
            let next = attempt(&mut investigation, held, names, lease);
            if next.report.evaluation == Evaluation::Completed {
                break next.report;
            }
            assert_eq!(next.report.information, Information::Undetermined);
            held = next.report.continuation;
        };
        assert!(investigation.receipts().len() > before + 1);
        assert_eq!(last.information, answered);
        assert_eq!(last.information, fresh.information);
        assert_eq!(last.countermodel, fresh.countermodel);
        assert_eq!(last.counterproof.is_some(), fresh.counterproof.is_some());
        held = last.continuation;
    }
    assert!(investigation.statement().balance.spent.maintenance > 0);
    assert_eq!(investigation.receipts()[0], first.receipt);
    assert_eq!(first.receipt.selection, scopes(&both));
}

/// INVARIANT: a check of presented evidence draws on the budget and is
/// charged as checking, a check that runs out neither accepts nor refutes,
/// and a branch runs only in the investigation that leased its steps.
#[test]
fn a_check_and_a_branch_are_charged_to_the_investigation_that_leased_them() {
    let (theory, request) = signed();
    let (engine, never) = (engine(), Cancellation::new());
    let investigation = open(&engine, &theory, &request);
    let both = scopes(&["survey", "audit"]);
    let proof = investigate(&theory, &request).proof.unwrap();
    let before = investigation.statement().balance.spent;
    let judgment = investigation.verify(&proof, &both, 1 << 10, &never);
    assert_eq!(judgment.unwrap().supported(), Some(true));
    let short = investigation.verify(&proof, &both, 6, &never);
    assert!(matches!(short, Err(Unverified::Stopped(_))));
    let after = investigation.statement().balance.spent;
    assert!(after.checking > before.checking);
    assert_eq!((after.output, after.stop), (before.output + 1, 1));
    assert_eq!(after.search, 0);

    let mut other = open(&engine, &theory, &request);
    let branch = investigation.begin(&both, 100, &never).unwrap();
    let returned = other.run(branch).unwrap_err();
    assert_eq!(returned.lease(), 100);
    assert_eq!(other.receipts(), []);
    conserved(&other, 4 + 1);
}
