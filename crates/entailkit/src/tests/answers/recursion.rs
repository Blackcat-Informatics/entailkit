// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Rule sets that read their own conclusions, through the public entry
//! points: the least model against a reference that tries every
//! assignment, evidence the checker refuses, resumed attempts and a change
//! of the selected scopes.

use alloc::vec::Vec;

use entailkit_datalog::{Halt, Materialization, saturate};
use entailkit_kernel::{Refusal, check_closure};
use entailkit_session::Ledger;

use super::super::{fault, faults};
use super::{
    Frame, Law, Relation, SELECTIONS, Statement, WIDE, answered, asked, capped, chosen,
    consequences, derivation, engine, generated, interpretation, investigate, operands, questions,
    refused,
};
use crate::{
    Amounts, Body, Cancellation, Cause, Continuation, Evaluation, Force, Information, Input, Kind,
    Mismatch, PreparedTheory, QueryRef, Report, Request, RequestError, Sign, Step, Stop,
};

/// Four items and the relations the rules conclude, of one, two and three
/// operands.
pub(super) const LINE: Frame = Frame {
    items: 4,
    relations: &[
        (Relation::Lt, 2),
        (Relation::Gt, 2),
        (Relation::Chain, 2),
        (Relation::Top, 1),
        (Relation::Between, 3),
    ],
};

/// Four items and the one relation the two rules of a chain conclude.
pub(super) const CHAINS: Frame = Frame {
    items: 4,
    relations: &[(Relation::Chain, 2)],
};

/// The positions among the questions of `CHAINS` of `chain(a, d)`, which
/// follows along the line, and of `chain(d, a)`, which does not.
pub(super) const FAR: usize = 3;
pub(super) const BACK: usize = 12;

pub(super) const RULES: [Law; 9] = [
    // chain(X, Y) when lt(X, Y)
    Law {
        variables: 2,
        body: &[(Sign::Positive, Relation::Lt, &[0, 1])],
        head: (Sign::Positive, Relation::Chain, &[0, 1]),
    },
    // chain(X, Z) when chain(X, Y) and lt(Y, Z)
    Law {
        variables: 3,
        body: &[
            (Sign::Positive, Relation::Chain, &[0, 1]),
            (Sign::Positive, Relation::Lt, &[1, 2]),
        ],
        head: (Sign::Positive, Relation::Chain, &[0, 2]),
    },
    // gt(Y, X) when chain(X, Y)
    Law {
        variables: 2,
        body: &[(Sign::Positive, Relation::Chain, &[0, 1])],
        head: (Sign::Positive, Relation::Gt, &[1, 0]),
    },
    // chain(X, Y) when gt(Y, X)
    Law {
        variables: 2,
        body: &[(Sign::Positive, Relation::Gt, &[1, 0])],
        head: (Sign::Positive, Relation::Chain, &[0, 1]),
    },
    // top(X) when chain(X, X)
    Law {
        variables: 1,
        body: &[(Sign::Positive, Relation::Chain, &[0, 0])],
        head: (Sign::Positive, Relation::Top, &[0]),
    },
    // between(X, Y, Z) when chain(X, Y) and chain(Y, Z)
    Law {
        variables: 3,
        body: &[
            (Sign::Positive, Relation::Chain, &[0, 1]),
            (Sign::Positive, Relation::Chain, &[1, 2]),
        ],
        head: (Sign::Positive, Relation::Between, &[0, 1, 2]),
    },
    // not lt(Y, X) when chain(X, Y)
    Law {
        variables: 2,
        body: &[(Sign::Positive, Relation::Chain, &[0, 1])],
        head: (Sign::Negative, Relation::Lt, &[1, 0]),
    },
    // chain(X, Z) when chain(X, Y) and chain(Y, Z)
    Law {
        variables: 3,
        body: &[
            (Sign::Positive, Relation::Chain, &[0, 1]),
            (Sign::Positive, Relation::Chain, &[1, 2]),
        ],
        head: (Sign::Positive, Relation::Chain, &[0, 2]),
    },
    // lt(X, Z) when lt(X, Y) and lt(Y, Z)
    Law {
        variables: 3,
        body: &[
            (Sign::Positive, Relation::Lt, &[0, 1]),
            (Sign::Positive, Relation::Lt, &[1, 2]),
        ],
        head: (Sign::Positive, Relation::Lt, &[0, 2]),
    },
];

/// The rules by which only a rule with two `chain` literals extends a
/// chain, and those by which `chain` and `gt` conclude each other and
/// neither reads itself.
const DOUBLING: usize = 0b1000_0001;
const MUTUAL: usize = 0b0000_1101;

/// The survey states the line `a < b < c < d`. The audit closes the line
/// into a cycle, states one comparison of the survey again, states a
/// `chain` fact the survey derives, and states a `gt` fact.
pub(super) const FACTS: [Statement; 7] = [
    (
        (Sign::Positive, Relation::Lt, &[0, 1]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Lt, &[1, 2]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Lt, &[2, 3]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Lt, &[3, 0]),
        true,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Lt, &[1, 2]),
        true,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Chain, &[0, 1]),
        true,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Gt, &[0, 2]),
        true,
        Force::Asserted,
    ),
];

/// The line in the survey under the two rules of a chain, with one query
/// for each pair of items.
pub(super) fn line() -> (PreparedTheory, Vec<QueryRef>) {
    generated(&chosen(&RULES, 0b11), &chosen(&FACTS, 0b111), &CHAINS)
}

pub(super) fn resumed(theory: &PreparedTheory, request: &Request, held: Continuation) -> Report {
    engine().resume(theory, request, held, &Cancellation::new())
}

/// The position of an atom among the questions of `LINE`.
pub(super) fn place(relation: Relation, items: &[usize]) -> usize {
    let asked = (relation, items.to_vec());
    let listed = questions(&LINE);
    let found = listed.iter().position(|question| *question == asked);
    found.unwrap()
}

/// The answers to every question of `LINE` under these scopes, over the
/// rules a mask selects and every statement, each checked against the
/// reference.
fn swept(mask: usize, scopes: &[&str]) -> Vec<Information> {
    let (laws, stated) = (chosen(&RULES, mask), chosen(&FACTS, usize::MAX));
    let (theory, queries) = generated(&laws, &stated, &LINE);
    let known = consequences(&laws, &stated, scopes, LINE.items);
    let reports = answered(&theory, &queries, &known, &LINE, scopes);
    reports.iter().map(|report| report.information).collect()
}

/// INVARIANT: on every question of every scope selection over a theory of
/// four items whose rules read their own conclusions, the engine gives the
/// answer of a reference that tries every assignment until nothing new
/// follows. The relations take one, two and three operands, two of them
/// conclude each other, and a rule closes the stated relation `lt` itself.
/// In the survey `chain(a, d)` follows only by applying a recursive rule
/// to its own conclusion twice, which defeats an evaluator that applies
/// each rule once. `top(a)` follows only when the
/// audit closes the line into a cycle, and `lt(a, b)` is then both
/// supported and opposed.
///
/// Two smaller rule sets are asked in the survey. Under the first, a chain
/// of two steps rests on two facts of one round, which defeats an
/// evaluator that joins a new fact only with older ones. Under the second,
/// `gt(b, a)` follows from a `chain` fact of the round before, which
/// defeats an evaluator that repeats only a relation that reads itself.
#[test]
fn a_recursive_theory_gets_the_answers_of_a_reference_that_tries_every_assignment() {
    let [survey, audit, both] = SELECTIONS.map(|scopes| swept(usize::MAX, scopes));
    let far = place(Relation::Chain, &[0, 3]);
    assert_eq!(
        (survey[far], audit[far]),
        (Information::Supported, Information::Neither)
    );
    let top = place(Relation::Top, &[0]);
    assert_eq!(
        (survey[top], both[top]),
        (Information::Neither, Information::Supported)
    );
    let between = place(Relation::Between, &[0, 1, 3]);
    assert_eq!(survey[between], Information::Supported);
    let below = place(Relation::Lt, &[0, 1]);
    assert_eq!(
        (survey[below], both[below]),
        (Information::Supported, Information::Both)
    );

    let doubled = swept(DOUBLING, SELECTIONS[0]);
    assert_eq!(doubled[far], Information::Supported);
    let mutual = swept(MUTUAL, SELECTIONS[0]);
    let above = place(Relation::Gt, &[1, 0]);
    assert_eq!(mutual[above], Information::Supported);
}

/// INVARIANT: the checker refuses evidence about a recursive rule set that
/// an evaluator with a defect could propose. A derivation whose last step
/// takes its own conclusion as the premise of the recursive rule is out of
/// order. An interpretation that lacks `chain(a, d)`, which the recursive
/// rule derives from `chain(a, c)`, does not satisfy that rule.
#[test]
fn the_checker_refuses_a_circular_proof_and_an_interpretation_that_is_not_closed() {
    let (theory, queries) = line();
    let request = asked(queries[FAR], &["survey"], WIDE.steps);
    let Some(Body::Derivation(proof)) =
        investigate(&theory, &request).proof.map(|found| found.body)
    else {
        panic!("a chain along the line has no proof");
    };
    let mut steps = proof.steps.to_vec();
    let last = u32::try_from(steps.len() - 1).unwrap();
    let Some(Step::Rule { rule, premises, .. }) = steps.last_mut() else {
        panic!("the proof ends with a claim");
    };
    assert_eq!(*rule, 1);
    premises[0] = last;
    let circular = Mismatch::Order {
        step: last,
        port: 0,
    };
    let evidence = derivation(&theory, steps);
    assert_eq!(refused(&theory, &request, &evidence), circular);

    let converse = asked(queries[BACK], &["survey"], WIDE.steps);
    let report = investigate(&theory, &converse);
    assert_eq!(report.information, Information::Neither);
    let Some(Body::Interpretation(model)) = report.countermodel.map(|found| found.body) else {
        panic!("a chain against the line has no countermodel");
    };
    let (a, d) = (operands(&theory, 0)[0], operands(&theory, 2)[1]);
    let mut tables = model.tables.to_vec();
    let mut dropped = 0;
    for table in &mut tables {
        let rows = table.rows.iter();
        let kept: Vec<_> = rows.filter(|row| ***row != [a, d]).cloned().collect();
        dropped += table.rows.len() - kept.len();
        table.rows = kept.into();
    }
    assert_eq!(dropped, 1);
    let evidence = interpretation(&theory, tables);
    let open = Mismatch::Law { rule: 1 };
    assert_eq!(refused(&theory, &converse, &evidence), open);
}

/// Five items and the relation whose proofs are read.
const FIVE: Frame = Frame {
    items: 5,
    relations: &[(Relation::Chain, 2)],
};

/// chain(X, Z) when chain(X, Y) and gt(Z, Y)
const THROUGH: Law = Law {
    variables: 3,
    body: &[
        (Sign::Positive, Relation::Chain, &[0, 1]),
        (Sign::Positive, Relation::Gt, &[2, 1]),
    ],
    head: (Sign::Positive, Relation::Chain, &[0, 2]),
};

/// `a` chains to `d` and `b` to `c` by a stated fact, and `a` to `c` and
/// `b` to `d` by a fact that follows from a comparison one commit later.
/// `c` and `d` chain to `e`.
const CROSSED: [Statement; 6] = [
    (
        (Sign::Positive, Relation::Chain, &[0, 3]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Chain, &[1, 2]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Lt, &[0, 2]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Lt, &[1, 3]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Chain, &[2, 4]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Chain, &[3, 4]),
        false,
        Force::Asserted,
    ),
];

/// `c` is less than `e`, so the second rule of a chain takes a chain that
/// ends at `c` on to `e`.
const ALSO: Statement = (
    (Sign::Positive, Relation::Lt, &[2, 4]),
    false,
    Force::Asserted,
);

/// INVARIANT: of the ways one application of a rule concludes a row, the
/// derivation kept is the one whose body literals read the least rows,
/// whatever runs hold those rows. In one commit `chain(a, e)` follows
/// through `d` by a stated fact and through `c` by a fact of the commit
/// before, and `chain(b, e)` follows through the same two items with
/// those places exchanged. Both proofs go through the item whose digest is
/// the lesser. An evaluator that keeps the first way it finds takes each
/// proof through the stated fact, and so the two through different items.
///
/// With one more comparison, a later rule concludes `chain(a, e)` in the
/// same commit. The row keeps the least way of the first application that
/// concludes it. That defeats an evaluator that compares the ways of two
/// applications, whose solutions do not share their places.
#[test]
fn the_derivation_kept_reads_the_least_rows_whatever_runs_hold_them() {
    let mut laws = chosen(&RULES, 0b101);
    laws.push(&THROUGH);
    let mut stated = chosen(&CROSSED, usize::MAX);
    let least = |theory: &PreparedTheory| {
        let [c, d] = [4, 5].map(|claim| operands(theory, claim)[0]);
        let digests = [c, d].map(|item| theory.terms().digest(item).unwrap());
        if digests[0] < digests[1] { c } else { d }
    };
    let ending = |theory: &PreparedTheory, query: QueryRef| {
        let request = asked(query, &["survey"], WIDE.steps);
        let Some(Body::Derivation(proof)) =
            investigate(theory, &request).proof.map(|found| found.body)
        else {
            panic!("a chain through two items has no proof");
        };
        let Some(Step::Rule {
            rule, substitution, ..
        }) = proof.steps.last()
        else {
            panic!("the proof ends with a claim");
        };
        (*rule, substitution[1])
    };
    let (theory, queries) = generated(&laws, &stated, &FIVE);
    for from in [0, 1] {
        let found = ending(&theory, queries[from * FIVE.items + 4]);
        assert_eq!(found, (2, least(&theory)));
    }
    laws.extend(chosen(&RULES, 0b10));
    stated.push(&ALSO);
    let (theory, queries) = generated(&laws, &stated, &FIVE);
    assert_eq!(ending(&theory, queries[4]), (2, least(&theory)));
}

/// INVARIANT: the closure of one relation holds every row of each relation
/// its rules read and of no other, with grounds for each row. The checker
/// accepts it for the scopes it was derived from, refuses it for a scope
/// that states none of its claims and refuses it for a relation it has no
/// table for. A state that a stop left continues to the same closure.
#[test]
fn a_closure_holds_every_row_a_relation_rests_on() {
    let laws: Vec<&Law> = RULES[..7].iter().collect();
    let facts: Vec<&Statement> = FACTS[..3].iter().collect();
    let (theory, _) = generated(&laws, &facts, &LINE);
    let survey = [theory.scope("survey").unwrap()];
    let audit = [theory.scope("audit").unwrap()];
    // The head of the rule for `between` and of the one for `not lt`.
    let between = theory.rules()[5].head[0].relation;
    let lt = theory.rules()[6].head[0].relation;
    let ledger = |steps| Ledger::new(steps, Amounts::UNBOUNDED, &Cancellation::new());

    let mut state = Materialization::default();
    let mut whole = ledger(WIDE.steps);
    let closure = saturate(&theory, between, &survey, &mut state, &mut whole).unwrap();
    let mut rows: Vec<(Sign, usize)> = Vec::new();
    for table in &closure.interpretation.tables {
        rows.push((table.sign, table.rows.len()));
    }
    rows.sort_unstable();
    // The line has three steps of `lt`, six pairs in order, each a `chain`
    // and a `gt`, and four triples in order.
    let held = [3, 4, 6, 6].map(|count| (Sign::Positive, count));
    assert_eq!(rows, held);
    assert_eq!(closure.derivation.steps.len(), 19);

    let checked = |relation, scopes: &[_]| {
        let mut meter = ledger(WIDE.steps);
        let memory = |meter: &Ledger| meter.levels().held().of(crate::Quantity::Memory);
        let before = memory(&meter);
        let result = check_closure(&theory, relation, scopes, &closure, &mut meter);
        if result.is_err() {
            assert_eq!(memory(&meter), before);
        }
        result
    };
    assert_eq!(checked(between, &survey).unwrap().relation(), between);
    assert_eq!(checked(lt, &survey).unwrap().relation(), lt);
    let refused = checked(between, &audit);
    assert!(matches!(
        refused,
        Err(Refusal::Mismatch(Mismatch::Scope { .. }))
    ));
    let top = theory.rules()[4].head[0].relation;
    let refused = checked(top, &survey);
    assert_eq!(refused, Err(Refusal::Mismatch(Mismatch::Uncovered)));

    let mut state = Materialization::default();
    let mut short = ledger(whole.work().steps / 2);
    let stopped = saturate(&theory, between, &survey, &mut state, &mut short);
    assert!(matches!(stopped, Err(Halt::Stopped(_))));
    let resumed = saturate(
        &theory,
        between,
        &survey,
        &mut state,
        &mut ledger(WIDE.steps),
    );
    assert_eq!(resumed, Ok(closure.clone()));
}

/// INVARIANT: an attempt that stops at its ceiling decides nothing and
/// returns a continuation, and the attempt resumed from it ends with the
/// facts, the answer and the evidence of an attempt that was never
/// interrupted. That holds from every ceiling below the work the
/// uninterrupted attempt needs, for a question with a recursive proof and
/// for one with a countermodel. A resumed attempt counts the work of the
/// attempt it continues: under the ceiling that stopped the first attempt
/// it stops again.
#[test]
fn a_resumed_attempt_ends_as_an_uninterrupted_one_from_every_ceiling() {
    use super::budget::answer as outcome;

    let (theory, queries) = line();
    for query in [queries[FAR], queries[BACK]] {
        let request = asked(query, &["survey"], WIDE.steps);
        let whole = investigate(&theory, &request);
        assert_eq!(whole.evaluation, Evaluation::Completed);
        let facts = whole.continuation.as_ref().map(|held| &held.state);
        for steps in 0..whole.attempt.unwrap().work.steps {
            let stopped = investigate(&theory, &capped(&request, steps));
            let ended = matches!(
                stopped.evaluation,
                Evaluation::Stopped(Stop::BudgetExhausted(_))
            );
            assert!(ended, "a ceiling of {steps} steps did not stop the attempt");
            assert_eq!(stopped.information, Information::Undetermined);
            let spent = stopped.attempt.unwrap().work;
            let held = stopped.continuation.unwrap();
            let again = resumed(&theory, &capped(&request, steps), held.try_clone().unwrap());
            assert!(matches!(again.evaluation, Evaluation::Stopped(_)));

            let report = resumed(&theory, &request, held);
            assert_eq!(report.attempt.unwrap().carried, spent);
            assert_eq!(outcome(&report), outcome(&whole));
            assert_eq!(report.continuation.as_ref().map(|held| &held.state), facts);
        }
    }
}

/// INVARIANT: a continuation is taken only with a request for the question
/// and with the prepared theory it came from. With another question of
/// its theory, with the same question of a theory of another snapshot, or
/// with the same question of a second preparation of its theory, which
/// has its snapshot, the request is invalid input at `continuation`, no
/// attempt runs and the continuation comes back unchanged.
#[test]
fn a_continuation_of_another_question_or_theory_is_refused_and_returned() {
    let (theory, queries) = line();
    let request = |query: QueryRef| asked(query, &["survey"], WIDE.steps);
    let needed = investigate(&theory, &request(queries[FAR]))
        .attempt
        .unwrap();
    let halfway = capped(&request(queries[FAR]), needed.work.steps / 2);
    let held = investigate(&theory, &halfway).continuation.unwrap();
    let (shorter, others) = generated(&chosen(&RULES, 0b11), &chosen(&FACTS, 0b11), &CHAINS);
    let (again, agains) = line();
    assert_eq!(again.snapshot(), theory.snapshot());

    let cause = Cause::Request(RequestError::Continuation);
    let expected = [fault(Kind::InvalidInput, "continuation", cause)];
    let presented = [
        (&theory, request(queries[BACK])),
        (&shorter, request(others[FAR])),
        (&again, request(agains[FAR])),
    ];
    for (theory, request) in presented {
        let report = resumed(theory, &request, held.try_clone().unwrap());
        let Input::Invalid(rejection) = &report.input else {
            panic!("a continuation of another question or theory was taken");
        };
        assert_eq!(faults(rejection), expected);
        assert_eq!(report.evaluation, Evaluation::Inapplicable);
        assert_eq!(report.attempt, None);
        assert_eq!(report.continuation.as_ref(), Some(&held));
    }
}

/// INVARIANT: an attempt resumed under another selection of scopes reports
/// the answer and the interpretation of a fresh attempt under that
/// selection. The walk passes through every ordered pair of the three
/// selections, on every question of one or two operands and on the
/// `between` questions that begin at `a`. Leaving the audit withdraws the
/// comparison that closes the cycle, and every fact that rested on it
/// goes, the facts of `chain` and
/// `gt` that rest on each other included: `top(a)` is supported under both
/// scopes and not in the survey. `lt(b, c)` is stated in both scopes and
/// survives the loss of either. `chain(a, b)` is derived in the survey and
/// stated in the audit, and holds under each selection for its own reason.
#[test]
fn a_change_of_scopes_is_maintained_to_the_report_of_a_fresh_attempt() {
    let (laws, stated) = (chosen(&RULES, usize::MAX), chosen(&FACTS, usize::MAX));
    let (theory, queries) = generated(&laws, &stated, &LINE);
    let request =
        |query: QueryRef, selection: usize| asked(query, SELECTIONS[selection], WIDE.steps);
    let mut withdrawn = false;
    for (&query, (relation, items)) in queries.iter().zip(questions(&LINE)) {
        if relation == Relation::Between && items[0] != 0 {
            continue;
        }
        let fresh = [0, 1, 2].map(|selection| investigate(&theory, &request(query, selection)));
        let Some(mut held) = fresh[0]
            .continuation
            .as_ref()
            .map(|c| c.try_clone().unwrap())
        else {
            panic!("a completed attempt returned no continuation");
        };
        for selection in [2, 1, 0, 1, 2, 0] {
            let report = resumed(&theory, &request(query, selection), held);
            let expected = &fresh[selection];
            assert_eq!(report.evaluation, Evaluation::Completed);
            assert_eq!(report.information, expected.information);
            assert_eq!(report.countermodel, expected.countermodel);
            held = report.continuation.unwrap();
        }
        let answers = (fresh[0].information, fresh[2].information);
        let cycle = (Information::Neither, Information::Supported);
        withdrawn |= relation == Relation::Top && answers == cycle;
    }
    assert!(withdrawn);
}

/// INVARIANT: a change of scopes is maintained from an attempt that stopped
/// part way as it is from one that ran to its end. Attempts on
/// `chain(d, b)` are stopped at ceilings spread over their work and
/// resumed under another selection: out of the cycle and into it, and
/// between the survey and the audit. Some stops fall inside the rounds of
/// `lt`, whose own stated rows then change. Each resumed attempt reports
/// the answer and the interpretation of a fresh attempt under its
/// selection.
///
/// In a second theory the audit states only `chain(a, b)`, which the
/// survey derives from `lt(a, b)`, and the question is `chain(a, d)`.
/// Stops then fall inside the rounds of `chain` while only its own stated
/// rows change. Leaving the audit takes the stated fact away, and the rule
/// that reads no `chain` fact concludes it again. That defeats a move that
/// keeps the commits of the stratum it stopped in, since such a rule is
/// applied in the first commit alone.
#[test]
fn a_stopped_attempt_resumed_under_other_scopes_reports_as_a_fresh_one() {
    let (laws, stated) = (chosen(&RULES, usize::MAX), chosen(&FACTS, usize::MAX));
    let (cycle, cycles) = generated(&laws, &stated, &LINE);
    let (laws, stated) = (chosen(&RULES, 0b11), chosen(&FACTS, 0b10_0111));
    let (alone, chains) = generated(&laws, &stated, &CHAINS);
    let cases = [
        (&cycle, cycles[place(Relation::Chain, &[3, 1])]),
        (&alone, chains[FAR]),
    ];
    for (theory, query) in cases {
        let request = |selection: usize| asked(query, SELECTIONS[selection], WIDE.steps);
        for (from, to) in [(2, 0), (0, 2), (0, 1), (1, 0)] {
            let fresh = investigate(theory, &request(to));
            let needed = investigate(theory, &request(from)).attempt.unwrap();
            let spread = usize::try_from(needed.work.steps / 48 + 1).unwrap();
            for steps in (0..needed.work.steps).step_by(spread) {
                let stopped = investigate(theory, &capped(&request(from), steps));
                let Some(held) = stopped.continuation else {
                    panic!("an attempt stopped at {steps} steps returned no continuation");
                };
                let report = resumed(theory, &request(to), held);
                assert_eq!(report.evaluation, Evaluation::Completed);
                assert_eq!(report.information, fresh.information);
                assert_eq!(report.countermodel, fresh.countermodel);
            }
        }
    }
}

/// INVARIANT: a change of scopes that stops at its ceiling loses nothing.
/// A completed attempt on `chain(d, a)` is resumed under another selection
/// at every ceiling from the work it carries up to the work the whole move
/// needs, so a stop falls after every charge of the move: in its
/// reservations, in the runs it builds and in the rounds that follow. Each
/// stopped attempt decides nothing. Resumed under a ceiling that does not
/// stop it, it reports the answer and the interpretation of a fresh attempt
/// and ends in the state of a move that was never interrupted. That defeats
/// a move that changes the support of a row before it has paid for the runs
/// it builds: resumed, such a move applies the same batch a second time.
#[test]
fn a_change_of_scopes_that_stops_at_its_ceiling_loses_nothing() {
    let (laws, stated) = (chosen(&RULES, 0b11), chosen(&FACTS, 0b11_1111));
    let (theory, queries) = generated(&laws, &stated, &CHAINS);
    let request = |selection: usize| asked(queries[BACK], SELECTIONS[selection], WIDE.steps);
    for (from, to) in [(0, 2), (2, 0), (0, 1), (1, 0)] {
        let fresh = investigate(&theory, &request(to));
        let whole = investigate(&theory, &request(from));
        let carried = whole.attempt.unwrap().work.steps;
        let held = whole.continuation.unwrap();
        let moved = resumed(&theory, &request(to), held.try_clone().unwrap());
        assert_eq!(moved.evaluation, Evaluation::Completed);
        let ends = moved.continuation.as_ref().map(|held| &held.state);
        for steps in carried..moved.attempt.unwrap().work.steps {
            let stopped = resumed(
                &theory,
                &capped(&request(to), steps),
                held.try_clone().unwrap(),
            );
            let ended = matches!(
                stopped.evaluation,
                Evaluation::Stopped(Stop::BudgetExhausted(_))
            );
            assert!(ended, "a ceiling of {steps} steps did not stop the move");
            assert_eq!(stopped.information, Information::Undetermined);
            let report = resumed(&theory, &request(to), stopped.continuation.unwrap());
            assert_eq!(report.evaluation, Evaluation::Completed);
            assert_eq!(report.information, fresh.information);
            assert_eq!(report.countermodel, fresh.countermodel);
            assert_eq!(report.continuation.as_ref().map(|held| &held.state), ends);
        }
    }
}
