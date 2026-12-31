// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Rules whose head builds a triple term: the value a chase makes, its
//! identity, its equality with a triple term of the input, its check and the
//! constructions that admission refuses.

use alloc::boxed::Box;
use alloc::vec::Vec;

use entailkit_chase::certify;
use entailkit_datalog::Halt;
use entailkit_evidence::source_identity;
use entailkit_ir::ConstructionFault;

use super::super::super::fault;
use super::super::{investigate, prepared};
use super::criteria::MUTUAL;
use super::resume::survey;
use super::summary::COPIED;
use super::superweak::DIAGONAL;
use super::{Text, closure, constant, ledger, ranks, relation, terminating};
use crate::{
    Cause, Chase, Criterion, Information, Kind, PreparedTheory, QueryRef, Refusals,
    TerminationCertificate, TheoryError, Uncertain, Unsupported, Value,
};

#[cfg(feature = "construction-exercise")]
mod named;

/// The one constructor of the tests.
const NAME: &str = "quoted";

/// A draft that declares the constructor.
fn text() -> Text {
    let mut text = Text::new();
    let item = text.order.item;
    let draft = &mut text.order.draft;
    let mut ty = item;
    for _ in 0..3 {
        ty = draft.arrow(item, ty).unwrap();
    }
    let symbol = draft.symbol(NAME, ty).unwrap();
    text.constructor = Some(draft.constant(symbol).unwrap());
    draft.constructor(symbol).unwrap();
    text
}

/// A theory over the terms of a draft, with one question.
fn stated(
    mut text: Text,
    rules: &[&str],
    facts: &[&str],
    question: &str,
) -> (PreparedTheory, QueryRef) {
    for rule in rules {
        text.rule(rule);
    }
    for fact in facts {
        text.fact(fact);
    }
    let query = text.query(question);
    (prepared(&text.order), query)
}

/// A theory in which no constant names a triple term, with one question.
fn built(rules: &[&str], facts: &[&str], question: &str) -> (PreparedTheory, QueryRef) {
    stated(text(), rules, facts, question)
}

/// The rows of a relation in the order the chase lists them.
fn listed(theory: &PreparedTheory, chase: &Chase, name: &str) -> Vec<Box<[Value]>> {
    let relation = relation(theory, name);
    let tables = chase.tables.iter();
    let tables = tables.filter(|table| table.relation == relation);
    let rows = tables.flat_map(|table| &table.rows);
    rows.map(|row| row.values.clone()).collect()
}

/// INVARIANT: rules that build one triple term from two rows give one value,
/// and rows that differ in one part give two.
#[test]
fn equal_triple_terms_are_one_value() {
    let rules = ["p u v w > q (u.v.w)", "g u v w > q (u.v.w)"];
    let facts = ["p a b c", "g a b c", "g a b d"];
    let (theory, query) = built(&rules, &facts, "q a");
    let report = investigate(&theory, &survey(query));
    let chase = closure(&report);
    assert_eq!(chase.quoted.len(), 2);
    assert_eq!(listed(&theory, chase, "q").len(), 2);
}

/// INVARIANT: each atom of a head has the triple term it builds. A search
/// that numbered the constructions of each atom apart would give the second
/// atom the triple term of the first. The witness keeps the two atoms in one
/// rule.
#[test]
fn two_atoms_of_a_head_build_two_triple_terms() {
    let rule = "p u v w > q (u.v.y), c (y.v.w)";
    let (theory, query) = built(&[rule], &["p a b d"], "q a");
    let report = investigate(&theory, &survey(query));
    let chase = closure(&report);
    let [a, b, d] = ["a", "b", "d"].map(|name| Value::Constant(constant(&theory, name)));
    let witness = Value::Witness(0);
    for (name, parts) in [("q", [a, b, witness]), ("c", [witness, b, d])] {
        let rows = listed(&theory, chase, name);
        let [row] = &*rows else {
            panic!("expected one row of {name}, found {rows:?}");
        };
        let [Value::Quoted(place)] = **row else {
            panic!("expected a triple term, found {row:?}");
        };
        assert_eq!(chase.quoted[usize::try_from(place).unwrap()], parts);
    }
}

/// INVARIANT: a head builds a triple term from a witness of its own rule, and
/// the witness has its one value in the triple term and in every other atom.
/// The variable can stand in the triple term alone. No two triggers share a
/// witness, so no two of their triple terms are equal.
#[test]
fn a_head_builds_a_triple_term_from_its_own_witness() {
    for rule in ["c x > q (x.a.y), h x y", "c x > q (x.a.y)"] {
        let (theory, query) = built(&[rule], &["c a", "c b"], "q a");
        let report = investigate(&theory, &survey(query));
        assert_eq!(report.information, Information::Neither, "{rule}");
        let chase = closure(&report);
        assert_eq!((chase.witnesses.len(), chase.quoted.len()), (2, 2));
        for (place, parts) in (0_u32..).zip(&chase.quoted) {
            let [subject, predicate, Value::Witness(witness)] = *parts else {
                panic!("expected a witness, found {parts:?}");
            };
            let made = &chase.witnesses[usize::try_from(witness).unwrap()];
            assert_eq!(*made.frontier, [subject], "{rule}");
            assert_eq!(predicate, Value::Constant(constant(&theory, "a")));
            let whole = Box::from([Value::Quoted(place)]);
            assert!(listed(&theory, chase, "q").contains(&whole), "{rule}");
        }
    }
}

/// The certificate the analysis finds for some rules that build triple terms.
fn certificate(rules: &[&str]) -> (PreparedTheory, Result<TerminationCertificate, Halt>) {
    let (theory, _) = built(rules, &[], "c a");
    let certificate = certify(&theory, &[], &mut Refusals::default(), &mut ledger());
    (theory, certificate)
}

/// INVARIANT: the termination certificate ranks a triple term that a rule
/// builds above every part of it, also where the part stands nowhere else in
/// the head. A chase of rules whose ranks did not grow with each construction
/// could build triple terms without end, so the checker refuses such ranks.
#[test]
fn a_certificate_ranks_a_built_triple_term_above_its_parts() {
    let (theory, found) = certificate(&["c x > g (x.a.b)", "g x > k (x.a.b)"]);
    let mut certificate = found.unwrap();
    assert!(terminating(&theory, &certificate).is_ok());
    let mut ranked: Vec<u32> = ranks(&mut certificate)
        .iter()
        .map(|entry| entry.rank)
        .collect();
    ranked.sort_unstable();
    assert_eq!(ranked, [0, 1, 2]);
    for level in [1, 2] {
        let mut lowered = certificate.clone();
        for entry in ranks(&mut lowered) {
            entry.rank -= u32::from(entry.rank >= level);
        }
        let refused = terminating(&theory, &lowered);
        let order = matches!(refused, Err(Uncertain::Order { .. }));
        assert!(order, "{refused:?}");
    }
}

/// BOUNDARY: weak acyclicity alone covers a theory with a construction. Rules
/// that need another criterion and give the construction no value are refused
/// with the first rule on a cycle, and the checker refuses a certificate of
/// each other criterion, because it states nothing of the triple term.
/// Without the construction the rules have one.
#[test]
fn only_weak_acyclicity_covers_a_construction() {
    let joint = ["p x > r x y", "r x y, q y > p y"];
    let cases: [(&[&str], _); 4] = [
        (&joint, Criterion::JointAcyclicity),
        (&MUTUAL, Criterion::RestrictedJointAcyclicity),
        (&DIAGONAL, Criterion::SuperWeakAcyclicity),
        (&COPIED, Criterion::ModelSummarizingAcyclicity),
    ];
    for (rules, criterion) in cases {
        let (_, plain) = certificate(rules);
        let plain = plain.unwrap();
        assert_eq!(plain.criterion(), criterion);

        let mut extended = rules.to_vec();
        extended.push("c x > g (x.a.b)");
        let (theory, found) = certificate(&extended);
        let uncertified = Unsupported::Uncertified { rule: 0 };
        assert_eq!(found.unwrap_err(), uncertified.into(), "{criterion:?}");
        let mut refusals = Refusals::default();
        let again = certify(&theory, &[], &mut refusals, &mut ledger());
        assert_eq!(again.unwrap_err(), uncertified.into());
        let weak = (Criterion::WeakAcyclicity, 0);
        assert!(refusals.iter().eq([weak]), "{refusals:?}");

        let forged = TerminationCertificate {
            program: theory.program(),
            source: source_identity(&theory, []).unwrap(),
            ..plain
        };
        let expected = Uncertain::Unreached {
            rule: u32::try_from(rules.len()).unwrap(),
            variable: 0,
        };
        assert_eq!(terminating(&theory, &forged), Err(expected));
    }
}

/// INVARIANT: admission refuses a rule that builds a triple term when what
/// it concludes reaches its own body, at once or through other rules, since
/// the chase of such a rule need not end. The rules that only read what it
/// concludes are admitted.
#[test]
fn a_recursive_construction_is_refused_by_name() {
    let cases: [(&[&str], usize); 3] = [
        (&["q x > q (x.x.x)"], 0),
        (&["g x > q x", "q x > g (x.a.b)"], 1),
        (&["q x > g (x.a.b)", "g x > h x y", "h x y > q y"], 0),
    ];
    for (rules, at) in cases {
        let mut text = text();
        for rule in rules {
            text.rule(rule);
        }
        let recursive = ConstructionFault::Recursive;
        let expected = misbuilt(&alloc::format!("rules[{at}].head"), recursive);
        assert_eq!(text.order.refused(), [expected], "{rules:?}");
    }
    let mut text = text();
    text.rule("q x > g (x.a.b)");
    text.rule("g x > h x");
    assert!(text.order.prepare().is_ok());
}

/// INVARIANT: admission refuses a construction from the values of a recursion
/// that creates witnesses without end, though no conclusion of the
/// construction reaches its body. Every construction such values reach is
/// refused, one behind another construction included. A check of the
/// relations alone would also refuse the last theory, whose recursion passes
/// on no witness, and that one ends.
#[test]
fn a_construction_from_endless_witnesses_is_refused_by_name() {
    let endless = ["p x > r x y", "r x y > p y"];
    let mut text = text();
    for rule in endless {
        text.rule(rule);
    }
    for rule in ["p x > g (x.a.b)", "g x > k (x.a.z)", "c x > h (x.a.b)"] {
        text.rule(rule);
    }
    let expected = ["rules[2].head", "rules[3].head"];
    let expected = expected.map(|path| misbuilt(path, ConstructionFault::Unbounded));
    assert_eq!(text.order.refused(), expected);

    let (theory, found) = certificate(&["p x > r x y", "r x y > p x", "p x > g (x.a.b)"]);
    assert!(terminating(&theory, &found.unwrap()).is_ok());
}

/// INVARIANT: a construction with a witness of its own rule as a part is
/// refused when its conclusions reach its body. Each pass would make a witness
/// for the triple term of the pass before.
#[test]
fn a_recursive_construction_from_its_own_witness_is_refused_by_name() {
    let mut text = text();
    text.rule("q x > g (x.a.y)");
    text.rule("g x > q x");
    let expected = misbuilt("rules[0].head", ConstructionFault::Recursive);
    assert_eq!(text.order.refused(), [expected]);
}

/// A refusal of a construction of the constructor.
fn misbuilt(path: &str, found: ConstructionFault) -> super::super::super::Fault {
    misnamed(NAME, path, found)
}

/// A refusal of a construction under the name of some constructor.
fn misnamed(name: &str, path: &str, found: ConstructionFault) -> super::super::super::Fault {
    let unsupported = matches!(
        found,
        ConstructionFault::Recursive
            | ConstructionFault::Unbounded
            | ConstructionFault::Place
            | ConstructionFault::Nested
            | ConstructionFault::Part { .. }
    );
    let kind = if unsupported {
        Kind::Unsupported
    } else {
        Kind::InvalidInput
    };
    let constructor = name.into();
    let cause = Cause::Theory(TheoryError::Construction {
        constructor,
        fault: found,
    });
    fault(kind, path, cause)
}

/// INVARIANT: a construction stands in the head of a rule, over constants and
/// variables of the rule. Each other use is refused under the name of the
/// constructor.
#[test]
fn a_construction_outside_its_fragment_is_refused_by_name() {
    let cases = [
        (
            "q x > g (x.(x.a.b).c)",
            ConstructionFault::Part { position: 1 },
            "rules[0].head",
        ),
        (
            "q (a.b.c) > g a",
            ConstructionFault::Place,
            "rules[0].body[0]",
        ),
    ];
    for (rule, found, path) in cases {
        let mut text = text();
        text.rule(rule);
        assert_eq!(text.order.refused(), [misbuilt(path, found)], "{rule}");
    }
    let mut stated = text();
    stated.fact("q (a.b.c)");
    let expected = misbuilt("claims[0].content", ConstructionFault::Place);
    assert_eq!(stated.order.refused(), [expected]);
}

/// INVARIANT: a question that holds a construction is refused at admission,
/// as an argument of its atom and inside another term. No rule can conclude
/// what it asks, so an admitted question would read as not derived.
#[test]
fn a_construction_in_a_question_is_refused_by_name() {
    for question in ["p (a.b.c)", "p f(a.b.c)"] {
        let mut text = text();
        text.fact("p a");
        text.query(question);
        let expected = misbuilt("queries[0].goal", ConstructionFault::Place);
        assert_eq!(text.order.refused(), [expected], "{question}");
    }
}

/// INVARIANT: a body that holds a construction inside another term is refused
/// at admission. No evaluator reads such an argument, so an admitted rule
/// would fail when a question reaches it.
#[test]
fn a_nested_construction_in_a_body_is_refused_by_name() {
    let mut text = text();
    text.rule("p f(a.b.c) > q a");
    let expected = misbuilt("rules[0].body[0]", ConstructionFault::Place);
    assert_eq!(text.order.refused(), [expected]);
}

/// INVARIANT: a claim that holds a construction inside another term is
/// refused at admission, whatever is asked.
#[test]
fn a_nested_construction_in_a_claim_is_refused_by_name() {
    let mut text = text();
    text.fact("p f(a.b.c)");
    let expected = misbuilt("claims[0].content", ConstructionFault::Place);
    assert_eq!(text.order.refused(), [expected]);
}

/// INVARIANT: a head builds a triple term only as a whole argument. One
/// inside another term is refused at admission.
#[test]
fn a_nested_construction_in_a_head_is_refused_by_name() {
    let mut text = text();
    text.rule("q x > p f(x.a.b)");
    let expected = misbuilt("rules[0].head", ConstructionFault::Nested);
    assert_eq!(text.order.refused(), [expected]);
}

/// INVARIANT: a nested construction is refused before recursion is checked.
/// These rules also reach their own bodies, at once or through another rule,
/// and each has the one refusal for the place of its construction.
#[test]
fn a_nested_construction_is_refused_before_its_recursion() {
    let cases: [&[&str]; 2] = [&["p x > p f(x.a.b)"], &["p x > g f(x.a.b)", "g x > p x"]];
    for rules in cases {
        let mut text = text();
        for rule in rules {
            text.rule(rule);
        }
        let expected = misbuilt("rules[0].head", ConstructionFault::Nested);
        assert_eq!(text.order.refused(), [expected], "{rules:?}");
    }
}

/// INVARIANT: a constructor takes three arguments to the member of a sort. A
/// symbol of any other type builds no triple term and is refused at its
/// declaration, though no rule applies it.
#[test]
fn a_constructor_of_another_type_is_refused() {
    for (arguments, member) in [(0, true), (2, true), (4, true), (3, false)] {
        let mut text = Text::new();
        let item = text.order.item;
        let draft = &mut text.order.draft;
        let mut ty = if member { item } else { draft.prop().unwrap() };
        for _ in 0..arguments {
            ty = draft.arrow(item, ty).unwrap();
        }
        let symbol = draft.symbol(NAME, ty).unwrap();
        draft.constructor(symbol).unwrap();
        let expected = misbuilt("constructors[0]", ConstructionFault::Constructor);
        assert_eq!(text.order.refused(), [expected], "{arguments} {member}");
    }
}

/// INVARIANT: a theory has one constructor. A second one of the right type is
/// refused under its own name, since equal parts under two constructors would
/// share one identity.
#[test]
fn a_second_constructor_is_refused() {
    let mut text = text();
    let item = text.order.item;
    let draft = &mut text.order.draft;
    let mut ty = item;
    for _ in 0..3 {
        ty = draft.arrow(item, ty).unwrap();
    }
    let symbol = draft.symbol("other", ty).unwrap();
    draft.constructor(symbol).unwrap();
    let fault = ConstructionFault::Constructor;
    let expected = misnamed("other", "constructors[1]", fault);
    assert_eq!(text.order.refused(), [expected]);
}
