// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The chase against a reference that enumerates.
//!
//! The reference reads each rule from its text and tries every assignment
//! of every value to its variables. It follows the same schedule and shares
//! no join, no order and no numbering with the engine. A witness is named by
//! its rule and the value of its frontier, so the rows of both compare with
//! no renaming.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::{ask, closure, stated};
use crate::{Chase, Evaluation, Information, PreparedTheory, Term, Unsupported, Value};

/// A value by its structure.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Named {
    Constant(String),
    Witness(u32, Vec<Self>),
}

/// The rows by relation and values, each with its pass.
type Rows = BTreeMap<(String, Vec<Named>), u32>;

/// An atom: its relation and its operands.
type Atom<'a> = (&'a str, Vec<&'a str>);

fn atoms(text: &str) -> Vec<Atom<'_>> {
    let read = |atom| {
        let mut words = str::split_whitespace(atom);
        (words.next().unwrap(), words.collect())
    };
    text.split(',').map(read).collect()
}

/// Whether every atom is a row under an assignment of `x`, `y` and `z`.
fn hold(rows: &Rows, atoms: &[Atom<'_>], values: &BTreeMap<&str, &Named>) -> bool {
    atoms
        .iter()
        .all(|atom| rows.contains_key(&under(atom, values)))
}

fn under((relation, operands): &Atom<'_>, values: &BTreeMap<&str, &Named>) -> (String, Vec<Named>) {
    let value = |operand: &&str| values[operand].clone();
    ((*relation).into(), operands.iter().map(value).collect())
}

/// Runs the schedule on a program of rules over `x` and `y`, with `z` the
/// existential variable.
fn reference(rules: &[String], facts: &[&str]) -> Rows {
    let mut rows = Rows::new();
    for fact in facts {
        let [(relation, operands)] = &atoms(fact)[..] else {
            panic!("a fact is one atom");
        };
        let values = operands.iter().map(|&name| Named::Constant(name.into()));
        rows.insert(((*relation).into(), values.collect()), 0);
    }
    for pass in 0..32 {
        while apply(rules, &mut rows, pass, false) {}
        if !apply(rules, &mut rows, pass, true) {
            return rows;
        }
    }
    panic!("a certified chase ends");
}

/// Adds the heads of every definite rule whose body holds, or those of
/// every active trigger as the next pass. Returns whether it added a row.
fn apply(rules: &[String], rows: &mut Rows, pass: u32, existential: bool) -> bool {
    let values: BTreeSet<Named> = rows.keys().flat_map(|(_, row)| row.clone()).collect();
    let mut added = Rows::new();
    for (number, rule) in (0..).zip(rules) {
        let (body, head) = rule.split_once('>').unwrap();
        let (body, head) = (atoms(body), atoms(head));
        let used = |name: &str| head.iter().any(|(_, operands)| operands.contains(&name));
        if used("z") != existential {
            continue;
        }
        for x in &values {
            for y in &values {
                let mut assigned = BTreeMap::from([("x", x), ("y", y)]);
                if !hold(rows, &body, &assigned) {
                    continue;
                }
                let filled = |z| {
                    let mut assigned = assigned.clone();
                    assigned.insert("z", z);
                    hold(rows, &head, &assigned)
                };
                if existential && values.iter().any(filled) {
                    continue;
                }
                let shared = ["x", "y"].into_iter().filter(|name| used(name));
                let shared = shared.map(|name| assigned[name].clone()).collect();
                let witness = Named::Witness(number, shared);
                assigned.insert("z", &witness);
                for atom in &head {
                    added.insert(under(atom, &assigned), pass + u32::from(existential));
                }
            }
        }
    }
    let before = rows.len();
    for (row, pass) in added {
        rows.entry(row).or_insert(pass);
    }
    rows.len() > before
}

/// The rows of a chase with each value by its structure.
fn structural(theory: &PreparedTheory, chase: &Chase) -> Rows {
    let mut witnesses: Vec<Named> = Vec::new();
    let named = |witnesses: &[Named], value: &Value| match *value {
        Value::Constant(term) => match theory.terms().term(term).unwrap() {
            Term::Const(symbol) => {
                Named::Constant(theory.terms().symbol_name(*symbol).unwrap().into())
            }
            other => panic!("value {other:?} is no constant"),
        },
        Value::Witness(place) => witnesses[usize::try_from(place).unwrap()].clone(),
    };
    for witness in &chase.witnesses {
        let frontier = witness.frontier.iter();
        let frontier = frontier.map(|value| named(&witnesses, value)).collect();
        assert_eq!(witness.variable, 0);
        witnesses.push(Named::Witness(witness.rule, frontier));
    }
    let mut rows = Rows::new();
    for table in &chase.tables {
        let relation = theory.terms().symbol_name(table.relation).unwrap();
        for row in &table.rows {
            let values = row.values.iter().map(|value| named(&witnesses, value));
            let key = (relation.into(), values.collect());
            assert_eq!(rows.insert(key, row.pass), None);
        }
    }
    rows
}

/// Every choice of one or two of some atoms, in order.
fn choices(atoms: &[&str]) -> Vec<String> {
    let mut found: Vec<String> = atoms.iter().map(|&atom| atom.into()).collect();
    for (at, first) in atoms.iter().enumerate() {
        let rest = atoms.iter().skip(at + 1);
        found.extend(rest.map(|second| format!("{first}, {second}")));
    }
    found
}

/// Every rule of the space: a body of one or two atoms over `x` and `y`, up
/// to the names of the two, and a head of one or two atoms that use `z`
/// somewhere, or of one atom that does not.
fn space() -> (Vec<String>, Vec<String>) {
    let bodies = [
        "p x",
        "q x",
        "r x y",
        "r x x",
        "p x, q x",
        "p x, r x y",
        "p x, r y x",
        "q y, r x y",
        "r x y, r y x",
        "p x, q y",
    ];
    let mut definite = Vec::new();
    let mut existential = Vec::new();
    for body in bodies {
        let both = body.contains('y');
        let mut known = vec!["p x", "q x", "r x x"];
        let mut open = vec!["p z", "q z", "r x z", "r z x", "r z z"];
        if both {
            known.extend(["p y", "q y", "r y x", "r x y", "r y y"]);
            open.extend(["r y z", "r z y"]);
        }
        for head in &known {
            definite.push(format!("{body} > {head}"));
        }
        for head in choices(&[open, known].concat()) {
            if head.contains('z') {
                existential.push(format!("{body} > {head}"));
            }
        }
    }
    (definite, existential)
}

/// INVARIANT: for every certified program of the slice the chase has exactly
/// the rows of the reference, each in the pass of the reference, and answers
/// a question by them.
///
/// The space is every program of one existential rule and one other rule of
/// [`space`], over two constants and every set of facts about them. The
/// slice takes programs and sets of facts together at one stride, which is
/// coprime to both counts, so it is the same in every run.
#[test]
fn a_chase_has_the_rows_of_the_enumerating_reference() {
    const CASES: usize = 2500;
    const STRIDE: usize = 7919;
    let atoms = [
        "p a", "p b", "q a", "q b", "r a a", "r a b", "r b a", "r b b",
    ];
    let (definite, existential) = space();
    let others = [definite, existential.clone()].concat();
    let programs = existential.len() * others.len();
    let (mut certified, mut late, mut widest) = (0, 0, 0);
    for case in 0..CASES {
        let program = case * STRIDE % programs;
        let rules = [
            existential[program % existential.len()].clone(),
            others[program / existential.len()].clone(),
        ];
        if rules[0] == rules[1] {
            continue;
        }
        let set = 1 + case * STRIDE % 255;
        let held = |at: &usize| set >> at & 1 == 1;
        let facts: Vec<&str> = (0..8).filter(held).map(|at| atoms[at]).collect();
        let texts: Vec<&str> = rules.iter().map(|rule| &**rule).collect();
        let (theory, queries) = stated(&texts, &facts, &["p a"]);
        let report = ask(&theory, queries[0]);
        if matches!(
            report.evaluation,
            Evaluation::Unsupported(Unsupported::Uncertified { .. })
        ) {
            continue;
        }
        let expected = reference(&rules, &facts);
        let found = structural(&theory, closure(&report));
        assert_eq!(found, expected, "{rules:?} over {facts:?}");
        let asked = ("p".into(), [Named::Constant("a".into())].into());
        let supported = report.information == Information::Supported;
        assert_eq!(supported, expected.contains_key(&asked));
        certified += 1;
        late += usize::from(expected.values().any(|&pass| pass > 1));
        widest = widest.max(closure(&report).witnesses.len());
    }
    assert!(
        certified > 400 && late > 10 && widest > 3,
        "{certified} {late} {widest}"
    );
}
