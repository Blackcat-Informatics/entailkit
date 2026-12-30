// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Rules whose head builds a triple term: the value a chase makes, its
//! identity, its equality with a triple term of the input, its check and the
//! constructions that admission refuses.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use entailkit_chase::{State, certify, chase};
use entailkit_core::Quantity;
use entailkit_datalog::Halt;
use entailkit_evidence::{quoted_identity, source_identity};
use entailkit_ir::ConstructionFault;

use super::super::super::fault;
use super::super::recursion::resumed;
use super::super::{capped, engine, investigate, prepared, refused};
use super::resume::survey;
use super::{Text, closure, constant, ledger, ranks, relation, rows, terminating};
use crate::{
    Argument, Body, Cause, Chase, ChaseFault, Criterion, Evidence, Information, Kind, Mismatch,
    PreparedTheory, QueryRef, TermRef, TerminationCertificate, TheoryError, Uncertain, Unsupported,
    Value,
};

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

/// States that a constant names a triple term of the input.
fn name(text: &mut Text, name: &str, term: &str) {
    let [name, term] = [name, term].map(|word| text.operand(word, &BTreeMap::new()));
    text.order.draft.names(name, term).unwrap();
}

/// A theory over named triple terms, with one question.
fn built(
    names: &[(&str, &str)],
    rules: &[&str],
    facts: &[&str],
    question: &str,
) -> (PreparedTheory, QueryRef) {
    let mut text = text();
    for (constant, term) in names {
        name(&mut text, constant, term);
    }
    for rule in rules {
        text.rule(rule);
    }
    for fact in facts {
        text.fact(fact);
    }
    let query = text.query(question);
    (prepared(&text.order), query)
}

/// The rows of a relation in the order the chase lists them.
fn listed(theory: &PreparedTheory, chase: &Chase, name: &str) -> Vec<Box<[Value]>> {
    let relation = relation(theory, name);
    let tables = chase.tables.iter();
    let tables = tables.filter(|table| table.relation == relation);
    let rows = tables.flat_map(|table| &table.rows);
    rows.map(|row| row.values.clone()).collect()
}

fn constants(theory: &PreparedTheory, names: [&str; 3]) -> [Value; 3] {
    names.map(|name| Value::Constant(constant(theory, name)))
}

/// INVARIANT: a rule that builds a triple term from each row of a small
/// graph has one checked row for each. The triple term that a constant names
/// is that constant, so a rule joins what is built with what is stated. The
/// other is a value with the three parts of its row.
#[test]
fn a_built_triple_term_is_accepted_and_equals_the_matching_input() {
    let rules = ["p u v w > q (u.v.w)", "q x, k x > r x"];
    let facts = ["p a b c", "p c d e", "k m"];
    let (theory, query) = built(&[("m", "(c.d.e)")], &rules, &facts, "r m");
    let report = investigate(&theory, &survey(query));
    assert_eq!(report.information, Information::Supported);
    let evidence = report.closure.as_ref().unwrap();
    assert!(engine().verify(&theory, &survey(query), evidence).is_ok());
    let chase = closure(&report);
    assert_eq!(*chase.quoted, [constants(&theory, ["a", "b", "c"])]);
    let mut found = listed(&theory, chase, "q");
    found.sort_unstable();
    let named = Value::Constant(constant(&theory, "m"));
    assert_eq!(found, [[named].into(), [Value::Quoted(0)].into()]);
}

/// INVARIANT: a built triple term that differs from the one of the input in
/// one part is another value, whichever part it is.
#[test]
fn a_built_triple_term_with_another_part_is_not_the_input() {
    for other in ["(a.d.e)", "(c.a.e)", "(c.d.a)"] {
        let rules = ["p u v w > q (u.v.w)", "q x, k x > r x"];
        let facts = ["p c d e", "k m", "k a"];
        let (theory, query) = built(&[("m", other)], &rules, &facts, "r m");
        let report = investigate(&theory, &survey(query));
        assert_eq!(report.information, Information::Neither);
        let chase = closure(&report);
        assert_eq!(*chase.quoted, [constants(&theory, ["c", "d", "e"])]);
        assert_eq!(
            listed(&theory, chase, "q"),
            [Box::from([Value::Quoted(0)])],
            "{other}"
        );
    }
}

/// INVARIANT: a triple term with a part that has a name of its own is equal
/// to the input at every depth, when one rule builds the part and another
/// the whole.
#[test]
fn a_nested_triple_term_equals_the_matching_input() {
    let names = [("m", "(c.d.e)"), ("n", "(a.b.m)")];
    let rules = ["p u v w > q (u.v.w)", "g u v, q w > h (u.v.w)"];
    let facts = ["p c d e", "g a b", "k n"];
    let (theory, query) = built(&names, &rules, &facts, "h n");
    let report = investigate(&theory, &survey(query));
    assert_eq!(report.information, Information::Supported);
    assert!(closure(&report).quoted.is_empty());
}

/// INVARIANT: rules that build one triple term from two rows give one value,
/// and rows that differ in one part give two.
#[test]
fn equal_triple_terms_are_one_value() {
    let rules = ["p u v w > q (u.v.w)", "g u v w > q (u.v.w)"];
    let facts = ["p a b c", "g a b c", "g a b d"];
    let (theory, query) = built(&[], &rules, &facts, "q a");
    let report = investigate(&theory, &survey(query));
    let chase = closure(&report);
    assert_eq!(chase.quoted.len(), 2);
    assert_eq!(listed(&theory, chase, "q").len(), 2);
}

/// Evidence with a witness inside a triple term, a witness made for that
/// triple term, and a triple term of constants.
struct Accepted {
    theory: PreparedTheory,
    query: QueryRef,
    evidence: Evidence,
}

impl Accepted {
    fn new() -> Self {
        let rules = [
            "c x > s x y",
            "s x y > q (x.a.y)",
            "q x > h x y",
            "p u v w > g (u.v.w)",
        ];
        let facts = ["c a", "p a b d", "k m"];
        let (theory, query) = built(&[("m", "(b.b.b)")], &rules, &facts, "q a");
        let evidence = investigate(&theory, &survey(query)).closure.unwrap();
        Self {
            theory,
            query,
            evidence,
        }
    }

    fn chase(&self) -> &Chase {
        match &self.evidence.body {
            Body::Chase(chase) => chase,
            _ => panic!("expected a chase"),
        }
    }

    /// The one value of the one row of a relation.
    fn value(&self, name: &str) -> Value {
        listed(&self.theory, self.chase(), name)[0][0]
    }

    /// The place of the triple term in the one row of a relation.
    fn place(&self, name: &str) -> usize {
        match self.value(name) {
            Value::Quoted(place) => usize::try_from(place).unwrap(),
            other => panic!("expected a triple term, found {other:?}"),
        }
    }

    fn constant(&self, name: &str) -> Value {
        Value::Constant(constant(&self.theory, name))
    }

    /// What refuses the evidence once one part of it is changed.
    fn after(&self, change: impl Fn(&mut Chase)) -> Mismatch {
        let mut forged = self.evidence.clone();
        let Body::Chase(chase) = &mut forged.body else {
            panic!("expected a chase");
        };
        change(chase);
        let unchanged = forged == self.evidence;
        assert!(!unchanged);
        refused(&self.theory, &survey(self.query), &forged)
    }

    /// What refuses the evidence once the row of `g` holds another value.
    fn holding(&self, value: Value, quoted: &[[Value; 3]]) -> Mismatch {
        let relation = relation(&self.theory, "g");
        self.after(|chase| {
            chase.quoted = [&*chase.quoted, quoted].concat().into();
            rows(chase, relation, |listed| listed[0].values = [value].into());
        })
    }
}

/// INVARIANT: the checker builds each triple term again from the values of
/// its firing and compares it with the row. A row whose triple term has
/// another predicate, and one that holds a triple term of another firing or
/// of the input, is refused.
#[test]
fn a_row_with_another_triple_term_than_its_firing_builds_is_refused() {
    let held = Accepted::new();
    let verified = engine().verify(&held.theory, &survey(held.query), &held.evidence);
    assert!(verified.is_ok());
    let unlisted = |found| matches!(found, Mismatch::Chase(ChaseFault::Unlisted { .. }));

    // The row names a triple term that is listed beside the right one.
    let [a, d] = ["a", "d"].map(|name| held.constant(name));
    let next = u32::try_from(held.chase().quoted.len()).unwrap();
    assert!(unlisted(held.holding(Value::Quoted(next), &[[a, d, d]])));
    assert!(unlisted(held.holding(held.value("q"), &[])));
    assert!(unlisted(held.holding(held.constant("m"), &[])));

    // The predicate changes in the list itself, under the row.
    let place = held.place("g");
    let changed = held.after(|chase| chase.quoted[place][1] = d);
    let unnamed = matches!(changed, Mismatch::Chase(ChaseFault::Unnamed { .. }));
    assert!(unnamed, "{changed:?}");
}

/// INVARIANT: a triple term is no witness. A witness in the row of a triple
/// term is refused, and so is a triple term in the row of a witness. Two
/// lists that are at the same position name two values with two identities.
#[test]
fn a_triple_term_is_never_a_witness() {
    let held = Accepted::new();
    let listed = held.chase();
    assert_eq!(listed.witnesses.len(), 2);
    let inner = listed.quoted[held.place("q")][2];
    assert!(matches!(inner, Value::Witness(_)));
    let made = listed.witnesses.iter();
    let made = made.filter(|witness| *witness.frontier == [held.value("q")]);
    assert_eq!(made.count(), 1);

    for witness in [0, 1] {
        let found = held.holding(Value::Witness(witness), &[]);
        assert!(matches!(
            found,
            Mismatch::Chase(ChaseFault::Unlisted { .. })
        ));
    }
    let role = relation(&held.theory, "s");
    let found = held.after(|chase| {
        rows(chase, role, |listed| {
            listed[0].values[1] = Value::Quoted(0);
        });
    });
    assert!(matches!(
        found,
        Mismatch::Chase(ChaseFault::Unlisted { .. })
    ));

    let state = &mut State::default();
    let meter = &mut ledger();
    let survey = [held.theory.scope("survey").unwrap()];
    let certificate = certify(&held.theory, &survey, meter).unwrap();
    let found = chase(&held.theory, None, &survey, &certificate, state, meter).unwrap();
    let kept = state.memory() + found.memory() + certificate.memory();
    let kept = kept + entailkit_session::CONTROL;
    assert_eq!(meter.levels().held().of(Quantity::Memory), kept);
    let mut identities = state.record().witnesses.to_vec();
    assert_eq!(identities.len(), 4);
    identities.sort_unstable();
    identities.dedup();
    assert_eq!(identities.len(), 4);
}

/// INVARIANT: the list of triple terms has each value once, made of earlier
/// values, and holds none that no firing builds. A list with two names for
/// one triple term, or a second name for one of the input, would let equal
/// values differ.
#[test]
fn a_list_of_triple_terms_that_is_not_canonical_is_refused() {
    let held = Accepted::new();
    let quoted = u32::try_from(held.chase().quoted.len()).unwrap();
    let with = |parts: [Value; 3]| {
        held.after(|chase| chase.quoted = [&*chase.quoted, &[parts]].concat().into())
    };
    let [b, d] = ["b", "d"].map(|name| held.constant(name));
    let same = ChaseFault::Same { quoted }.into();
    assert_eq!(with(held.chase().quoted[0]), same);
    assert_eq!(with([b, b, b]), same);
    assert_eq!(with([b, b, d]), ChaseFault::Unbuilt { quoted }.into());
    let part = ChaseFault::Part { quoted }.into();
    assert_eq!(with([b, b, Value::Quoted(quoted)]), part);
    assert_eq!(with([b, b, Value::Witness(2)]), part);
}

/// INVARIANT: the identity of a triple term follows its structure. Equal
/// parts give one identity, also in another theory, and another subject, predicate or object, or an
/// exchange of two, gives another. The evidence names it by that identity.
#[test]
fn the_identity_of_a_triple_term_changes_with_each_part() {
    let held = Accepted::new();
    let digest = |name| {
        let term = constant(&held.theory, name);
        held.theory.terms().digest(term).unwrap()
    };
    let [a, b, d] = ["a", "b", "d"].map(digest);
    let whole = quoted_identity(&[a, b, d]);
    let (apart, _) = built(&[], &["p u v w > g (w.v.u)"], &["p d b a"], "g a");
    let parts = ["a", "b", "d"].map(|name| constant(&apart, name));
    let parts = parts.map(|term| apart.terms().digest(term).unwrap());
    assert_eq!(whole, quoted_identity(&parts));
    for other in [[d, b, d], [a, d, d], [a, b, a], [b, a, d], [a, d, b]] {
        assert_ne!(whole, quoted_identity(&other));
    }

    let identity = held.chase().identity(&held.theory).unwrap();
    let place = held.place("g");
    for part in 0..3 {
        let mut other = held.chase().clone();
        other.quoted[place][part] = held.constant("m");
        assert_ne!(other.identity(&held.theory).unwrap(), identity);
    }
}

/// INVARIANT: a head builds a triple term from a witness of its own rule, and
/// the witness has its one value in the triple term and in every other atom.
/// The variable can stand in the triple term alone. No two triggers share a
/// witness, so no two of their triple terms are equal.
#[test]
fn a_head_builds_a_triple_term_from_its_own_witness() {
    for rule in ["c x > q (x.a.y), h x y", "c x > q (x.a.y)"] {
        let (theory, query) = built(&[], &[rule], &["c a", "c b"], "q a");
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

/// COUNTEREXAMPLE: a head with a triple term made of an existential variable
/// is satisfied when some triple term in its row has the other parts, and by
/// no other row. The variable has one value across the head. A test that
/// compared the rows without the parts would take each of these for
/// satisfied, and the checker would accept the missing witness.
#[test]
fn a_named_triple_term_satisfies_a_head_by_its_parts() {
    let rule = "k x > q (x.a.y), h x y";
    let cases = [
        ("(c.a.b)", "h c b", 0),
        ("(d.a.b)", "h c b", 1),
        ("(c.d.b)", "h c b", 1),
        ("(c.a.b)", "h c d", 1),
    ];
    for (term, fact, created) in cases {
        let facts = ["k c", "q m", fact];
        let (theory, query) = built(&[("m", term)], &[rule], &facts, "q m");
        let report = investigate(&theory, &survey(query));
        assert_eq!(report.information, Information::Supported);
        let chase = closure(&report);
        assert_eq!(chase.witnesses.len(), created, "{term} {fact}");
    }
}

/// The certificate the analysis finds for some rules that build triple terms.
fn certificate(rules: &[&str]) -> (PreparedTheory, Result<TerminationCertificate, Halt>) {
    let (theory, _) = built(&[], rules, &[], "c a");
    let certificate = certify(&theory, &[], &mut ledger());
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
/// the other criterion, because it states no reach for the triple term.
/// Without the construction the rules have one.
#[test]
fn only_weak_acyclicity_covers_a_construction() {
    let joint = ["p x > r x y", "r x y, q y > p y"];
    let (_, plain) = certificate(&joint);
    let argument = plain.unwrap().argument;
    assert!(matches!(argument, Argument::Joint(_)));

    let (theory, found) = certificate(&[joint[0], joint[1], "c x > g (x.a.b)"]);
    let uncertified = Unsupported::Uncertified { rule: 0 };
    assert_eq!(found.unwrap_err(), uncertified.into());

    let (_, found) = certificate(&["c x > g (x.a.b)"]);
    let forged = TerminationCertificate {
        law: Criterion::JointAcyclicity.law(),
        program: theory.program(),
        source: source_identity(&theory, []).unwrap(),
        argument,
        ..found.unwrap()
    };
    let expected = Uncertain::Unreached {
        rule: 2,
        variable: 0,
    };
    assert_eq!(terminating(&theory, &forged), Err(expected));
}

/// INVARIANT: a chase that builds triple terms and stops at any ceiling
/// decides nothing, and the attempt that resumes it returns the evidence of
/// the chase that was not interrupted.
#[test]
fn a_resumed_construction_ends_as_an_uninterrupted_one() {
    let held = Accepted::new();
    let request = survey(held.query);
    let whole = investigate(&held.theory, &request);
    let work = whole.attempt.unwrap().work.steps;
    for steps in (0..work).step_by(7) {
        let stopped = investigate(&held.theory, &capped(&request, steps));
        assert_eq!(stopped.information, Information::Undetermined);
        let report = resumed(&held.theory, &request, stopped.continuation.unwrap());
        assert_eq!(report.closure, whole.closure, "a ceiling of {steps} steps");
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
    let kind = match found {
        ConstructionFault::Recursive
        | ConstructionFault::Unbounded
        | ConstructionFault::Place
        | ConstructionFault::Nested
        | ConstructionFault::Part { .. } => Kind::Unsupported,
        _ => Kind::InvalidInput,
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

/// INVARIANT: a triple term of the input has one name and a name has one
/// triple term, which is not a part of itself. Two names for one would make
/// the value that a rule builds depend on a choice.
#[test]
fn an_ambiguous_name_of_a_triple_term_is_refused() {
    let cases: [(&[(&str, &str)], ConstructionFault); 5] = [
        (
            &[("m", "(a.b.c)"), ("n", "(a.b.c)")],
            ConstructionFault::Renamed,
        ),
        (
            &[("m", "(a.b.c)"), ("m", "(a.b.d)")],
            ConstructionFault::Renamed,
        ),
        (&[("m", "(a.b.m)")], ConstructionFault::Circular),
        (
            &[("m", "(a.b.n)"), ("n", "(a.b.m)")],
            ConstructionFault::Circular,
        ),
        (&[("m", "a")], ConstructionFault::Name),
    ];
    for (names, found) in cases {
        let mut text = text();
        for (constant, term) in names {
            name(&mut text, constant, term);
        }
        let last = names.len() - 1;
        let path = alloc::format!("structures[{last}]");
        assert_eq!(text.order.refused(), [misbuilt(&path, found)], "{names:?}");
    }
}

/// What admission reports when a constant names a triple term that a rule
/// builds.
fn naming(mut text: Text, constant: TermRef) -> Vec<super::super::super::Fault> {
    let term = text.operand("(a.b.c)", &BTreeMap::new());
    text.order.draft.names(constant, term).unwrap();
    text.rule("p x > q (x.b.c)");
    text.fact("p a");
    text.order.refused()
}

/// INVARIANT: the constructor names no triple term. A rule would conclude it
/// as an item, which it is not.
#[test]
fn the_constructor_as_a_name_is_refused() {
    let text = text();
    let constructor = text.constructor.unwrap();
    let expected = misbuilt("structures[0]", ConstructionFault::Name);
    assert_eq!(naming(text, constructor), [expected]);
}

/// INVARIANT: a proposition names no triple term, though it is a constant.
#[test]
fn a_proposition_as_a_name_is_refused() {
    let mut text = text();
    let (_, proposition) = text.relation("holds", 0);
    let refusals = naming(text, proposition);
    assert_eq!(
        refusals,
        [misbuilt("structures[0]", ConstructionFault::Name)]
    );
}

/// INVARIANT: a member of another sort than the constructor results in names
/// no triple term. A check for any member of a sort would admit it.
#[test]
fn a_member_of_another_sort_as_a_name_is_refused() {
    let mut text = text();
    let draft = &mut text.order.draft;
    let sort = draft.sort("other").unwrap();
    let other = draft.base(sort).unwrap();
    let symbol = draft.symbol("o", other).unwrap();
    let member = draft.constant(symbol).unwrap();
    let expected = misbuilt("structures[0]", ConstructionFault::Name);
    assert_eq!(naming(text, member), [expected], "a member of `other`");
}

/// INVARIANT: an item names a triple term, and the rule that builds the
/// triple term concludes the item.
#[test]
fn an_item_as_a_name_is_admitted() {
    let names = [("m", "(a.b.c)")];
    let (theory, query) = built(&names, &["p x > q (x.b.c)"], &["p a", "k m"], "q m");
    let report = investigate(&theory, &survey(query));
    assert_eq!(report.information, Information::Supported);
    let item = Value::Constant(constant(&theory, "m"));
    assert_eq!(listed(&theory, closure(&report), "q"), [[item].into()]);
}

/// INVARIANT: the identity of a theory covers which triple term a constant
/// names, so evidence about one naming is about no other.
#[test]
fn the_snapshot_covers_the_named_triple_terms() {
    let snapshots = ["(a.b.c)", "(a.b.d)"].map(|term| {
        let facts = ["k m", "k c", "k d"];
        let (theory, _) = built(&[("m", term)], &[], &facts, "k m");
        theory.snapshot()
    });
    assert_ne!(snapshots[0], snapshots[1]);
}
