// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Derivations of least height through the public entry points: heights and
//! ties against a reference that tries every derivation, withdrawn scopes,
//! evidence the checker refuses and the steps an explanation takes.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use entailkit_core::Digest;

use super::chase::stated;
use super::recursion::{BACK, CHAINS, FACTS, FAR, LINE, RULES, place};
use super::{
    Fact, Frame, Law, Relation, SELECTIONS, Shape, Statement, WIDE, asked, capped, chosen,
    consequences, engine, generated, investigate, operands, questions, refused,
};
use crate::{
    Body, Cancellation, Continuation, Evaluation, Evidence, Explanation, Finding, Force,
    Information, Mismatch, PreparedTheory, Report, Request, Sign, Step, Stop, Table, TermId,
};

/// The report of an attempt that explains its answer.
fn explain(theory: &PreparedTheory, request: &Request, held: Option<Continuation>) -> Report {
    engine().explain(theory, request, held, &Cancellation::new())
}

/// The continuation an attempt returns, which the next attempt continues.
fn continued(held: Option<Continuation>) -> Continuation {
    held.expect("an attempt that ends or stops returns a continuation")
}

/// The explanation a piece of evidence holds.
fn explanation(evidence: Option<Evidence>) -> Explanation {
    match evidence.map(|evidence| evidence.body) {
        Some(Body::Explanation(explanation)) => explanation,
        other => panic!("expected an explanation, found {other:?}"),
    }
}

fn presented(theory: &PreparedTheory, explanation: Explanation) -> Evidence {
    Evidence {
        snapshot: theory.snapshot(),
        body: Body::Explanation(explanation),
    }
}

/// The least height the checker establishes from a piece of evidence.
fn height(theory: &PreparedTheory, request: &Request, evidence: Option<&Evidence>) -> Option<u32> {
    let Some(evidence) = evidence else {
        panic!("a question that follows has no evidence");
    };
    match engine().verify(theory, request, evidence) {
        Ok(judgment) => judgment.height(),
        Err(refusal) => panic!("the checker refused reported evidence: {refusal}"),
    }
}

/// A generated theory read by definition: a literal has a derivation within
/// a height when a claim in force states it, or when some rule concludes it
/// under some assignment of items from literals that have one within the
/// height below.
struct Reference<'a> {
    theory: &'a PreparedTheory,
    laws: &'a [&'a Law],
    stated: &'a [&'a Statement],
    scopes: &'a [&'a str],
    /// The items as the theory holds them, each with its digest.
    items: Vec<(TermId, Digest)>,
    known: BTreeMap<(Fact, u32), bool>,
    /// How often the identity of the rule, the place of the premise and the
    /// rows of the premises decided between applications of one height.
    ties: [usize; 3],
}

/// How a literal is derived: the position of a claim, or the position of a
/// rule with its assignment and the literals of its body.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Way {
    Claim(usize),
    Rule(usize, Vec<TermId>, Vec<Fact>),
}

/// The place of a rule application in the order of the tie rule: the
/// identity of the rule, the place of the last premise of the height below
/// and the digests of the rows of its premises.
type Rank = (Digest, usize, Vec<Digest>);

impl<'a> Reference<'a> {
    fn new(
        theory: &'a PreparedTheory,
        laws: &'a [&'a Law],
        stated: &'a [&'a Statement],
        scopes: &'a [&'a str],
        items: usize,
    ) -> Self {
        let named = |item: usize| {
            let mut found = stated.iter().enumerate().filter_map(|(claim, statement)| {
                let place = statement.0.2.iter().position(|&operand| operand == item)?;
                Some(operands(theory, claim)[place])
            });
            let term = found.next().unwrap();
            (term, theory.terms().digest(term).unwrap())
        };
        Self {
            theory,
            laws,
            stated,
            scopes,
            items: (0..items).map(named).collect(),
            known: BTreeMap::new(),
            ties: [0; 3],
        }
    }

    /// The claims in force that state a literal.
    fn claims(&self, fact: &Fact) -> impl Iterator<Item = usize> {
        let states = move |((sign, relation, items), audit, force): &Statement| {
            let scope = if *audit { &"audit" } else { &"survey" };
            let content = (*sign, *relation) == (fact.0, fact.1) && **items == *fact.2;
            content && *force == Force::Asserted && self.scopes.contains(scope)
        };
        let claims = self.stated.iter().enumerate();
        claims.filter_map(move |(claim, statement)| states(statement).then_some(claim))
    }

    /// Every rule under every assignment that concludes a literal, with the
    /// assignment and the literals of its body.
    fn applications(&self, fact: &Fact) -> Vec<(usize, Vec<usize>, Vec<Fact>)> {
        let mut found = Vec::new();
        for (rule, law) in self.laws.iter().enumerate() {
            if (law.head.0, law.head.1) != (fact.0, fact.1) {
                continue;
            }
            for code in 0..self.items.len().pow(u32::try_from(law.variables).unwrap()) {
                let mut rest = code;
                let mut values = Vec::new();
                for _ in 0..law.variables {
                    values.push(rest % self.items.len());
                    rest /= self.items.len();
                }
                let instance = |(sign, relation, operands): &Shape| -> Fact {
                    let row = operands.iter().map(|&operand| values[operand]).collect();
                    (*sign, *relation, row)
                };
                if instance(&law.head) == *fact {
                    let body = law.body.iter().map(instance).collect();
                    found.push((rule, values, body));
                }
            }
        }
        found
    }

    fn within(&mut self, fact: &Fact, height: u32) -> bool {
        if let Some(&known) = self.known.get(&(fact.clone(), height)) {
            return known;
        }
        let mut found = self.claims(fact).next().is_some();
        if height > 0 && !found {
            let applications = self.applications(fact);
            found = applications.iter().any(|(_, _, body)| {
                let mut body = body.iter();
                body.all(|premise| self.within(premise, height - 1))
            });
        }
        self.known.insert((fact.clone(), height), found);
        found
    }

    /// The least height of a literal that has a derivation. It is less than
    /// the number of literals that have one.
    fn least(&mut self, fact: &Fact) -> u32 {
        (0..256).find(|&height| self.within(fact, height)).unwrap()
    }

    /// The way of least height that the documented tie rule takes: the
    /// least claim by identity, or the least application by the identity of
    /// the rule, by the place of the last premise of the height below and by
    /// the digests of the rows of its premises.
    fn way(&mut self, fact: &Fact) -> Way {
        let height = self.least(fact);
        if height == 0 {
            let theory = self.theory;
            let least = self.claims(fact);
            let least = least.min_by_key(|&claim| theory.claims()[claim].identity);
            return Way::Claim(least.unwrap());
        }
        let mut ways: Vec<(Rank, Way)> = Vec::new();
        for (rule, values, body) in self.applications(fact) {
            if !body.iter().all(|premise| self.within(premise, height - 1)) {
                continue;
            }
            let below = |premise: &Fact| self.least(premise) == height - 1;
            let last = body.iter().map(below).collect::<Vec<bool>>();
            let last = last.iter().rposition(|&below| below).unwrap();
            let rows = body.iter().flat_map(|premise| &premise.2);
            let rows = rows.map(|&item| self.items[item].1).collect();
            let key = (self.theory.rules()[rule].identity, last, rows);
            let values = values.iter().map(|&item| self.items[item].0).collect();
            ways.push((key, Way::Rule(rule, values, body)));
        }
        ways.sort_by(|left, right| left.0.cmp(&right.0));
        if let [(first, _), (second, _), ..] = &ways[..] {
            let same = [first.0 == second.0, first.1 == second.1];
            let place = same.iter().position(|same| !same).unwrap_or(2);
            self.ties[place] += 1;
        }
        ways.swap_remove(0).1
    }

    /// Checks that a derivation concludes a literal and that each of its
    /// steps is the way the reference takes for what the step concludes.
    /// Returns the height of the derivation.
    fn compare(&mut self, explanation: &Explanation, fact: &Fact) -> u32 {
        let theory = self.theory;
        let mut concluded: Vec<Fact> = Vec::new();
        let steps = explanation.derivation.steps.iter();
        for (step, identity) in steps.zip(&explanation.identities) {
            let (conclusion, way) = match step {
                Step::Claim(claim) => {
                    let claim = usize::try_from(*claim).unwrap();
                    assert_eq!(*identity, theory.claims()[claim].identity);
                    let (sign, relation, items) = self.stated[claim].0;
                    ((sign, relation, items.to_vec()), Way::Claim(claim))
                }
                Step::Rule {
                    rule,
                    substitution,
                    premises,
                } => {
                    let rule = usize::try_from(*rule).unwrap();
                    assert_eq!(*identity, theory.rules()[rule].identity);
                    let item = |term: TermId| self.items.iter().position(|each| each.0 == term);
                    let (sign, relation, operands) = self.laws[rule].head;
                    let row = operands.iter().map(|&at| item(substitution[at]).unwrap());
                    let body = premises.iter();
                    let body = body.map(|&at| concluded[usize::try_from(at).unwrap()].clone());
                    let way = Way::Rule(rule, substitution.to_vec(), body.collect());
                    ((sign, relation, row.collect()), way)
                }
            };
            assert_eq!(way, self.way(&conclusion), "{conclusion:?}");
            concluded.push(conclusion);
        }
        assert_eq!(concluded.last(), Some(fact));
        self.least(fact)
    }
}

/// `a` is below `d` through `b` and through `c` in the survey, and the
/// audit closes the two paths into cycles and repeats `lt(a, b)`.
const DIAMOND: [Statement; 6] = [
    FACTS[0],
    (
        (Sign::Positive, Relation::Lt, &[1, 3]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Lt, &[0, 2]),
        false,
        Force::Asserted,
    ),
    FACTS[2],
    FACTS[3],
    (
        (Sign::Positive, Relation::Lt, &[0, 1]),
        true,
        Force::Asserted,
    ),
];

/// `a` chains to `d` through `b` by a stated second half and through `c` by
/// two derived halves, and `d` chains to `a` through the same two items
/// with their parts exchanged.
const EXCHANGED: [Statement; 8] = [
    (
        (Sign::Positive, Relation::Lt, &[0, 1]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Chain, &[1, 3]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Lt, &[0, 2]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Lt, &[2, 3]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Lt, &[3, 2]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Chain, &[2, 0]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Lt, &[3, 1]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Lt, &[1, 0]),
        false,
        Force::Asserted,
    ),
];

/// Asks every question of `LINE` under every scope selection and compares
/// each explanation with the reference. Returns the greatest height and how
/// often each part of the tie rule decided.
fn compared(laws: &[&Law], stated: &[Statement]) -> (u32, [usize; 3]) {
    let stated = chosen(stated, usize::MAX);
    let (theory, queries) = generated(laws, &stated, &LINE);
    let (mut highest, mut ties) = (0, [0; 3]);
    for scopes in SELECTIONS {
        let known = consequences(laws, &stated, scopes, LINE.items);
        let mut reference = Reference::new(&theory, laws, &stated, scopes, LINE.items);
        for (&query, (relation, items)) in queries.iter().zip(questions(&LINE)) {
            let request = asked(query, scopes, WIDE.steps);
            let report = explain(&theory, &request, None);
            assert_eq!(report.evaluation, Evaluation::Completed);
            let mut holds = Vec::new();
            for (sign, evidence) in [
                (Sign::Positive, report.proof),
                (Sign::Negative, report.counterproof),
            ] {
                let fact = (sign, relation, items.clone());
                holds.push(known.contains(&fact));
                assert_eq!(evidence.is_some(), known.contains(&fact), "{fact:?}");
                if evidence.is_none() {
                    continue;
                }
                let judged = height(&theory, &request, evidence.as_ref());
                let least = reference.compare(&explanation(evidence), &fact);
                assert_eq!(judged, Some(least), "{fact:?} in {scopes:?}");
                highest = highest.max(least);
            }
            assert_eq!(report.countermodel.is_some(), holds != [true, true]);
        }
        for (sum, decided) in ties.iter_mut().zip(reference.ties) {
            *sum += decided;
        }
    }
    (highest, ties)
}

/// INVARIANT: on every question of every scope selection over theories of
/// four items, each explanation has the least height a reference finds that
/// tries every derivation, the checker establishes that height, and each
/// step is the one the documented tie rule takes. The first theory has all
/// nine rules, by which relations read their own conclusions and each
/// other's. The others extend a chain by a rule with two `chain` literals,
/// alone and beside the rule that adds one comparison, over the line and
/// over two paths of one length. In the last theory two ways differ in
/// whether the later premise is of the height below too. Each part of the
/// tie rule decides somewhere: the rule, the place of the premise of the
/// height below and the rows. A question without a derivation has a countermodel and no
/// explanation. An evaluator that breaks a tie by the first way it finds,
/// or by the rows before the place, fails on the step.
#[test]
fn every_explanation_has_the_height_and_the_steps_of_an_exhaustive_reference() {
    let cases = [
        (usize::MAX, &FACTS[..]),
        (0b1000_0001, &FACTS[..]),
        (0b1000_0011, &DIAMOND[..]),
        (0b1000_0001, &DIAMOND[..]),
        (0b0000_0011, &DIAMOND[..]),
        (0b1000_0001, &EXCHANGED[..]),
    ];
    let (mut highest, mut ties) = (0, [0; 3]);
    for (mask, stated) in cases {
        let (most, decided) = compared(&chosen(&RULES, mask), stated);
        highest = highest.max(most);
        for (sum, decided) in ties.iter_mut().zip(decided) {
            *sum += decided;
        }
    }
    assert!(highest >= 4, "the greatest height is {highest}");
    assert!(ties.iter().all(|&decided| decided > 0), "{ties:?}");
}

/// gt(X, Z) when chain(X, Y) and chain(Y, Z)
const JOINED: Law = Law {
    variables: 3,
    body: &[
        (Sign::Positive, Relation::Chain, &[0, 1]),
        (Sign::Positive, Relation::Chain, &[1, 2]),
    ],
    head: (Sign::Positive, Relation::Gt, &[0, 2]),
};

/// INVARIANT: the tie rule holds for a rule whose premises are all of a
/// lower stratum. `gt(a, d)` follows through `b` from premises of heights
/// one and zero and through `c` from two of height one, and `gt(d, a)`
/// follows through the same items with their parts exchanged. The place of
/// the last premise of the height below decides both, and the order of the
/// two items decides neither. An evaluation by height that read the facts
/// of a lower stratum as settled would take both through one item.
#[test]
fn a_tie_between_premises_of_a_lower_stratum_follows_the_tie_rule() {
    let (highest, ties) = compared(&[&RULES[0], &JOINED], &EXCHANGED);
    assert_eq!(highest, 2);
    assert!(ties[1] > 0, "{ties:?}");
}

/// The line `a < b < c < d` in the survey, and `chain(a, c)` in the audit.
const SHORTCUT: [Statement; 4] = [
    FACTS[0],
    FACTS[1],
    FACTS[2],
    (
        (Sign::Positive, Relation::Chain, &[0, 2]),
        true,
        Force::Asserted,
    ),
];

/// INVARIANT: after a scope leaves, an explanation is the one a fresh
/// attempt gives under the scopes that stay, whatever attempts came before.
/// `chain(a, d)` has height one through the `chain` fact of the audit and
/// keeps a derivation of height three along the line when the audit leaves.
/// An answer that reused the heights of the wider selection, or kept a
/// derivation from it, would fail.
#[test]
fn a_longer_proof_that_survives_a_withdrawal_is_explained_at_its_own_height() {
    let (laws, stated) = (chosen(&RULES, 0b11), chosen(&SHORTCUT, usize::MAX));
    let (theory, queries) = generated(&laws, &stated, &CHAINS);
    let both = asked(queries[FAR], &["survey", "audit"], WIDE.steps);
    let survey = asked(queries[FAR], &["survey"], WIDE.steps);
    let before = explain(&theory, &both, None);
    assert_eq!(height(&theory, &both, before.proof.as_ref()), Some(1));

    let fresh = explain(&theory, &survey, None);
    let after = explain(&theory, &survey, Some(continued(before.continuation)));
    assert_eq!(height(&theory, &survey, after.proof.as_ref()), Some(3));
    assert_eq!(after.proof, fresh.proof);
    let returned = explain(&theory, &both, Some(continued(after.continuation)));
    assert_eq!(returned.proof, before.proof);

    // The derivation the audit supports is stale in the survey.
    let stale = Mismatch::Scope { step: 0 };
    let evidence = before.proof.unwrap();
    assert_eq!(refused(&theory, &survey, &evidence), stale);
    // The survey's derivation stands under both scopes and is not lowest.
    let evidence = fresh.proof.unwrap();
    let unread = Mismatch::Base { claim: 3 };
    assert_eq!(refused(&theory, &both, &evidence), unread);
}

/// INVARIANT: a walk through the scope selections gives each question of a
/// recursive theory the explanations and the countermodel of a fresh
/// attempt. When the audit leaves, the cycle it closed loses its only base
/// support: `top(a)` has no derivation, and a checked countermodel and not
/// the failed search says that it does not follow. `lt(d, a)` loses its
/// support and stays opposed by a derivation that rests on the survey
/// alone. A withdrawal that let facts of a cycle support each other would
/// explain `top(a)` still.
#[test]
fn a_cycle_without_its_base_is_not_explained_and_opposition_stands_alone() {
    let (laws, stated) = (chosen(&RULES, usize::MAX), chosen(&FACTS, usize::MAX));
    let (theory, queries) = generated(&laws, &stated, &LINE);
    let top = queries[place(Relation::Top, &[0])];
    let closing = queries[place(Relation::Lt, &[3, 0])];
    for query in [top, closing] {
        let request = |selection: usize| asked(query, SELECTIONS[selection], WIDE.steps);
        let fresh = [0, 1, 2].map(|selection| explain(&theory, &request(selection), None));
        let mut held = Some(continued(
            fresh[2]
                .continuation
                .as_ref()
                .map(|c| c.try_clone().unwrap()),
        ));
        for selection in [0, 2, 1, 0] {
            let report = explain(&theory, &request(selection), held);
            let expected = &fresh[selection];
            assert_eq!(report.information, expected.information);
            assert_eq!(report.proof, expected.proof);
            assert_eq!(report.counterproof, expected.counterproof);
            assert_eq!(report.countermodel, expected.countermodel);
            held = Some(continued(report.continuation));
        }
        let [survey, _, both] = fresh;
        let answers = (both.information, survey.information);
        assert_eq!((both.proof.is_some(), survey.proof), (true, None));
        let model = survey.countermodel.unwrap();
        let judgment = engine().verify(&theory, &request(0), &model).unwrap();
        assert_eq!(judgment.supported(), Some(false));
        assert_eq!(judgment.height(), None);
        if query == top {
            assert_eq!(answers, (Information::Supported, Information::Neither));
        } else {
            assert_eq!(answers, (Information::Both, Information::Opposed));
            let judgment = engine().verify(&theory, &request(0), &survey.counterproof.unwrap());
            let judgment = judgment.unwrap();
            assert_eq!(judgment.finding(), Finding::Holds(Sign::Negative));
            assert!(judgment.height().is_some_and(|height| height > 0));
        }
    }
}

/// Five items and the relation the higher stratum concludes.
const ABOVE: Frame = Frame {
    items: 5,
    relations: &[(Relation::Gt, 2)],
};

/// gt(X, Y) when chain(X, Y)
const LIFTED: Law = Law {
    variables: 2,
    body: &[(Sign::Positive, Relation::Chain, &[0, 1])],
    head: (Sign::Positive, Relation::Gt, &[0, 1]),
};

/// gt(X, Z) when gt(X, Y) and not lt(Y, Z)
const STEPPED: Law = Law {
    variables: 3,
    body: &[
        (Sign::Positive, Relation::Gt, &[0, 1]),
        (Sign::Negative, Relation::Lt, &[1, 2]),
    ],
    head: (Sign::Positive, Relation::Gt, &[0, 2]),
};

/// The line from `a` to `e`, `gt(a, b)`, and the steps from `b` to `e` by
/// which `gt` extends itself.
const LAYERED: [Statement; 8] = [
    FACTS[0],
    FACTS[1],
    FACTS[2],
    (
        (Sign::Positive, Relation::Lt, &[3, 4]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Gt, &[0, 1]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Negative, Relation::Lt, &[1, 2]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Negative, Relation::Lt, &[2, 3]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Negative, Relation::Lt, &[3, 4]),
        false,
        Force::Asserted,
    ),
];

/// The height of a derivation, from its premises alone.
fn depth(steps: &[Step]) -> u32 {
    let mut heights: Vec<u32> = Vec::new();
    for step in steps {
        heights.push(match step {
            Step::Claim(_) => 0,
            Step::Rule { premises, .. } => {
                let under = premises.iter();
                let under = under.map(|&at| heights[usize::try_from(at).unwrap()]);
                1 + under.max().unwrap()
            }
        });
    }
    *heights.last().unwrap()
}

/// INVARIANT: a derivation the checker accepts is not accepted as lowest
/// when a lower one exists. The strata settle `chain` before `gt` reads it,
/// so the search keeps `gt(a, e)` from `chain(a, e)` in the first commit of
/// `gt`, at height five. Three steps from the stated `gt(a, b)` give height
/// three, three commits later. That defeats an evaluator that takes the
/// order of its commits for heights. Presented as lowest, the kept
/// derivation is refused with the levels of the lower one, which are too
/// few, and with the exact levels of every literal below its own height,
/// which show the lower one. Without them it proves that `gt(a, e)`
/// follows and establishes no height.
#[test]
fn a_kept_derivation_above_the_least_height_is_refused_as_lowest() {
    let laws = [&RULES[0], &RULES[1], &LIFTED, &STEPPED];
    let stated = chosen(&LAYERED, usize::MAX);
    let (theory, queries) = generated(&laws, &stated, &ABOVE);
    let request = asked(queries[4], &["survey"], WIDE.steps);
    let kept = investigate(&theory, &request).proof.unwrap();
    assert_eq!(height(&theory, &request, Some(&kept)), None);
    let Body::Derivation(derivation) = kept.body else {
        panic!("an attempt that explains nothing returned an explanation");
    };
    assert_eq!(depth(&derivation.steps), 5);

    let report = explain(&theory, &request, None);
    assert_eq!(height(&theory, &request, report.proof.as_ref()), Some(3));
    let lowest = explanation(report.proof);
    assert_eq!(depth(&lowest.derivation.steps), 3);

    let identity = |step: &Step| match step {
        Step::Claim(claim) => theory.claims()[usize::try_from(*claim).unwrap()].identity,
        Step::Rule { rule, .. } => theory.rules()[usize::try_from(*rule).unwrap()].identity,
    };
    let mut posed = Explanation {
        identities: derivation.steps.iter().map(identity).collect(),
        derivation,
        levels: lowest.levels,
    };
    let short = Mismatch::Levels {
        expected: 4,
        found: 2,
    };
    let evidence = presented(&theory, posed.clone());
    assert_eq!(refused(&theory, &request, &evidence), short);

    let mut reference = Reference::new(&theory, &laws, &stated, &["survey"], ABOVE.items);
    let mut levels: Vec<Vec<Table>> = (0..4).map(|_| Vec::new()).collect();
    for fact in consequences(&laws, &stated, &["survey"], ABOVE.items) {
        let least = usize::try_from(reference.least(&fact)).unwrap();
        let (sign, relation, row) = fact;
        let heads = |rule: usize| theory.rules()[rule].head[0].relation;
        let relation = match relation {
            Relation::Lt => theory.claims()[0].content.relation,
            Relation::Chain => heads(0),
            _ => heads(2),
        };
        let row: Box<[TermId]> = row.iter().map(|&item| reference.items[item].0).collect();
        if let Some(level) = levels.get_mut(least) {
            level.push(Table {
                sign,
                relation,
                rows: [row].into(),
            });
        }
    }
    posed.levels = levels.into_iter().map(Vec::into_boxed_slice).collect();
    let evidence = presented(&theory, posed);
    let lower = Mismatch::Lower { height: 3 };
    assert_eq!(refused(&theory, &request, &evidence), lower);
}

/// The mismatch that refuses the survey's explanation of a chain from `a`
/// under both scopes, where the last statement is one of the audit and
/// gives the question the height `least`. Each entry of `added` puts the
/// operands of that statement as a row of a relation at a level, so that
/// the claim and what follows from it are where closed levels need them.
fn overtaken(
    stated: &[Statement],
    to: usize,
    (high, least): (u32, u32),
    added: &[(usize, Relation)],
) -> Mismatch {
    let stated = chosen(stated, usize::MAX);
    let (theory, queries) = generated(&chosen(&RULES, 0b11), &stated, &CHAINS);
    let survey = asked(queries[to], &["survey"], WIDE.steps);
    let both = asked(queries[to], &["survey", "audit"], WIDE.steps);
    let proof = explain(&theory, &survey, None).proof;
    assert_eq!(height(&theory, &survey, proof.as_ref()), Some(high));
    let lower = explain(&theory, &both, None).proof;
    assert_eq!(height(&theory, &both, lower.as_ref()), Some(least));

    let mut posed = explanation(proof);
    for &(level, relation) in added {
        let relation = match relation {
            Relation::Lt => theory.rules()[0].body[0].relation,
            _ => theory.rules()[0].head[0].relation,
        };
        let mut tables = posed.levels[level].to_vec();
        tables.push(Table {
            sign: Sign::Positive,
            relation,
            rows: [operands(&theory, stated.len() - 1).into()].into(),
        });
        posed.levels[level] = tables.into();
    }
    refused(&theory, &both, &presented(&theory, posed))
}

/// BOUNDARY: a derivation one above the least height is refused though its
/// levels hold every claim and are closed below the last. `chain(a, d)` has
/// height three along the line and height two through the audit's
/// `lt(b, d)`, by a rule body that reads `chain(a, b)` at the last level. A
/// checker that stopped one level short for the rules of the question, as
/// it may for every other rule, would accept height three as the least.
#[test]
fn a_derivation_one_above_the_least_height_is_refused_as_lowest() {
    let across = (
        (Sign::Positive, Relation::Lt, &[1, 3][..]),
        true,
        Force::Asserted,
    );
    let stated = [FACTS[0], FACTS[1], FACTS[2], across];
    let added = [(0, Relation::Lt), (1, Relation::Chain)];
    let lower = Mismatch::Lower { height: 2 };
    assert_eq!(overtaken(&stated, FAR, (3, 2), &added), lower);
}

/// INVARIANT: a derivation by rules is refused as lowest when a claim in
/// force states the question, also when the levels hold that claim at level
/// zero. A checker that only looked each claim up in the levels would
/// accept height two for a stated `chain(a, c)`.
#[test]
fn a_derivation_of_a_stated_question_is_refused_though_the_levels_hold_the_claim() {
    let stated = [FACTS[0], FACTS[1], SHORTCUT[3]];
    let lower = Mismatch::Lower { height: 0 };
    let added = [(0, Relation::Chain)];
    assert_eq!(overtaken(&stated, 2, (2, 0), &added), lower);
}

/// BOUNDARY: a derivation of height one carries no level, and a claim in
/// force that states the question still refuses it as lowest. A checker
/// that read the claims only against levels would accept height one for a
/// stated `chain(a, b)`.
#[test]
fn a_derivation_of_height_one_is_refused_when_a_claim_states_the_question() {
    let lower = Mismatch::Lower { height: 0 };
    assert_eq!(overtaken(&[FACTS[0], FACTS[5]], 1, (1, 0), &[]), lower);
}

/// A chain along a line in the survey that also denies `lt(c, d)`, with the
/// request about `chain(a, d)` and its explanation of height three.
fn denied() -> (PreparedTheory, Request, Explanation) {
    let mut stated = chosen(&FACTS, 0b111);
    stated.push(&LAYERED[6]);
    let (theory, queries) = generated(&chosen(&RULES, 0b11), &stated, &CHAINS);
    let request = asked(queries[FAR], &["survey"], WIDE.steps);
    let lowest = explanation(explain(&theory, &request, None).proof);
    let evidence = presented(&theory, lowest.clone());
    assert_eq!(height(&theory, &request, Some(&evidence)), Some(3));
    (theory, request, lowest)
}

/// INVARIANT: an explanation whose derivation is damaged is refused as the
/// derivation alone would be, and one that names another claim or rule than
/// its step uses is refused at that step: evidence about another snapshot,
/// a premise of the opposite sign, a step under another rule, the identity
/// of another rule, and an identity too few or too many. The last two have
/// no content identity either.
#[test]
fn an_explanation_with_a_damaged_step_is_refused() {
    let (theory, request, lowest) = denied();
    let refusal = |explanation: &Explanation| {
        let evidence = presented(&theory, explanation.clone());
        refused(&theory, &request, &evidence)
    };
    let (other, _) = generated(&chosen(&RULES, 0b11), &chosen(&FACTS, 0b11), &CHAINS);
    let foreign = Mismatch::Snapshot {
        expected: theory.snapshot(),
        found: other.snapshot(),
    };
    let evidence = presented(&other, lowest.clone());
    assert_eq!(refused(&theory, &request, &evidence), foreign);

    let steps = lowest.derivation.steps.len();
    let last = u32::try_from(steps - 1).unwrap();
    let mut damaged = lowest.clone();
    let line = |step: &Step| *step == Step::Claim(2);
    let place = lowest.derivation.steps.iter().position(line).unwrap();
    damaged.derivation.steps[place] = Step::Claim(3);
    let misread = Mismatch::Premise {
        step: last,
        port: 1,
    };
    assert_eq!(refusal(&damaged), misread);

    let mut damaged = lowest.clone();
    let Step::Rule { rule, .. } = &mut damaged.derivation.steps[steps - 1] else {
        panic!("the derivation ends with a claim");
    };
    assert_eq!(*rule, 1);
    *rule = 0;
    let ill = Mismatch::Substitution {
        step: last,
        expected: 2,
        found: 3,
    };
    assert_eq!(refusal(&damaged), ill);

    let mut renamed = lowest.identities.to_vec();
    renamed[steps - 1] = theory.rules()[0].identity;
    let mut longer = lowest.identities.to_vec();
    longer.push(theory.rules()[1].identity);
    let shorter = lowest.identities[..steps - 1].to_vec();
    for (identities, step) in [(renamed, last), (longer, last + 1), (shorter, last)] {
        let damaged = Explanation {
            identities: identities.into(),
            ..lowest.clone()
        };
        let unnamed = Mismatch::Identity { step };
        assert_eq!(refusal(&damaged), unnamed);
        let evidence = presented(&theory, damaged);
        assert_eq!(evidence.identity(&theory), Err(unnamed));
    }
}

/// INVARIANT: an explanation is refused when its levels do not show that no
/// derivation is lower. That holds for a level too few or too many, for
/// each single row that is missing, for a claim above level zero, for a
/// table under the opposite sign and for a derived literal above the level
/// after its rule body. The last is the damage that would let a higher
/// derivation of a later literal pass. A checker that only compared the
/// number of levels with the height would accept most of these.
#[test]
fn an_explanation_with_damaged_levels_is_refused() {
    let (theory, request, lowest) = denied();
    let refusal = |levels: Vec<Vec<Table>>| {
        let levels = levels.into_iter().map(Vec::into_boxed_slice).collect();
        let damaged = Explanation {
            levels,
            ..lowest.clone()
        };
        let evidence = presented(&theory, damaged);
        let whole = presented(&theory, lowest.clone());
        assert_ne!(evidence.identity(&theory), whole.identity(&theory));
        refused(&theory, &request, &evidence)
    };
    let whole: Vec<Vec<Table>> = lowest.levels.iter().map(|level| level.to_vec()).collect();
    let rows = |level: usize| whole[level].iter().map(|table| table.rows.len());
    assert_eq!((rows(0).sum(), rows(1).sum()), (3_usize, 3_usize));

    let counted = |found| Mismatch::Levels { expected: 2, found };
    assert_eq!(refusal(whole[..1].to_vec()), counted(1));
    let mut longer = whole.clone();
    longer.push(whole[1].clone());
    assert_eq!(refusal(longer), counted(3));

    for (level, tables) in whole.iter().enumerate() {
        for row in 0..tables[0].rows.len() {
            let mut missing = whole.clone();
            let mut kept = tables[0].rows.to_vec();
            kept.remove(row);
            missing[level][0].rows = kept.into();
            let open = match refusal(missing) {
                Mismatch::Base { .. } => 0,
                Mismatch::Level { rule: 0 } => 1,
                other => panic!("a missing row was refused as {other:?}"),
            };
            assert_eq!(open, level);
        }
    }

    let mut raised = whole.clone();
    let stated = raised[0].remove(0);
    raised[1].push(stated);
    assert_eq!(refusal(raised), Mismatch::Base { claim: 0 });
    let mut opposite = whole.clone();
    opposite[0][0].sign = Sign::Negative;
    assert_eq!(refusal(opposite), Mismatch::Base { claim: 0 });

    // One height more: `chain` facts of level one moved to level two.
    let laws = [&RULES[0], &RULES[1], &LIFTED];
    let stated = chosen(&FACTS, 0b111);
    let (theory, queries) = generated(&laws, &stated, &LIFTS);
    let request = asked(queries[FAR], &["survey"], WIDE.steps);
    let mut damaged = explanation(explain(&theory, &request, None).proof);
    assert_eq!(damaged.levels.len(), 3);
    let mut levels = damaged.levels.to_vec();
    let moved = core::mem::take(&mut levels[1]);
    let mut above = levels[2].to_vec();
    above.extend(moved);
    levels[2] = above.into();
    damaged.levels = levels.into();
    let evidence = presented(&theory, damaged);
    let open = Mismatch::Level { rule: 0 };
    assert_eq!(refused(&theory, &request, &evidence), open);
}

/// Four items and the relation that lifts a chain.
const LIFTS: Frame = Frame {
    items: 4,
    relations: &[(Relation::Gt, 2)],
};

/// INVARIANT: an attempt that explains takes the steps of the search
/// without change and charges the evaluation by height, the levels and
/// their check to the evidence and the checking. Under every lower ceiling
/// it stops with a typed stop, reports no evidence and decides nothing, and
/// the attempt resumed from it ends with the same explanation. A question
/// without a derivation costs no evaluation by height.
#[test]
fn an_explanation_is_charged_and_stops_at_every_ceiling_below_its_work() {
    let (laws, stated) = (chosen(&RULES, 0b11), chosen(&FACTS, 0b111));
    let (theory, queries) = generated(&laws, &stated, &CHAINS);
    let request = asked(queries[FAR], &["survey"], WIDE.steps);
    let kept = investigate(&theory, &request).attempt.unwrap().spend;
    let whole = explain(&theory, &request, None);
    let spend = whole.attempt.unwrap().spend;
    assert_eq!((spend.reading, spend.search), (kept.reading, kept.search));
    assert!(spend.evidence > kept.evidence && spend.checking > kept.checking);
    for steps in 0..spend.work().steps {
        let stopped = explain(&theory, &capped(&request, steps), None);
        let ended = matches!(
            stopped.evaluation,
            Evaluation::Stopped(Stop::BudgetExhausted(_))
        );
        assert!(ended, "a ceiling of {steps} steps did not stop the attempt");
        assert_eq!(stopped.information, Information::Undetermined);
        assert_eq!((stopped.proof, stopped.countermodel), (None, None));
        let report = explain(&theory, &request, Some(continued(stopped.continuation)));
        assert_eq!(report.proof, whole.proof);
    }

    let request = asked(queries[BACK], &["survey"], WIDE.steps);
    let plain = investigate(&theory, &request);
    let asked = explain(&theory, &request, None);
    assert_eq!(asked.countermodel, plain.countermodel);
    assert_eq!(asked.attempt.unwrap().spend, plain.attempt.unwrap().spend);
}

/// A chain beside a relation `b` that gains no row. The last two rules each
/// join `b` with itself.
const IDLE: [&str; 5] = [
    "s x y > t x y",
    "t x y, s y z > t x z",
    "t x y, stop x > b x y",
    "b x y, b y z > t x z",
    "b x y, b y z > t z x",
];

/// The search and the evidence steps that one more link of a chain takes,
/// and so one more commit, beside a number of rows of the idle relation.
fn commit(rules: &[&str], beside: usize) -> [u64; 2] {
    let spent = |links: usize| {
        let link = |at: usize| format!("s n{at} n{}", at + 1);
        let pair = |at: usize| format!("b l{at} r{at}");
        let facts: Vec<String> = (0..links).map(link).chain((0..beside).map(pair)).collect();
        let facts: Vec<&str> = facts.iter().map(String::as_str).collect();
        let (theory, queries) = stated(rules, &facts, &[&format!("t n0 n{links}")]);
        let request = asked(queries[0], &["survey"], WIDE.steps);
        let report = explain(&theory, &request, None);
        assert_eq!(report.information, Information::Supported);
        let spend = report.attempt.unwrap().spend;
        [spend.search, spend.evidence]
    };
    let (short, long) = (spent(12), spent(13));
    [long[0] - short[0], long[1] - short[1]]
}

/// INVARIANT: an application of a rule whose newest relation gained no row
/// in the last commit reads no row. The last rule joins a relation with
/// itself that no commit adds to and that no join of the chain reads. One
/// more commit therefore costs the same whether that relation holds one row
/// or many, in the search and in the evaluation by height. An evaluation
/// that applied the rule in every commit would read all of its rows once
/// more.
#[test]
fn a_commit_joins_no_relation_that_gained_no_row() {
    assert_eq!(commit(&IDLE[..4], 96), commit(&IDLE[..4], 1));
}

/// INVARIANT: an application that is left out costs one step, in the search
/// and in the evaluation by height. A commit spends one step on each rule.
/// A second rule that joins the idle relation has two literals over it, so
/// each commit spends that step and leaves out two applications more. An
/// evaluation that left them out unmetered would do work in the number of
/// rules that no ceiling sees.
#[test]
fn an_application_that_is_left_out_costs_one_step() {
    let (one, two) = (commit(&IDLE[..4], 1), commit(&IDLE, 1));
    let (rule, left_out) = (1, 2);
    assert_eq!(two, one.map(|steps| steps + rule + left_out));
}
