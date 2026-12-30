// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! What the evidence of a chase is bound to, and its replay from the
//! admitted inputs.

use alloc::vec::Vec;

use entailkit_evidence::Spend;

use super::super::super::fault;
use super::super::budget::{open, scopes};
use super::super::recursion::resumed;
use super::super::{WIDE, asked, engine, investigate, prepared, refused};
use super::criteria::{JOINT, MUTUAL};
use super::resume::{FACTS, RULES, halfway, survey};
use super::summary::COPIED;
use super::superweak::DIAGONAL;
use super::{Text, closure, ledger, relation, stated};
use crate::{
    Body, Cancellation, Cause, Chase, ChaseFault, Criterion, Evidence, Kind, Mismatch,
    PreparedTheory, QueryRef, Sign, TheoryError, Uncertain, Value,
};
use entailkit_kernel::{Refusal, check_termination};

/// A theory with a scope that states nothing, and two questions. The
/// relations named last, all of one operand, are declared never derived.
fn build(rules: &[&str], facts: &[&str], never: &[&str]) -> (PreparedTheory, [QueryRef; 2]) {
    let text = &mut Text::new();
    text.order.draft.scope("audit").unwrap();
    for rule in rules {
        text.rule(rule);
    }
    for fact in facts {
        text.fact(fact);
    }
    for name in never {
        let (symbol, _) = text.relation(name, 1);
        text.order.draft.never_derive(symbol).unwrap();
    }
    let queries = [text.query("e a"), text.query("e b")];
    (prepared(&text.order), queries)
}

fn chase(evidence: &mut Evidence) -> &mut Chase {
    match &mut evidence.body {
        Body::Chase(chase) => chase,
        _ => panic!("expected the evidence of a chase"),
    }
}

/// The evidence of a whole chase over the survey.
fn stated_evidence(theory: &PreparedTheory, query: QueryRef) -> Evidence {
    investigate(theory, &survey(query)).closure.unwrap()
}

/// INVARIANT: evidence and its certificate hold for one program. A rule
/// changed, a rule added and a never-derive declaration added or removed
/// each make another program. The snapshot refuses the evidence, and with
/// the snapshot of the other theory written into it the certificate refuses
/// it by the program. A check that trusted the snapshot of the envelope
/// would read rows and rules that the evidence is not about.
///
/// A claim added leaves the program as it is. The certificate then refuses
/// the evidence by the source it names. A certificate that named its rules
/// alone would pass to the other claims.
#[test]
fn evidence_does_not_pass_to_another_program_or_other_claims() {
    let changed = [RULES[0], RULES[1], RULES[2], "t x y > f y y"];
    let added = [&RULES[..], &["f x y > g x"]].concat();
    let more = [&FACTS[..], &["d b"]].concat();
    let base = build(&RULES, &FACTS, &[]);
    let others = [
        build(&changed, &FACTS, &[]),
        build(&added, &FACTS, &[]),
        build(&RULES, &FACTS, &["c"]),
        build(&RULES, &more, &[]),
    ];
    for other in &others {
        for ((from, asks), (to, questions)) in [(&base, other), (other, &base)] {
            let (expected, found) = (to.snapshot(), from.snapshot());
            assert_ne!(expected, found);
            let mut evidence = stated_evidence(from, asks[0]);
            let request = survey(questions[0]);
            let told = refused(to, &request, &evidence);
            assert_eq!(told, Mismatch::Snapshot { expected, found });

            evidence.snapshot = to.snapshot();
            let own = &chase(&mut stated_evidence(to, questions[0]))
                .certificate
                .clone();
            let certificate = chase(&mut evidence).certificate.clone();
            let fault = if to.program() == from.program() {
                let (expected, found) = (own.source, certificate.source);
                Uncertain::Source { expected, found }
            } else {
                let (expected, found) = (own.program, certificate.program);
                Uncertain::Program { expected, found }
            };
            assert_eq!(refused(to, &request, &evidence), fault.into());
            let scope = to.scope("survey").unwrap();
            let alone = check_termination(to, &[scope], &certificate, &mut ledger());
            assert_eq!(alone, Err(Refusal::Mismatch(fault.into())));
        }
    }
    let programs = others.iter().map(|(theory, _)| theory.program());
    let same: Vec<bool> = programs.map(|found| found == base.0.program()).collect();
    assert_eq!(same, [false, false, false, true]);
}

/// INVARIANT: evidence holds for the scopes and the question it was made
/// for. The audit states nothing, so the rows are the same with it and
/// without it, and the rows settle the second question too. A check that
/// only compared the rows with the claims would accept both.
#[test]
fn evidence_does_not_pass_to_another_selection_or_question() {
    let (theory, queries) = build(&RULES, &FACTS, &[]);
    let narrow = survey(queries[0]);
    let wide = asked(queries[0], &["survey", "audit"], WIDE.steps);
    let closed = |request| investigate(&theory, request).closure.unwrap();
    let (mut short, mut long) = (closed(&narrow), closed(&wide));
    assert_eq!(chase(&mut short).tables, chase(&mut long).tables);
    let source = |evidence: &mut Evidence| chase(evidence).certificate.source;
    let (ours, theirs) = (source(&mut short), source(&mut long));
    for (request, evidence, expected, found) in [
        (&narrow, &long, ours, theirs),
        (&wide, &short, theirs, ours),
    ] {
        let fault = Uncertain::Source { expected, found };
        assert_eq!(refused(&theory, request, evidence), fault.into());
    }

    let digest = |query| {
        let goal = theory.query(query).unwrap().goal;
        theory.terms().digest(goal).unwrap()
    };
    let (expected, found) = (Some(digest(queries[1])), Some(digest(queries[0])));
    let fault = ChaseFault::Question { expected, found };
    let other = survey(queries[1]);
    assert_eq!(refused(&theory, &other, &short), fault.into());
    // A chase that is asked nothing answers no question.
    chase(&mut short).question = None;
    let found = None;
    let fault = ChaseFault::Question { expected, found };
    assert_eq!(refused(&theory, &other, &short), fault.into());
}

/// INVARIANT: evidence replays from the admitted inputs, under each of the
/// five criteria and when it comes from a resumed attempt, whose evidence
/// is that of an uninterrupted one. The replay takes steps of the checker
/// alone. A verification that chased the theory again, or that looked for
/// the certificate again, would take steps of reading and of search.
#[test]
fn stored_evidence_replays_without_a_search() {
    let cases: [(&[&str], &[&str], Criterion); 5] = [
        (&RULES, &FACTS, Criterion::WeakAcyclicity),
        (&JOINT, &["p a", "p b"], Criterion::JointAcyclicity),
        (
            &MUTUAL,
            &["p a", "p b"],
            Criterion::RestrictedJointAcyclicity,
        ),
        (&DIAGONAL, &["p a", "p b"], Criterion::SuperWeakAcyclicity),
        (
            &COPIED,
            &["p a", "p b"],
            Criterion::ModelSummarizingAcyclicity,
        ),
    ];
    for (rules, facts, criterion) in cases {
        let (theory, queries) = stated(rules, facts, &["p a"]);
        let request = survey(queries[0]);
        let report = investigate(&theory, &request);
        assert_eq!(closure(&report).certificate.criterion(), criterion);
        let continued = resumed(&theory, &request, halfway(&theory, &request));
        assert_eq!(continued.closure, report.closure);
        assert_eq!(continued.identities, report.identities);

        for evidence in [report.closure.unwrap(), continued.closure.unwrap()] {
            let judgment = engine().verify(&theory, &request, &evidence).unwrap();
            let settled = (judgment.supported(), judgment.opposed());
            assert!(settled.0.is_some() && settled.1.is_some());
            let engine = engine();
            let investigation = open(&engine, &theory, &request);
            let before = investigation.statement().balance.spent;
            let never = Cancellation::new();
            let again = investigation.verify(&evidence, &scopes(&["survey"]), 1 << 16, &never);
            assert_eq!(again, Ok(judgment));
            let after = investigation.statement().balance.spent;
            assert!(after.checking > before.checking);
            let searched = |spend: Spend| (spend.reading, spend.search, spend.evidence);
            assert_eq!(searched(after), searched(before));
        }
    }
}

/// INVARIANT: a chase adds no row of a relation that is declared never
/// derived. The rows of that relation are its claims, each in pass zero and
/// with no witness, also where the relation feeds the rule that creates
/// one. A rule that would write a witness into the relation, as one atom of
/// a conjunction, is refused at admission.
#[test]
fn a_chase_adds_no_row_of_a_never_derived_relation() {
    let rules = ["q x > r x y, e y", "r x y > e x"];
    let (theory, queries) = build(&rules, &["q a", "q b", "-q k"], &["q"]);
    let report = investigate(&theory, &survey(queries[0]));
    let chase = closure(&report);
    assert_eq!(chase.witnesses.len(), 2);
    let declared = relation(&theory, "q");
    let mut counted = Vec::new();
    for table in &chase.tables {
        if table.relation == declared {
            let claimed = |value: &Value| matches!(value, Value::Constant(_));
            let mut rows = table.rows.iter();
            assert!(rows.all(|row| row.pass == 0 && row.values.iter().all(claimed)));
            counted.push((table.sign, table.rows.len()));
        }
    }
    counted.sort_unstable();
    let mut expected = [(Sign::Positive, 2), (Sign::Negative, 1)];
    expected.sort_unstable();
    assert_eq!(counted, expected);

    let mut text = Text::new();
    text.rule("e x > r x y, q y");
    let (symbol, _) = text.relation("q", 1);
    text.order.draft.never_derive(symbol).unwrap();
    let relation = "q".into();
    let cause = Cause::Theory(TheoryError::ForbiddenHead { relation });
    let expected = fault(Kind::Refused, "rules[0].head[1]", cause);
    assert_eq!(text.order.refused(), [expected]);
}
