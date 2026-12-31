// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Super-weak acyclicity: what it certifies, the check of its certificates
//! and a chase that runs under one.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use entailkit_chase::certify;
use entailkit_evidence::source_identity;

use super::criteria::{chased, constant, criterion, row};
use super::reference::{Named, Rows};
use super::{certified, ledger, proposal, stated, terminating};
use crate::{Argument, Criterion, HeadPlace, Refusals, Trace, Uncertain};

/// A witness and its member stand in `r` both ways round, and a member of
/// itself is needed for the first rule to fire again. No row with a witness
/// is one, because a witness is not the value it is created for. The atom of
/// `s` keeps the head of a second firing from holding already.
pub(super) const DIAGONAL: [&str; 2] = ["p x > r x y, r y x, s x y", "r x x > p x"];

/// INVARIANT: the criterion covers rules that no other covers, because it
/// compares whole atoms. The value may pass more rules behind the literal
/// that no witness meets. A rule that copies the row before that literal
/// hides which operands were equal, and the next criterion covers the rules.
/// With a row that holds the witness twice the chase does not
/// end, so an analysis that skipped the literal for its shape would certify
/// an endless one.
#[test]
fn a_repeated_operand_parts_a_witness_from_its_member() {
    let held = Some(Criterion::SuperWeakAcyclicity);
    let cases: [(&[&str], _); 5] = [
        (&DIAGONAL, held),
        (
            &[DIAGONAL[0], "r x x > d x", "d x > e x", "e x > p x"],
            held,
        ),
        (
            &[DIAGONAL[0], "r x y > e x y", "e x x > p x"],
            Some(Criterion::ModelSummarizingAcyclicity),
        ),
        (&["p x > r x y, r y x, s x y, r y y", DIAGONAL[1]], None),
        (&[DIAGONAL[0], "r x y > p x"], None),
    ];
    for (rules, expected) in cases {
        assert_eq!(criterion(rules), expected, "{rules:?}");
    }
}

/// INVARIANT: a chase under the criterion ends with the rows that follow by
/// hand, one witness for each member and none for a witness.
#[test]
fn a_chase_over_a_diagonal_has_the_rows_written_by_hand() {
    let (a, b) = (constant("a"), constant("b"));
    let (criterion, rows) = chased(&DIAGONAL, &["p a", "r b b"]);
    assert_eq!(criterion, Criterion::SuperWeakAcyclicity);
    let of = |value: &Named| Named::Witness(0, 0, [value.clone()].into());
    let expected = [
        (row("p", &[&a]), 0),
        (row("p", &[&b]), 0),
        (row("r", &[&b, &b]), 0),
        (row("r", &[&a, &of(&a)]), 1),
        (row("r", &[&of(&a), &a]), 1),
        (row("s", &[&a, &of(&a)]), 1),
        (row("r", &[&b, &of(&b)]), 1),
        (row("r", &[&of(&b), &b]), 1),
        (row("s", &[&b, &of(&b)]), 1),
    ];
    assert_eq!(rows, Rows::from(expected));
}

/// Every word of three of some letters that holds one of them.
fn words(letters: [&'static str; 4], needed: &str) -> Vec<[&'static str; 3]> {
    let mut words = Vec::new();
    for first in letters {
        for second in letters {
            for third in letters {
                let word = [first, second, third];
                if word.contains(&needed) {
                    words.push(word);
                }
            }
        }
    }
    words
}

/// Whether some row of the head can give a witness to `u` in the body, by
/// writing out the rows. A member is one of three constants, and one of them
/// is in no rule.
fn carried(head: [&str; 3], body: [&str; 3]) -> bool {
    ["a", "b", "c"].into_iter().any(|member| {
        let row = head.map(|operand| match operand {
            "x" => String::from(member),
            "a" => String::from("a"),
            witness => format!("{witness}({member})"),
        });
        let mut values: [Option<&str>; 2] = [None, None];
        let fits = body
            .iter()
            .zip(&row)
            .all(|(operand, value)| match *operand {
                "u" => *values[0].get_or_insert(value) == value,
                "v" => *values[1].get_or_insert(value) == value,
                constant => constant == value,
            });
        fits && values[0].is_some_and(|value| value.contains('('))
    })
}

/// INVARIANT: the search and the check agree with the rows written out, for
/// every head atom over a member, two witnesses and a constant and every
/// literal over two variables and two constants. The check reads a
/// certificate written by hand that follows no witness out of its rule, so it
/// must refuse exactly those where one gets out. An occurs check, a clash of
/// constants or a chain of equal operands that either side left out would
/// differ on some pair.
#[test]
fn atoms_meet_exactly_where_a_row_is_an_instance_of_both() {
    let mut found = [0, 0];
    for head in words(["x", "y", "z", "a"], "y") {
        for body in words(["u", "v", "a", "b"], "u") {
            let rules = [
                format!("p x > s x y z, r {}", head.join(" ")),
                format!("r {} > p u", body.join(" ")),
            ];
            let rules = rules.each_ref().map(String::as_str);
            let carried = carried(head, body);
            found[usize::from(carried)] += 1;
            let (theory, _) = stated(&rules, &[], &[]);
            let certificate = certify(&theory, &[], &mut Refusals::default(), &mut ledger());
            assert_eq!(certificate.is_err(), carried, "{rules:?}");

            let traces = [("y", 0), ("z", 1)].map(|(name, variable)| {
                let slots = (0..).zip(head);
                let slots = slots.filter(|(_, operand)| *operand == name);
                let places = slots.map(|(slot, _)| (1, slot));
                let places = places.chain([(0, variable + 1)]);
                let places = places.map(|(atom, slot)| HeadPlace {
                    rule: 0,
                    atom,
                    slot,
                });
                Trace {
                    rule: 0,
                    variable,
                    places: places.collect(),
                    rank: 0,
                }
            });
            let certificate = proposal(&theory, Argument::SuperWeak(traces.into()));
            let checked = terminating(&theory, &certificate);
            assert_eq!(checked.is_err(), carried, "{rules:?}");
        }
    }
    assert!(found[0] > 100 && found[1] > 100, "{found:?}");
}

/// INVARIANT: the kernel rereads every obligation of a trace from the rules.
/// Each case changes one part of a certificate that is accepted. The witness
/// goes on to `e` and is given a witness of its own there.
#[test]
fn a_forged_trace_is_refused() {
    let rules = [DIAGONAL[0], DIAGONAL[1], "s x y > e y", "e x > t x y"];
    let (theory, certificate) = certified(&rules);
    assert_eq!(certificate.criterion(), Criterion::SuperWeakAcyclicity);
    let forged = |change: &dyn Fn(&mut Vec<Trace>)| {
        let Argument::SuperWeak(traces) = &certificate.argument else {
            panic!("expected traces");
        };
        let mut traces = traces.to_vec();
        change(&mut traces);
        let mut forged = certificate.clone();
        forged.argument = Argument::SuperWeak(traces.into());
        assert_ne!(forged, certificate);
        terminating(&theory, &forged).unwrap_err()
    };
    let places = |change: &dyn Fn(&mut Vec<HeadPlace>)| {
        forged(&|traces| {
            let mut places = traces[0].places.to_vec();
            change(&mut places);
            traces[0].places = places.into();
        })
    };
    let without = |rule| places(&|places| places.retain(|place| place.rule != rule));
    assert_eq!(without(0), Uncertain::Escape { entry: 0, rule: 0 });
    assert_eq!(without(2), Uncertain::Escape { entry: 0, rule: 2 });
    let repeated = Uncertain::Reach { entry: 0 };
    assert_eq!(places(&|places| places.push(places[0])), repeated);
    for (rule, atom, slot) in [(9, 0, 0), (0, 9, 0), (0, 0, 9)] {
        let unknown = HeadPlace { rule, atom, slot };
        assert_eq!(places(&|places| places.push(unknown)), repeated);
    }
    let level = forged(&|traces| traces[1].rank = traces[0].rank);
    assert_eq!(level, Uncertain::Precedence { entry: 0, rule: 3 });
    let missing = forged(&|traces| traces.truncate(1));
    let (rule, variable) = (3, 0);
    assert_eq!(missing, Uncertain::Unreached { rule, variable });
    let twin = forged(&|traces| traces.push(traces[0].clone()));
    assert_eq!(twin, Uncertain::Reach { entry: 2 });
}

/// INVARIANT: a certificate does not pass to rules that were changed. One
/// more atom in the first head makes the chase endless. The certificate is
/// refused for the program it names, and also when it is made to name the
/// changed one.
#[test]
fn a_trace_of_the_rules_before_a_change_is_refused() {
    let (_, mut certificate) = certified(&DIAGONAL);
    let rules = ["p x > r x y, r y x, s x y, r y y", DIAGONAL[1]];
    let (theory, _) = stated(&rules, &[], &[]);
    let refused = terminating(&theory, &certificate);
    assert!(matches!(refused, Err(Uncertain::Program { .. })));
    certificate.program = theory.program();
    certificate.source = source_identity(&theory, []).unwrap();
    let refused = terminating(&theory, &certificate);
    assert!(matches!(refused, Err(Uncertain::Escape { rule: 0, .. })));
}
