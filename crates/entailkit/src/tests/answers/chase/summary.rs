// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Model-summarizing acyclicity: what it certifies, the check of its
//! certificates and a chase that runs under one.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use entailkit_evidence::source_identity;

use super::criteria::{chased, constant, criterion, row};
use super::reference::{Named, Rows};
use super::{WIDE, asked, certified, investigate, proposal, stated, terminating};
use crate::{
    Argument, Criterion, Evaluation, Quantity, Stop, Summarized, SummaryTable, SummaryValue,
    Uncertain,
};

/// The diagonal rules with a rule between that copies each row. What the
/// first head states of equal operands reaches the last body in the rows and
/// not in the atoms.
pub(super) const COPIED: [&str; 3] = ["p x > r x y, r y x, s x y", "r x y > e x y", "e x x > p x"];

/// INVARIANT: the criterion covers rules that no other covers, and none that
/// feed a witness back to its own rule. The literal `q a` holds in the
/// critical instance whatever the claims are. An evaluation from fewer rows
/// would never apply the rule that reads it and would certify a chase that
/// does not end over `p b, q a`.
#[test]
fn a_summary_covers_what_copied_rows_keep_apart() {
    let held = Some(Criterion::ModelSummarizingAcyclicity);
    let cases: [(&[&str], _); 5] = [
        (&COPIED, held),
        (&[COPIED[0], COPIED[1], "e x x > d x", "d x > p x"], held),
        (&[COPIED[0], COPIED[1], "e x y > p x"], None),
        (
            &["p x > r x y, r y x, s x y, r y y", COPIED[1], COPIED[2]],
            None,
        ),
        (&["p x > r x y", "r x y, q a > p y"], None),
    ];
    for (rules, expected) in cases {
        assert_eq!(criterion(rules), expected, "{rules:?}");
    }
}

/// INVARIANT: a chase under the criterion ends with the rows that follow by
/// hand.
#[test]
fn a_chase_over_copied_rows_has_the_rows_written_by_hand() {
    let (a, b) = (constant("a"), constant("b"));
    let (criterion, rows) = chased(&COPIED, &["p a", "e b b"]);
    assert_eq!(criterion, Criterion::ModelSummarizingAcyclicity);
    let mut expected = Rows::from([
        (row("p", &[&a]), 0),
        (row("p", &[&b]), 0),
        (row("e", &[&b, &b]), 0),
    ]);
    for member in [&a, &b] {
        let made = Named::Witness(0, 0, [member.clone()].into());
        for relation in ["r", "e"] {
            expected.insert(row(relation, &[member, &made]), 1);
            expected.insert(row(relation, &[&made, member]), 1);
        }
        expected.insert(row("s", &[member, &made]), 1);
    }
    assert_eq!(rows, expected);
}

type Parts = (
    Vec<Summarized>,
    Vec<(SummaryTable, Vec<Box<[SummaryValue]>>)>,
);

/// INVARIANT: the kernel rereads every obligation of a summary from the
/// rules. Each case changes one part of a certificate that is accepted. The
/// witness is given a witness of its own by the last rule.
#[test]
fn a_forged_summary_is_refused() {
    let rules = [COPIED[0], COPIED[1], COPIED[2], "s x y > t y z"];
    let (theory, certificate) = certified(&rules);
    let Argument::Summary { witnesses, tables } = &certificate.argument else {
        panic!("expected a summary");
    };
    // The witnesses are listed in the order of the rules' identities.
    let place = |rule| witnesses.iter().position(|held| held.rule == rule);
    let (made, next) = (place(0).unwrap(), place(3).unwrap());
    let entry = u32::try_from(made).unwrap();
    let forged = |change: &dyn Fn(&mut Parts)| {
        let listed = tables
            .iter()
            .map(|table| (table.clone(), table.rows.to_vec()));
        let mut parts = (witnesses.to_vec(), listed.collect());
        change(&mut parts);
        let tables = parts.1.into_iter().map(|(table, rows)| SummaryTable {
            rows: rows.into(),
            ..table
        });
        let mut forged = certificate.clone();
        forged.argument = Argument::Summary {
            witnesses: parts.0.into(),
            tables: tables.collect(),
        };
        assert_ne!(forged, certificate);
        terminating(&theory, &forged).unwrap_err()
    };
    let named = |table: &SummaryTable| {
        let name = theory.terms().symbol_name(table.relation).unwrap();
        String::from(name)
    };
    let table = |name: &str| {
        tables
            .iter()
            .position(|table| named(table) == name)
            .unwrap()
    };
    // The rule that creates a row, and the rule that copies one.
    for (name, rule) in [("r", 0), ("e", 1)] {
        let table = table(name);
        for row in 0..tables[table].rows.len() {
            let fault = forged(&|(_, tables)| drop(tables[table].1.remove(row)));
            assert_eq!(fault, Uncertain::Escape { entry, rule }, "{name}");
        }
    }
    let level = forged(&|(witnesses, _)| witnesses[next].rank = witnesses[made].rank);
    assert_eq!(level, Uncertain::Precedence { entry, rule: 3 });
    let missing = forged(&|(witnesses, _)| witnesses.truncate(1));
    assert!(matches!(missing, Uncertain::Unreached { variable: 0, .. }));
    let twin = forged(&|(witnesses, _)| witnesses.push(witnesses[0]));
    assert_eq!(twin, Uncertain::Reach { entry: 2 });
    let unknown = forged(&|(witnesses, _)| witnesses[1].variable = 1);
    assert_eq!(unknown, Uncertain::Reach { entry: 1 });

    let row = u32::try_from(tables[0].rows.len()).unwrap();
    let fault = Uncertain::Row { table: 0, row };
    let other = SummaryValue::Other;
    let added: [Box<[SummaryValue]>; 4] = [
        tables[0].rows[0].clone(),
        [other, other].into(),
        [SummaryValue::Witness(entry)].into(),
        [other, SummaryValue::Witness(2)].into(),
    ];
    for row in added {
        let found = forged(&|(_, tables)| tables[0].1.push(row.clone()));
        assert_eq!(found, fault, "{row:?}");
    }
}

/// INVARIANT: the kernel supplies the critical rows itself. The summary is
/// closed under the rules for claims without `q a` and leaves out the row
/// that the second rule gives with it. A check of the listed rows alone would
/// accept it, and the chase of `p b, q a` does not end.
#[test]
fn a_summary_from_a_sparse_instance_is_refused() {
    let (theory, _) = stated(&["p x > r x y", "r x y, q a > p y"], &[], &[]);
    let read = &theory.rules()[1].body;
    let constant = theory.arguments(read[1].term).unwrap()[0];
    let value = SummaryValue::Constant(constant);
    let rows = [Box::from([value, SummaryValue::Witness(0)])];
    let (rule, variable, rank) = (0, 0, 0);
    let argument = Argument::Summary {
        witnesses: [Summarized {
            rule,
            variable,
            rank,
        }]
        .into(),
        tables: [SummaryTable {
            sign: read[0].sign,
            relation: read[0].relation,
            rows: rows.into(),
        }]
        .into(),
    };
    let refused = terminating(&theory, &proposal(&theory, argument));
    assert_eq!(refused, Err(Uncertain::Escape { entry: 0, rule: 1 }));
}

/// INVARIANT: a summary does not pass to rules that were changed, also when
/// it is made to name them. The new rule makes the chase endless.
#[test]
fn a_summary_of_the_rules_before_a_change_is_refused() {
    let (_, mut certificate) = certified(&COPIED);
    let rules = [COPIED[0], COPIED[1], "e x y > p x"];
    let (theory, _) = stated(&rules, &[], &[]);
    let refused = terminating(&theory, &certificate);
    assert!(matches!(refused, Err(Uncertain::Program { .. })));
    certificate.program = theory.program();
    certificate.source = source_identity(&theory, []).unwrap();
    assert!(terminating(&theory, &certificate).is_err());
}

/// BOUNDARY: the number of critical rows is reserved before the first is
/// made. The relation has twelve operands and the rules nine constants, so the
/// rows would fill any host. The stop is one of the budget and not a refusal
/// of the rules.
#[test]
fn a_critical_instance_above_the_ceiling_is_not_begun() {
    let wide = "k a b c d f g h i j x x x > p x";
    let rules = [COPIED[0], COPIED[1], COPIED[2], wide];
    let (theory, queries) = stated(&rules, &["p a"], &["p b"]);
    let report = investigate(&theory, &asked(queries[0], &["survey"], WIDE.steps));
    assert!(
        matches!(
            report.evaluation,
            Evaluation::Stopped(Stop::BudgetExhausted(_))
        ),
        "{:?}",
        report.evaluation
    );
}

/// INVARIANT: the critical rows of a summary are no evidence. Six constants
/// give the relation of two operands 36 such rows, more than the evidence
/// has entries. A search that counted them would stop under a ceiling that
/// the evidence of the chase fits.
#[test]
fn critical_rows_count_toward_no_ceiling_on_the_evidence() {
    let wide = " > k a b c d f g";
    let rules = [COPIED[0], COPIED[1], COPIED[2], wide];
    let (theory, queries) = stated(&rules, &["p a"], &["p b"]);
    let report = investigate(&theory, &asked(queries[0], &["survey"], WIDE.steps));
    assert_eq!(report.evaluation, Evaluation::Completed);
    let peak = report.attempt.unwrap().peak.of(Quantity::ProofBytes);
    assert_eq!(peak, report.closure.unwrap().bytes());
}
