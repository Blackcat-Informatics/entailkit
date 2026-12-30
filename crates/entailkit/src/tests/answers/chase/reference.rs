// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The chase against a reference that enumerates.
//!
//! The reference reads each rule from its text and tries every assignment
//! of every value to its variables. It follows the same schedule and shares
//! no join, no order and no numbering with the engine. A witness is named by
//! its rule, its variable and the value of its frontier, so the rows of both
//! compare with no renaming. A relation with the negative sign is a relation
//! of another name, which begins with `-`.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::{ask, closure, stated};
use crate::{
    Chase, Criterion, Evaluation, Information, PreparedTheory, Sign, Term, Unsupported, Value,
};

/// A value by its structure.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Named {
    Constant(String),
    /// A rule, the ordinal of its variable and the frontier.
    Witness(u32, u32, Vec<Self>),
}

/// The rows by relation and values, each with its pass.
pub(super) type Rows = BTreeMap<(String, Vec<Named>), u32>;

/// An atom: its relation and its operands.
type Atom<'a> = (&'a str, Vec<&'a str>);

fn atoms(text: &str) -> Vec<Atom<'_>> {
    let read = |atom| {
        let mut words = str::split_whitespace(atom);
        (words.next().unwrap(), words.collect())
    };
    text.split(',').map(read).collect()
}

/// Whether every atom is a row under an assignment of the variables.
fn hold(rows: &Rows, atoms: &[Atom<'_>], values: &BTreeMap<&str, &Named>) -> bool {
    atoms
        .iter()
        .all(|atom| rows.contains_key(&under(atom, values)))
}

fn under((relation, operands): &Atom<'_>, values: &BTreeMap<&str, &Named>) -> (String, Vec<Named>) {
    let value = |&operand: &&str| match values.get(operand) {
        Some(&value) => value.clone(),
        None => Named::Constant(operand.into()),
    };
    ((*relation).into(), operands.iter().map(value).collect())
}

/// Runs the schedule on a program of rules over `x` and `y`, with `z` and
/// `w` the existential variables.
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
        // The variables of each kind in the order the rule uses them.
        let mut universals: Vec<&str> = Vec::new();
        for &name in body.iter().flat_map(|(_, operands)| operands) {
            if ["x", "y"].contains(&name) && !universals.contains(&name) {
                universals.push(name);
            }
        }
        let mut created: Vec<&str> = Vec::new();
        for &name in head.iter().flat_map(|(_, operands)| operands) {
            if ["z", "w"].contains(&name) && !created.contains(&name) {
                created.push(name);
            }
        }
        if created.is_empty() == existential {
            continue;
        }
        for x in &values {
            for y in &values {
                let mut assigned = BTreeMap::from([("x", x), ("y", y)]);
                if !hold(rows, &body, &assigned) {
                    continue;
                }
                if existential && filled(rows, &head, &assigned, &created, &values) {
                    continue;
                }
                let shared = universals.iter().filter(|name| used(name));
                let shared: Vec<Named> = shared.map(|&name| assigned[name].clone()).collect();
                let witness = |(variable, _)| Named::Witness(number, variable, shared.clone());
                let witnesses: Vec<Named> = (0..).zip(&created).map(witness).collect();
                assigned.extend(created.iter().copied().zip(&witnesses));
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

/// Whether some values of the variables that are left make every atom a row.
fn filled<'a>(
    rows: &Rows,
    head: &[Atom<'_>],
    assigned: &BTreeMap<&'a str, &'a Named>,
    created: &[&'a str],
    values: &'a BTreeSet<Named>,
) -> bool {
    let Some((name, rest)) = created.split_first() else {
        return hold(rows, head, assigned);
    };
    let mut assigned = assigned.clone();
    values.iter().any(|value| {
        assigned.insert(name, value);
        filled(rows, head, &assigned, rest, values)
    })
}

/// The rows of a chase with each value by its structure.
pub(super) fn structural(theory: &PreparedTheory, chase: &Chase) -> Rows {
    let mut witnesses: Vec<Named> = Vec::new();
    let named = |witnesses: &[Named], value: &Value| match *value {
        Value::Constant(term) => match theory.terms().term(term).unwrap() {
            Term::Const(symbol) => {
                Named::Constant(theory.terms().symbol_name(*symbol).unwrap().into())
            }
            other => panic!("value {other:?} is no constant"),
        },
        Value::Witness(place) => witnesses[usize::try_from(place).unwrap()].clone(),
        Value::Quoted(_) => panic!("no rule of the reference builds a triple term"),
    };
    for witness in &chase.witnesses {
        let frontier = witness.frontier.iter();
        let frontier = frontier.map(|value| named(&witnesses, value)).collect();
        witnesses.push(Named::Witness(witness.rule, witness.variable, frontier));
    }
    let mut rows = Rows::new();
    for table in &chase.tables {
        let sign = if table.sign == Sign::Negative {
            "-"
        } else {
            ""
        };
        let relation = theory.terms().symbol_name(table.relation).unwrap();
        let relation = format!("{sign}{relation}");
        for row in &table.rows {
            let values = row.values.iter().map(|value| named(&witnesses, value));
            let key = (relation.clone(), values.collect());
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

/// The rules with constants, the negative sign and two existential
/// variables: every definite rule and every existential one, whose head
/// uses `z` and has up to three atoms.
fn wide_space() -> (Vec<String>, Vec<String>) {
    let bodies = [
        "p x",
        "p a",
        "r x a",
        "r x y",
        "-q x",
        "r a x, p x",
        "p x, r x y",
        "r x y, -q y",
    ];
    let mut definite = Vec::new();
    let mut existential = Vec::new();
    for body in bodies {
        let bound = if body.contains('x') { "x" } else { "b" };
        let last = if body.contains('y') { "y" } else { bound };
        for head in [
            "p b", "-q b", "r b b", "p 1", "p 2", "-q 2", "r 2 1", "r 1 a",
        ] {
            let head = head.replace('1', bound).replace('2', last);
            definite.push(format!("{body} > {head}"));
        }
        let open = [
            "p z", "-q z", "r 1 z", "r 2 z", "r z 1", "r z a", "r z z", "r z w", "r w z",
        ];
        let others = ["p w", "-q w", "r 1 w", "r w a", "p 2", "r b 1", "r z z"];
        for (at, first) in open.iter().enumerate() {
            let rest: Vec<&str> = open.iter().skip(at + 1).chain(&others).copied().collect();
            for rest in choices(&rest) {
                let head = format!("{first}, {rest}");
                let head = head.replace('1', bound).replace('2', last);
                existential.push(format!("{body} > {head}"));
            }
        }
    }
    (definite, existential)
}

/// What the certified programs of a slice were.
#[derive(Debug, Default)]
struct Seen {
    /// The programs by criterion.
    criteria: BTreeMap<Criterion, usize>,
    /// Those that added a row after the first pass that fired.
    late: usize,
    /// The greatest number of witnesses.
    widest: usize,
    /// Those that created witnesses of two variables of one rule.
    paired: usize,
}

impl Seen {
    /// Whether each criterion over positions certified more programs than a
    /// number, and some chase went past the first pass that fired.
    fn covers(&self, programs: usize) -> bool {
        let positions = [
            Criterion::WeakAcyclicity,
            Criterion::JointAcyclicity,
            Criterion::RestrictedJointAcyclicity,
        ];
        positions
            .into_iter()
            .all(|held| self.under(held) > programs)
            && self.late > 10
    }

    /// The number of programs that a criterion certified.
    fn under(&self, criterion: Criterion) -> usize {
        self.criteria.get(&criterion).copied().unwrap_or(0)
    }

    /// Compares the chase of a program with the reference, unless no
    /// criterion covers the program.
    fn compare(&mut self, rules: &[String], facts: &[&str]) {
        let texts: Vec<&str> = rules.iter().map(|rule| &**rule).collect();
        let (theory, queries) = stated(&texts, facts, &["p a"]);
        let report = ask(&theory, queries[0]);
        if matches!(
            report.evaluation,
            Evaluation::Unsupported(Unsupported::Uncertified { .. })
        ) {
            return;
        }
        // The reference does not end where the engine should have refused, so
        // the report is read first.
        let chase = closure(&report);
        let expected = reference(rules, facts);
        let found = structural(&theory, chase);
        assert_eq!(found, expected, "{rules:?} over {facts:?}");
        let holds = |relation: &str| {
            let asked = (relation.into(), [Named::Constant("a".into())].into());
            expected.contains_key(&asked)
        };
        let information = match (holds("p"), holds("-p")) {
            (true, true) => Information::Both,
            (true, false) => Information::Supported,
            (false, true) => Information::Opposed,
            (false, false) => Information::Neither,
        };
        assert_eq!(report.information, information);
        *self
            .criteria
            .entry(chase.certificate.criterion())
            .or_default() += 1;
        self.late += usize::from(expected.values().any(|&pass| pass > 1));
        self.widest = self.widest.max(chase.witnesses.len());
        self.paired += usize::from(chase.witnesses.iter().any(|held| held.variable == 1));
    }
}

/// Compares the chase with the reference on a slice of the programs of an
/// existential rule and another rule of a space, over every set of some
/// facts. The slice takes programs and sets of facts together at one stride,
/// which is coprime to both counts, so it is the same in every run.
fn compare(
    (definite, existential): (Vec<String>, Vec<String>),
    atoms: &[&str; 8],
    cases: usize,
) -> Seen {
    const STRIDE: usize = 7919;
    let others = [definite, existential.clone()].concat();
    let programs = existential.len() * others.len();
    assert!(programs % STRIDE != 0);
    let mut seen = Seen::default();
    for case in 0..cases {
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
        seen.compare(&rules, &facts);
    }
    seen
}

/// INVARIANT: for every certified program of the slice the chase has exactly
/// the rows of the reference, each in the pass of the reference, and answers
/// a question by them. The rules are those of [`space`] over two constants.
#[test]
fn a_chase_has_the_rows_of_the_enumerating_reference() {
    let atoms = [
        "p a", "p b", "q a", "q b", "r a a", "r a b", "r b a", "r b b",
    ];
    let seen = compare(space(), &atoms, 1500);
    assert!(seen.covers(50) && seen.widest > 3, "{seen:?}");
}

/// INVARIANT: the same holds for the rules of [`wide_space`]. An engine that
/// read a constant of a rule as a variable, that lost a sign or that mixed
/// two existential variables would differ from the reference. Some of the
/// programs have a certificate under super-weak or model-summarizing
/// acyclicity alone.
#[test]
fn a_chase_with_constants_and_two_variables_has_the_rows_of_the_reference() {
    let atoms = [
        "p a", "p b", "-q a", "-q b", "r a a", "r a b", "r b a", "r b b",
    ];
    let seen = compare(wide_space(), &atoms, 1200);
    assert!(seen.covers(50) && seen.paired > 50, "{seen:?}");
    assert!(seen.under(Criterion::SuperWeakAcyclicity) > 40, "{seen:?}");
}

/// Every rule of one body atom and one head atom over `p` with both signs,
/// the binary `r` and the constant `a`, up to the names of the variables.
/// The body has a variable. The first list has no existential variable, and
/// the head of each rule of the second has one or two.
fn tiny_space() -> (Vec<String>, Vec<String>) {
    let (mut definite, mut existential) = (Vec::new(), Vec::new());
    for body in ["p x", "-p x", "r x x", "r x a", "r a x", "r x y"] {
        let mut known = vec!["x", "a"];
        if body.contains('y') {
            known.push("y");
        }
        for sign in ["p", "-p"] {
            definite.extend(known.iter().map(|one| format!("{body} > {sign} {one}")));
            existential.push(format!("{body} > {sign} z"));
        }
        for one in &known {
            definite.extend(known.iter().map(|two| format!("{body} > r {one} {two}")));
            existential.push(format!("{body} > r {one} z"));
            existential.push(format!("{body} > r z {one}"));
        }
        existential.push(format!("{body} > r z z"));
        existential.push(format!("{body} > r z w"));
    }
    (definite, existential)
}

/// INVARIANT: the comparison leaves out no certified program of a stated
/// size. The size is one or two rules of [`tiny_space`], the first with an
/// existential variable, over the claims `p a` and `-p b`: 50
/// programs of one rule, 2,750 with a definite rule and 1,225 with another
/// existential one. A sample could miss the one shape an engine gets wrong.
#[test]
fn every_tiny_program_has_the_rows_of_the_reference() {
    let (definite, existential) = tiny_space();
    let facts = ["p a", "-p b"];
    let mut seen = Seen::default();
    let mut programs = 0;
    for (at, first) in existential.iter().enumerate() {
        let others = definite.iter().chain(existential.iter().skip(at + 1));
        let others = others.map(|second| Vec::from([first.clone(), second.clone()]));
        for rules in others.chain([Vec::from([first.clone()])]) {
            seen.compare(&rules, &facts);
            programs += 1;
        }
    }
    assert_eq!(programs, 50 + 2750 + 1225);
    assert!(seen.covers(40) && seen.paired > 50, "{seen:?}");
}
