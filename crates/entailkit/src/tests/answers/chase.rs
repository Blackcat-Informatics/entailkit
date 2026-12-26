// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Existential rules: the certificate that their chase ends.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use entailkit_chase::certify;
use entailkit_kernel::{Refusal, Terminating, check_termination};
use entailkit_session::Ledger;

use super::super::Order;
use super::{GRANTED, asked, investigate, prepared};
use crate::{
    Cancellation, Completeness, Evaluation, Information, Literal, Mismatch, Position, Premise,
    PreparedTheory, QueryRef, Rank, Sign, TermRef, TerminationCertificate, Uncertain, Unsupported,
    VariableRef,
};

/// A draft written as text. An atom is a relation and its operands, as in
/// `p a` and `r x y`, and `-` before the relation is the negative sign. The
/// letters from `u` on are variables and the others constants. A rule is
/// `body > head`, each a list of atoms with commas. A variable of a head
/// that its body lacks is existential.
struct Text {
    order: Order,
    relations: BTreeMap<Box<str>, TermRef>,
    constants: BTreeMap<Box<str>, TermRef>,
}

impl Text {
    fn new() -> Self {
        Self {
            order: Order::new(),
            relations: BTreeMap::new(),
            constants: BTreeMap::new(),
        }
    }

    fn relation(&mut self, name: &str, arity: usize) -> TermRef {
        let draft = &mut self.order.draft;
        let mut ty = draft.prop().unwrap();
        for _ in 0..arity {
            ty = draft.arrow(self.order.item, ty).unwrap();
        }
        *self.relations.entry(name.into()).or_insert_with(|| {
            let symbol = draft.symbol(name, ty).unwrap();
            draft.constant(symbol).unwrap()
        })
    }

    fn atom(&mut self, text: &str, variables: &BTreeMap<&str, TermRef>) -> Literal {
        let text = text.trim();
        let positive = text.trim_start_matches('-');
        let mut words = positive.split(' ');
        let name = words.next().unwrap();
        let mut operands = Vec::new();
        for word in words {
            let constant = self.constants.get(word);
            let known = variables.get(word).or(constant).copied();
            operands.push(known.unwrap_or_else(|| {
                let term = self.order.individual(word);
                self.constants.insert(word.into(), term);
                term
            }));
        }
        let relation = self.relation(name, operands.len());
        let atom = self.order.draft.apply(relation, &operands).unwrap();
        if positive == text {
            Literal::positive(atom)
        } else {
            Literal::negative(atom)
        }
    }

    fn rule(&mut self, text: &str) {
        let (body, head) = text.split_once('>').unwrap();
        let mut variables = BTreeMap::new();
        let mut listed = |order: &mut Order, part: &str| -> Vec<VariableRef> {
            let mut new = Vec::new();
            for word in part.split([' ', ',']).filter(|&word| variable(word)) {
                if !variables.contains_key(word) {
                    let (reference, term) = order.variable(word);
                    variables.insert(alloc::string::String::from(word), term);
                    new.push(reference);
                }
            }
            new
        };
        let universals = listed(&mut self.order, body);
        let existentials = listed(&mut self.order, head);
        let names = variables.iter().map(|(name, &term)| (name.as_str(), term));
        let names: BTreeMap<&str, TermRef> = names.collect();
        let mut atoms = |part: &str| -> Vec<Literal> {
            let listed = part.split(',').filter(|atom| !atom.trim().is_empty());
            listed.map(|atom| self.atom(atom, &names)).collect()
        };
        let body: Vec<Premise> = atoms(body).into_iter().map(Premise::Literal).collect();
        let head = atoms(head);
        let draft = &mut self.order.draft;
        draft
            .clause(&universals, &existentials, &body, &[&head])
            .unwrap();
    }

    fn fact(&mut self, text: &str) {
        let content = self.atom(text, &BTreeMap::new());
        let (survey, force) = (self.order.survey, crate::Force::Asserted);
        let source = crate::SourceRef::new("record-1");
        self.order
            .draft
            .claim(content, survey, force, source)
            .unwrap();
    }

    fn query(&mut self, text: &str) -> QueryRef {
        let atom = self.atom(text, &BTreeMap::new()).atom;
        self.order.draft.query(atom).unwrap()
    }
}

fn variable(word: &str) -> bool {
    word.len() == 1 && word >= "u"
}

fn stated(rules: &[&str], facts: &[&str], questions: &[&str]) -> (PreparedTheory, Vec<QueryRef>) {
    let mut text = Text::new();
    for rule in rules {
        text.rule(rule);
    }
    for fact in facts {
        text.fact(fact);
    }
    let queries = questions.iter().map(|question| text.query(question));
    let queries = queries.collect();
    (prepared(&text.order), queries)
}

fn ledger() -> Ledger {
    Ledger::new(GRANTED.steps, &Cancellation::new())
}

/// The certificate the analysis finds for some rules.
fn certified(rules: &[&str]) -> (PreparedTheory, TerminationCertificate) {
    let (theory, _) = stated(rules, &[], &[]);
    let certificate = certify(&theory, &mut ledger()).unwrap();
    (theory, certificate)
}

fn terminating(
    theory: &PreparedTheory,
    certificate: &TerminationCertificate,
) -> Result<Terminating, Uncertain> {
    match check_termination(theory, certificate, &mut ledger()) {
        Ok(terminating) => Ok(terminating),
        Err(Refusal::Mismatch(Mismatch::Termination(fault))) => Err(fault),
        Err(other) => panic!("expected a fault of the certificate, found {other:?}"),
    }
}

/// INVARIANT: rules whose witnesses feed their own creation are refused
/// before any pass and with no claim that a chase diverges. An engine that
/// tried them would spend its ceiling and report a stop.
#[test]
fn an_uncertified_theory_is_refused_before_any_pass() {
    let (theory, queries) = stated(&["r x y > r y z"], &["r a b"], &["r b a"]);
    let report = investigate(&theory, &asked(queries[0], &["survey"], GRANTED.steps));
    let part = Unsupported::Uncertified { rule: 0 };
    assert_eq!(report.evaluation, Evaluation::Unsupported(part));
    assert_eq!(report.information, Information::NotEvaluated);
    assert_eq!(report.completeness, Completeness::Unknown);
    assert_eq!(report.continuation, None);
    let spend = report.attempt.unwrap().spend;
    assert_eq!((spend.search, spend.evidence), (0, 0));
    let text = alloc::format!("{part}");
    assert!(text.contains("termination is not certified"));
    assert!(!text.contains("diverge") && !text.contains("infinite"));
}

/// INVARIANT: a certificate is about all the rules together. Two rules that
/// end apart feed each other together, so the union has no certificate and
/// the kernel refuses that of each part for it, also when the certificate is
/// made to name the union. A check of a slice of the rules would accept one.
#[test]
fn a_certificate_does_not_compose() {
    let parts = ["p x > r x y", "r x y > p y"];
    let (union, _) = stated(&parts, &[], &[]);
    let refused = certify(&union, &mut ledger());
    let part = Unsupported::Uncertified { rule: 0 };
    assert_eq!(refused, Err(part.into()));
    for part in parts {
        let (theory, mut certificate) = certified(&[part]);
        let terminating_alone = terminating(&theory, &certificate).unwrap();
        assert_eq!(terminating_alone.program(), theory.program());
        // The union holds its own terms, so the check reads the program
        // identity before a position.
        let refused = terminating(&union, &certificate);
        assert!(matches!(refused, Err(Uncertain::Program { .. })));
        certificate.program = union.program();
        assert!(terminating(&union, &certificate).is_err());
    }
}

/// INVARIANT: a position is refined by the constants beside it. A witness
/// written beside `b` is not read beside `a`, and with one constant in both
/// places the rules are refused.
#[test]
fn constants_part_the_positions_of_a_slot() {
    let (theory, certificate) = certified(&["r x a > r y b, s x y"]);
    assert!(terminating(&theory, &certificate).is_ok());
    let (theory, _) = stated(&["r x a > r y a, s x y"], &[], &[]);
    let part = Unsupported::Uncertified { rule: 0 };
    assert_eq!(certify(&theory, &mut ledger()), Err(part.into()));
}

/// INVARIANT: the kernel rereads every obligation of a certificate. Each
/// forgery changes one part of a certificate that is accepted, and a check
/// that skipped that part would accept it.
#[test]
fn a_forged_certificate_is_refused() {
    let rules = ["p x > r x y", "r x y > q y", "q x > s x x"];
    let (theory, certificate) = certified(&rules);
    assert!(terminating(&theory, &certificate).is_ok());
    let forged = |change: &dyn Fn(&mut TerminationCertificate)| {
        let mut forged = certificate.clone();
        change(&mut forged);
        assert_ne!(forged, certificate);
        terminating(&theory, &forged).unwrap_err()
    };

    let (other, _) = stated(&rules[..2], &[], &[]);
    let program = forged(&|forged| forged.program = other.program());
    let (expected, found) = (theory.program(), other.program());
    assert_eq!(program, Uncertain::Program { expected, found });
    let schedule = forged(&|forged| forged.schedule = "interleaved/v1".into());
    assert_eq!(schedule, Uncertain::Schedule);
    let law = forged(&|forged| forged.law += 1);
    assert!(matches!(law, Uncertain::Law { .. }));
    let source = forged(&|forged| forged.sources = [theory.snapshot()].into());
    assert_eq!(source, Uncertain::Source);

    // The created position of the first rule, in the second slot of `r`.
    let head = theory.rules()[0].head[0].relation;
    let created = |entry: &&mut Rank| entry.position.relation == head && entry.position.slot == 1;
    let lowered = forged(&|forged| forged.ranks.iter_mut().find(created).unwrap().rank = 0);
    assert_eq!(lowered, Uncertain::Order { rule: 0 });
    let raised = forged(&|forged| forged.ranks.iter_mut().find(created).unwrap().rank = 9);
    assert_eq!(raised, Uncertain::Order { rule: 1 });
    let moved = forged(&|forged| {
        let entry = forged.ranks.iter_mut().find(created).unwrap();
        entry.position.sign = Sign::Negative;
    });
    assert_eq!(moved, Uncertain::Unranked { rule: 0 });
    let added = forged(&|forged| {
        let mut ranks = forged.ranks.to_vec();
        let position: Position = ranks[0].position.clone();
        ranks.push(Rank { position, rank: 0 });
        forged.ranks = ranks.into();
    });
    let entry = u32::try_from(certificate.ranks.len()).unwrap();
    assert_eq!(added, Uncertain::Position { entry });
}

/// INVARIANT: a value written beside one constant and read beside any other
/// operand keeps its rank. The two are different positions, so a check of
/// each rule alone would accept a lower rank where the value is read.
#[test]
fn a_rank_that_falls_from_a_write_to_a_read_is_refused() {
    let (theory, certificate) = certified(&["p x > r y a, s x y", "r x z > q x z"]);
    assert!(terminating(&theory, &certificate).is_ok());
    let mut forged = certificate;
    let read = theory.rules()[1].body[0].relation;
    let written = theory.rules()[1].head[0].relation;
    for entry in &mut forged.ranks {
        let position = &entry.position;
        let open = position.constants.iter().all(Option::is_none);
        if open && [read, written].contains(&position.relation) {
            entry.rank = 0;
        }
    }
    let refused = terminating(&theory, &forged);
    assert!(matches!(refused, Err(Uncertain::Flow { .. })));
}
