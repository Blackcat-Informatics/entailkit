// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Existential rules: the certificate that their chase ends, the closure of
//! the chase and its check.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_chase::certify;
use entailkit_datalog::{Instance, Passes};
use entailkit_evidence::{source_identity, witness_identity};
use entailkit_kernel::{Refusal, Terminating, check_termination};
use entailkit_session::Ledger;

use super::super::Order;
use super::{WIDE, asked, engine, investigate, prepared, refused};
use crate::{
    Amounts, Argument, Body, Bound, Cancellation, Chase, ChaseFault, ChaseRow, ChaseStep,
    ChaseTable, Completeness, Evaluation, Evidence, Finding, Information, Investigation, Literal,
    Mismatch, Position, Premise, PreparedTheory, QueryRef, Rank, Report, Request, SCHEDULE, Side,
    Sign, SignedAtom, Stop, SymbolId, SymbolRef, Term, TermId, TermRef, TerminationCertificate,
    Uncertain, Unsupported, Unverified, Value, VariableRef, Witness,
};

mod binding;
#[cfg(feature = "construction-exercise")]
mod construction;
mod criteria;
mod instance;
mod reference;
mod resume;

/// A draft written as text. An atom is a relation and its operands, as in
/// `p a` and `r x y`, and `-` before the relation is the negative sign. The
/// letters from `u` on are variables and the others constants. A rule is
/// `body > head`, each a list of atoms with commas. A variable of a head
/// that its body lacks is existential. With the construction
/// exercise an operand `(x.y.z)` builds the triple term of its three parts,
/// and `f(x.y.z)` is a function of that triple term.
pub(super) struct Text {
    pub(super) order: Order,
    relations: BTreeMap<Box<str>, (SymbolRef, TermRef)>,
    constants: BTreeMap<Box<str>, TermRef>,
    /// The symbol that builds a triple term, once a test declares it.
    #[cfg(feature = "construction-exercise")]
    constructor: Option<TermRef>,
}

impl Text {
    pub(super) fn new() -> Self {
        Self {
            order: Order::new(),
            relations: BTreeMap::new(),
            constants: BTreeMap::new(),
            #[cfg(feature = "construction-exercise")]
            constructor: None,
        }
    }

    fn relation(&mut self, name: &str, arity: usize) -> (SymbolRef, TermRef) {
        let draft = &mut self.order.draft;
        let mut ty = draft.prop().unwrap();
        for _ in 0..arity {
            ty = draft.arrow(self.order.item, ty).unwrap();
        }
        *self.relations.entry(name.into()).or_insert_with(|| {
            let symbol = draft.symbol(name, ty).unwrap();
            (symbol, draft.constant(symbol).unwrap())
        })
    }

    fn operand(&mut self, word: &str, variables: &BTreeMap<&str, TermRef>) -> TermRef {
        #[cfg(feature = "construction-exercise")]
        if let Some(inner) = word.strip_prefix('f').filter(|inner| !inner.is_empty()) {
            let inner = self.operand(inner, variables);
            let item = self.order.item;
            let draft = &mut self.order.draft;
            let ty = draft.arrow(item, item).unwrap();
            let function = draft.symbol("f", ty).unwrap();
            let function = draft.constant(function).unwrap();
            return draft.apply(function, &[inner]).unwrap();
        }
        #[cfg(feature = "construction-exercise")]
        if let Some(inner) = word
            .strip_prefix('(')
            .and_then(|inner| inner.strip_suffix(')'))
        {
            let mut depth = 0;
            let outer = |sign: char| {
                depth += i32::from(sign == '(') - i32::from(sign == ')');
                sign == '.' && depth == 0
            };
            let parts = inner.split(outer);
            let parts: Vec<TermRef> = parts.map(|part| self.operand(part, variables)).collect();
            let head = self.constructor.expect("a declared constructor");
            return self.order.draft.apply(head, &parts).unwrap();
        }
        let constant = self.constants.get(word);
        let known = variables.get(word).or(constant).copied();
        known.unwrap_or_else(|| {
            let term = self.order.individual(word);
            self.constants.insert(word.into(), term);
            term
        })
    }

    fn atom(&mut self, text: &str, variables: &BTreeMap<&str, TermRef>) -> Literal {
        let text = text.trim();
        let positive = text.trim_start_matches('-');
        let mut words = positive.split(' ');
        let name = words.next().unwrap();
        let mut operands = Vec::new();
        for word in words {
            operands.push(self.operand(word, variables));
        }
        let (_, relation) = self.relation(name, operands.len());
        let atom = self.order.draft.apply(relation, &operands).unwrap();
        if positive == text {
            Literal::positive(atom)
        } else {
            Literal::negative(atom)
        }
    }

    pub(super) fn rule(&mut self, text: &str) {
        let (body, head) = text.split_once('>').unwrap();
        let mut variables = BTreeMap::new();
        let mut listed = |order: &mut Order, part: &str| -> Vec<VariableRef> {
            let mut new = Vec::new();
            for word in part
                .split([' ', ',', '.', '(', ')'])
                .filter(|&word| variable(word))
            {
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

    pub(super) fn fact(&mut self, text: &str) {
        let content = self.atom(text, &BTreeMap::new());
        let (survey, force) = (self.order.survey, crate::Force::Asserted);
        let source = crate::SourceRef::new("record-1");
        self.order
            .draft
            .claim(content, survey, force, source)
            .unwrap();
    }

    pub(super) fn query(&mut self, text: &str) -> QueryRef {
        let atom = self.atom(text, &BTreeMap::new()).atom;
        self.order.draft.query(atom).unwrap()
    }
}

fn variable(word: &str) -> bool {
    word.len() == 1 && word >= "u"
}

pub(super) fn stated(
    rules: &[&str],
    facts: &[&str],
    questions: &[&str],
) -> (PreparedTheory, Vec<QueryRef>) {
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
    Ledger::new(WIDE.steps, Amounts::UNBOUNDED, &Cancellation::new())
}

/// The certificate the analysis finds for some rules.
fn certified(rules: &[&str]) -> (PreparedTheory, TerminationCertificate) {
    let (theory, _) = stated(rules, &[], &[]);
    let certificate = certify(&theory, &[], &mut ledger()).unwrap();
    (theory, certificate)
}

/// The ranks of a certificate of weak acyclicity.
fn ranks(certificate: &mut TerminationCertificate) -> &mut Box<[Rank]> {
    match &mut certificate.argument {
        Argument::Ranks(ranks) => ranks,
        Argument::Joint(_) | Argument::Restricted { .. } => {
            panic!("expected a certificate of weak acyclicity")
        }
    }
}

fn terminating(
    theory: &PreparedTheory,
    certificate: &TerminationCertificate,
) -> Result<Terminating, Uncertain> {
    match check_termination(theory, &[], certificate, &mut ledger()) {
        Ok(terminating) => Ok(terminating),
        Err(Refusal::Mismatch(Mismatch::Termination(fault))) => Err(fault),
        Err(Refusal::Mismatch(_) | Refusal::Stopped(_)) => {
            panic!("expected a fault of the termination argument")
        }
    }
}

/// INVARIANT: rules whose witnesses feed their own creation are refused
/// before any pass and with no claim that a chase diverges. An engine that
/// tried them would spend its ceiling and report a stop.
#[test]
fn an_uncertified_theory_is_refused_before_any_pass() {
    let (theory, queries) = stated(&["r x y > r y z"], &["r a b"], &["r b a"]);
    let report = investigate(&theory, &asked(queries[0], &["survey"], WIDE.steps));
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
    let refused = certify(&union, &[], &mut ledger());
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
        let refused = terminating(&union, &certificate);
        assert!(matches!(refused, Err(Uncertain::Source { .. })));
        certificate.source = source_identity(&union, []).unwrap();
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
    assert_eq!(certify(&theory, &[], &mut ledger()), Err(part.into()));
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
        let unchanged = forged == certificate;
        assert!(!unchanged);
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
    let source = forged(&|forged| forged.source = theory.snapshot());
    let (expected, found) = (certificate.source, theory.snapshot());
    assert_eq!(source, Uncertain::Source { expected, found });

    // The created position of the first rule, in the second slot of `r`.
    let head = theory.rules()[0].head[0].relation;
    let created = |entry: &&mut Rank| entry.position.relation == head && entry.position.slot == 1;
    let lowered = forged(&|forged| ranks(forged).iter_mut().find(created).unwrap().rank = 0);
    assert_eq!(lowered, Uncertain::Order { rule: 0 });
    let raised = forged(&|forged| ranks(forged).iter_mut().find(created).unwrap().rank = 9);
    assert_eq!(raised, Uncertain::Order { rule: 1 });
    let moved = forged(&|forged| {
        let entry = ranks(forged).iter_mut().find(created).unwrap();
        entry.position.sign = Sign::Negative;
    });
    assert_eq!(moved, Uncertain::Unranked { rule: 0 });
    let added = forged(&|forged| {
        let mut listed = ranks(forged).to_vec();
        let position: Position = listed[0].position.clone();
        listed.push(Rank { position, rank: 0 });
        *ranks(forged) = listed.into();
    });
    let entry = u32::try_from(ranks(&mut certificate.clone()).len()).unwrap();
    assert_eq!(added, Uncertain::Position { entry });
}

/// INVARIANT: a witness has a higher rank than every value it is created
/// for. The rule feeds its own witness back beside a value of rank zero, so
/// a check against the lowest of the two would certify an endless chase.
#[test]
fn a_witness_below_one_of_the_values_it_is_created_for_is_refused() {
    let (theory, _) = stated(&["p x, q y > t x y z, q z"], &[], &[]);
    let part = Unsupported::Uncertified { rule: 0 };
    assert_eq!(certify(&theory, &[], &mut ledger()), Err(part.into()));
    let rule = &theory.rules()[0];
    let first = rule.body[0].relation;
    let mut listed: Vec<Rank> = Vec::new();
    for atom in rule.body.iter().chain(&rule.head) {
        for position in positions(&theory, atom) {
            let rank = u32::from(position.relation != first);
            if listed.iter().all(|held| held.position != position) {
                listed.push(Rank { position, rank });
            }
        }
    }
    let forged = proposal(&theory, Argument::Ranks(listed.into()));
    assert_eq!(
        terminating(&theory, &forged),
        Err(Uncertain::Order { rule: 0 })
    );
}

/// The positions of an atom that holds no constant.
fn positions(theory: &PreparedTheory, atom: &SignedAtom) -> Vec<Position> {
    let width = theory.arguments(atom.term).unwrap().len();
    let slots = (0_u32..).zip(alloc::vec![(); width]);
    let position = |(slot, ())| Position {
        sign: atom.sign,
        relation: atom.relation,
        slot,
        constants: alloc::vec![None; width].into(),
    };
    slots.map(position).collect()
}

/// A certificate written by hand around an argument.
fn proposal(theory: &PreparedTheory, argument: Argument) -> TerminationCertificate {
    TerminationCertificate {
        law: 1,
        program: theory.program(),
        schedule: SCHEDULE.into(),
        source: source_identity(theory, []).unwrap(),
        argument,
    }
}

/// INVARIANT: a head position is at least as high as every position its
/// variable is read at, which is what weak acyclicity states for each of
/// them. The rule reads `y` at a position of rank zero and at one of rank
/// one. A check against the first or the lowest of the two would accept a
/// certificate that breaks the obligation it is about.
#[test]
fn a_rank_below_one_of_two_reads_of_a_variable_is_refused() {
    let (theory, mut certificate) = certified(&["p x > r x y", "q y, r x y > s y"]);
    let head = theory.rules()[1].head[0].relation;
    let mut listed = ranks(&mut certificate).iter_mut();
    let entry = listed
        .find(|entry| entry.position.relation == head)
        .unwrap();
    assert_eq!(entry.rank, 1);
    entry.rank = 0;
    let order = Uncertain::Order { rule: 1 };
    assert_eq!(terminating(&theory, &certificate), Err(order));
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
    for entry in ranks(&mut forged) {
        let position = &entry.position;
        let open = position.constants.iter().all(Option::is_none);
        if open && [read, written].contains(&position.relation) {
            entry.rank = 0;
        }
    }
    let refused = terminating(&theory, &forged);
    assert!(matches!(refused, Err(Uncertain::Flow { .. })));
}

/// The question of a theory asked under a ceiling that suffices.
fn ask(theory: &PreparedTheory, query: QueryRef) -> Report {
    investigate(theory, &asked(query, &["survey"], WIDE.steps))
}

/// The closure of a completed report.
fn closure(report: &Report) -> &Chase {
    let evidence = report.closure.as_ref().map(|evidence| &evidence.body);
    let Some(Body::Chase(chase)) = evidence else {
        panic!("expected a closure, found {:?}", report.evaluation);
    };
    chase
}

/// The number of witnesses the chase of some rules and facts creates.
fn created(rules: &[&str], facts: &[&str]) -> usize {
    let (theory, queries) = stated(rules, facts, &["c a"]);
    closure(&ask(&theory, queries[0])).witnesses.len()
}

/// INVARIANT: an axiom that gives every member of a class a filler creates
/// one witness for one member. The closure decides both sides of every
/// question: a row holds and an atom outside the closure does not follow. A
/// chase that forgot what it created would never close.
#[test]
fn a_certified_theory_closes_and_decides_both_sides() {
    let questions = ["c a", "d a", "e a"];
    let facts = ["c a", "-e a"];
    let (theory, queries) = stated(&["c x > s x y, d y"], &facts, &questions);
    let expected = [
        Information::Supported,
        Information::Neither,
        Information::Opposed,
    ];
    for (&query, information) in queries.iter().zip(expected) {
        let report = ask(&theory, query);
        assert_eq!(report.evaluation, Evaluation::Completed);
        assert_eq!(report.information, information);
        assert!(matches!(report.completeness, Completeness::Complete { .. }));
        let others = (&report.proof, &report.counterproof, &report.countermodel);
        assert_eq!(others, (&None, &None, &None));
        assert_eq!(closure(&report).witnesses.len(), 1);

        let evidence = report.closure.as_ref().unwrap();
        assert_eq!(report.identities.closure, evidence.identity(&theory).ok());
        let request = asked(query, &["survey"], WIDE.steps);
        let judgment = engine().verify(&theory, &request, evidence).unwrap();
        assert_eq!(
            judgment.supported(),
            Some(information == Information::Supported)
        );
        assert_eq!(
            judgment.opposed(),
            Some(information == Information::Opposed)
        );
    }
}

/// INVARIANT: a trigger fires only when no rows satisfy its whole head in
/// the closed instance. A chase that fired every trigger, or that tested one
/// before the inverse role was derived, would create a witness in the first
/// case. One that tested the head atoms apart would create none in the
/// second.
#[test]
fn a_trigger_is_tested_against_the_whole_head_in_the_closed_rows() {
    let inverse = ["c x > s x y", "h x y > s y x"];
    assert_eq!(created(&inverse, &["c a", "h b a"]), 0);
    assert_eq!(created(&inverse, &["c a", "h a b"]), 1);
    let filled = ["c x > s x y, d y"];
    assert_eq!(created(&filled, &["c a", "s a b", "d a"]), 1);
    assert_eq!(created(&filled, &["c a", "s a b", "d b"]), 0);
}

/// INVARIANT: a rule fires once for one choice of its frontier, however many
/// ways its body holds, and a rule with no body fires once. A chase that
/// fired once for each way would create two witnesses, and one that read a
/// rule with no body in each pass would not end.
#[test]
fn a_rule_fires_once_for_each_frontier() {
    assert_eq!(created(&["c x > d y"], &["c a", "c b"]), 1);
    assert_eq!(created(&["s x y > t x z"], &["s a b", "s a k", "c a"]), 1);
    assert_eq!(created(&[" > d y", "d x > e x"], &["c a"]), 1);
}

/// INVARIANT: the triggers of one pass do not see each other, so the
/// evidence does not depend on the order of the rules and the facts. The two
/// rules over `c` each create a witness. A chase that fired them one after
/// the other would create one or two for each member, by the order.
#[test]
fn every_order_of_a_program_gives_one_evidence_identity() {
    let rules = [
        "c x > s x y",
        "c x > s x y, d y",
        "s x y > e y",
        "e x > f x y, g y",
    ];
    let facts = ["c a", "c b", "e a"];
    let mut identities = BTreeSet::new();
    for rules in permutations(&rules) {
        for facts in permutations(&facts) {
            let (theory, queries) = stated(&rules, &facts, &["c a"]);
            let report = ask(&theory, queries[0]);
            assert_eq!(closure(&report).witnesses.len(), 9);
            identities.insert(report.identities.closure.unwrap());
        }
    }
    assert_eq!(identities.len(), 1);
}

fn permutations<'a>(items: &[&'a str]) -> Vec<Vec<&'a str>> {
    if items.is_empty() {
        return [Vec::new()].into();
    }
    let mut found = Vec::new();
    for at in 0..items.len() {
        let mut rest = items.to_vec();
        let first = rest.remove(at);
        for mut order in permutations(&rest) {
            order.push(first);
            found.push(order);
        }
    }
    found
}

/// INVARIANT: a chase that stops, at any ceiling below its work or on
/// cancellation, is labelled as stopped. It reports no closure and no
/// absence. A report read from the rows found so far would say
/// that `e a` does not follow.
#[test]
fn a_stopped_chase_reports_no_absence() {
    let rules = ["c x > s x y", "s x y > d y", "d x > t x y"];
    let (theory, queries) = stated(&rules, &["c a"], &["e a"]);
    let whole = ask(&theory, queries[0]);
    assert_eq!(whole.information, Information::Neither);
    let work = whole.attempt.unwrap().work.steps;
    let stopped = |report: Report| {
        assert_eq!(report.information, Information::Undetermined);
        assert_eq!(report.completeness, Completeness::Incomplete);
        assert_eq!((report.closure, report.countermodel), (None, None));
        report.evaluation
    };
    let request = |steps| asked(queries[0], &["survey"], steps);
    for steps in (0..work).step_by(7).chain([work - 1]) {
        let evaluation = stopped(investigate(&theory, &request(steps)));
        let exhausted = Evaluation::Stopped(Stop::BudgetExhausted(Bound {
            name: "steps",
            limit: steps,
            observed: 0,
        }));
        assert_eq!(
            core::mem::discriminant(&evaluation),
            core::mem::discriminant(&exhausted)
        );
    }
    let last = investigate(&theory, &request(work));
    assert_eq!(last.evaluation, Evaluation::Completed);

    let cancellation = Cancellation::new();
    cancellation.cancel();
    let report = engine().investigate(&theory, &request(work), &cancellation);
    assert_eq!(stopped(report), Evaluation::Stopped(Stop::Cancelled));
}

/// Two members, a role that one of them has filled, and a rule that reads
/// what the chase creates. The chase fires once, for `a`.
struct Accepted {
    theory: PreparedTheory,
    request: Request,
    evidence: Evidence,
}

impl Accepted {
    fn new() -> Self {
        let rules = ["c x > s x y, d y", "s x y > e y"];
        let facts = ["c a", "c b", "s b b", "d b"];
        let (theory, queries) = stated(&rules, &facts, &["e a"]);
        let request = asked(queries[0], &["survey"], WIDE.steps);
        let evidence = investigate(&theory, &request).closure.unwrap();
        Self {
            theory,
            request,
            evidence,
        }
    }

    /// What refuses the evidence once one part of it is changed.
    fn after(&self, change: &dyn Fn(&mut Chase)) -> Mismatch {
        let mut forged = self.evidence.clone();
        let Body::Chase(chase) = &mut forged.body else {
            panic!("expected a chase");
        };
        change(chase);
        let unchanged = forged == self.evidence;
        assert!(!unchanged);
        refused(&self.theory, &self.request, &forged)
    }

    /// The relation at the head of an atom of the first rule.
    fn role(&self) -> SymbolId {
        self.theory.rules()[0].head[0].relation
    }

    fn derived(&self) -> SymbolId {
        self.theory.rules()[1].head[0].relation
    }

    /// The value of `b`.
    fn b(&self) -> Value {
        let content = self.theory.claims()[1].content.term;
        Value::Constant(self.theory.arguments(content).unwrap()[0])
    }
}

/// Changes the rows of one relation.
fn rows(chase: &mut Chase, relation: SymbolId, change: impl Fn(&mut Vec<ChaseRow>)) {
    let mut tables = chase.tables.iter_mut();
    let table = tables.find(|table| table.relation == relation).unwrap();
    let mut listed = table.rows.to_vec();
    change(&mut listed);
    table.rows = listed.into();
}

fn witnessed(row: &ChaseRow) -> bool {
    let held = |value: &Value| matches!(value, Value::Witness(_));
    row.values.iter().any(held)
}

/// INVARIANT: the checker rereads every witness, step and row of a chase.
/// Each case changes one part of a chase that is accepted, and a check that
/// skipped the obligation it names would accept it.
#[test]
fn a_changed_chase_is_refused() {
    let held = Accepted::new();
    let accepted = engine().verify(&held.theory, &held.request, &held.evidence);
    assert_eq!(accepted.unwrap().supported(), Some(false));
    let at = |step: &dyn Fn(&ChaseStep) -> bool| {
        let Body::Chase(chase) = &held.evidence.body else {
            panic!("expected a chase");
        };
        u32::try_from(chase.steps.iter().position(step).unwrap()).unwrap()
    };
    let step = at(&|step| matches!(step, ChaseStep::Trigger { .. }));

    let removed = held.after(&|chase| chase.witnesses = [].into());
    assert_eq!(removed, ChaseFault::Created { step }.into());
    let frontier = held.after(&|chase| chase.witnesses[0].frontier = [held.b()].into());
    assert_eq!(frontier, ChaseFault::Created { step }.into());
    let circular = held.after(&|chase| {
        chase.witnesses[0].frontier = [Value::Witness(0)].into();
    });
    assert_eq!(circular, ChaseFault::Witness { witness: 0 }.into());
    let twin = held.after(&|chase| {
        let witness = chase.witnesses[0].clone();
        chase.witnesses = [witness.clone(), witness].into();
    });
    assert_eq!(twin, ChaseFault::Twin { witness: 1 }.into());
    let orphan = held.after(&|chase| {
        let mut other = chase.witnesses[0].clone();
        other.frontier = [held.b()].into();
        chase.witnesses = [chase.witnesses[0].clone(), other].into();
    });
    assert_eq!(orphan, ChaseFault::Orphan { witness: 1 }.into());

    // A row that the firing adds states the pass before it, and a row no
    // step concludes is added.
    let pass = held.after(&|chase| {
        rows(chase, held.role(), |listed| {
            listed.iter_mut().find(|row| witnessed(row)).unwrap().pass = 0;
        });
    });
    assert!(matches!(pass, Mismatch::Chase(ChaseFault::Pass { .. })));
    let row = ChaseRow {
        values: [held.b(), held.b()].into(),
        pass: 0,
    };
    let unsupported = held.after(&|chase| {
        rows(chase, held.derived(), |listed| {
            let values = [Value::Constant(constant(&held.theory, "a"))].into();
            listed.push(ChaseRow { values, pass: 0 });
        });
    });
    assert!(matches!(unsupported, Mismatch::Unfounded { .. }));
    let again = held.after(&|chase| rows(chase, held.role(), |listed| listed.push(row.clone())));
    assert!(matches!(again, Mismatch::Repeated { .. }));

    // The chase leaves out what the second rule concludes of the witness.
    let last = at(&|step| match step {
        ChaseStep::Rule { substitution, .. } => substitution
            .iter()
            .any(|value| matches!(value, Value::Witness(_))),
        _ => false,
    });
    let open = held.after(&|chase| {
        let mut steps = chase.steps.to_vec();
        steps.remove(usize::try_from(last).unwrap());
        chase.steps = steps.into();
        rows(chase, held.derived(), |listed| {
            listed.retain(|row| !witnessed(row));
        });
    });
    assert_eq!(open, Mismatch::Law { rule: 1 });
    let schedule = held.after(&|chase| chase.certificate.schedule = "other".into());
    assert_eq!(schedule, Uncertain::Schedule.into());
}

/// A constant of the claims of a theory.
fn constant(theory: &PreparedTheory, name: &str) -> TermId {
    let claims = theory.claims().iter();
    let mut terms = claims.flat_map(|claim| theory.arguments(claim.content.term).unwrap());
    let named = |term: &&TermId| match theory.terms().term(**term).unwrap() {
        Term::Const(symbol) => theory.terms().symbol_name(*symbol).unwrap() == name,
        _ => false,
    };
    *terms.find(named).unwrap()
}

/// A relation of the rules or the claims of a theory.
fn relation(theory: &PreparedTheory, name: &str) -> SymbolId {
    let rules = theory.rules().iter();
    let rules = rules.flat_map(|rule| rule.body.iter().chain(&rule.head));
    let mut atoms = rules.chain(theory.claims().iter().map(|claim| &claim.content));
    let named = |atom: &&SignedAtom| theory.terms().symbol_name(atom.relation).unwrap() == name;
    atoms.find(named).unwrap().relation
}

/// Values written as text: a constant by its name and a witness by its
/// position.
fn values(theory: &PreparedTheory, text: &str) -> Box<[Value]> {
    let value = |word: &str| match word.parse() {
        Ok(witness) => Value::Witness(witness),
        Err(_) => Value::Constant(constant(theory, word)),
    };
    text.split_whitespace().map(value).collect()
}

fn applies(theory: &PreparedTheory, rule: u32, bound: &str, premises: &[u32]) -> ChaseStep {
    ChaseStep::Rule {
        rule,
        substitution: values(theory, bound),
        premises: premises.into(),
    }
}

/// The firing of a rule for one witness.
fn fires(
    theory: &PreparedTheory,
    rule: u32,
    bound: &str,
    witness: u32,
    premises: &[u32],
) -> ChaseStep {
    ChaseStep::Trigger {
        rule,
        substitution: values(theory, bound),
        witnesses: [witness].into(),
        premises: premises.into(),
    }
}

/// Evidence written by hand, apart from any chase. A witness is the first
/// of its rule with a frontier, and a row is an atom with its pass.
fn by_hand(
    (theory, query): (&PreparedTheory, QueryRef),
    witnesses: &[(u32, &str)],
    steps: &[ChaseStep],
    rows: &[(&str, u32)],
) -> Evidence {
    let witness = |&(rule, frontier): &(u32, &str)| Witness {
        rule,
        variable: 0,
        frontier: values(theory, frontier),
    };
    let table = |&(atom, pass): &(&str, u32)| {
        let (name, operands) = atom.split_once(' ').unwrap();
        let values = values(theory, operands);
        ChaseTable {
            sign: Sign::Positive,
            relation: relation(theory, name),
            rows: [ChaseRow { values, pass }].into(),
        }
    };
    let goal = theory.query(query).unwrap().goal;
    let survey = theory.scope("survey").unwrap();
    let chase = Chase {
        question: Some(theory.terms().digest(goal).unwrap()),
        certificate: certify(theory, &[survey], &mut ledger()).unwrap(),
        witnesses: witnesses.iter().map(witness).collect(),
        #[cfg(feature = "construction-exercise")]
        quoted: [].into(),
        steps: steps.into(),
        tables: rows.iter().map(table).collect(),
    };
    Evidence {
        snapshot: theory.snapshot(),
        body: Body::Chase(Box::new(chase)),
    }
}

/// What refuses evidence about the first question.
fn mismatch(theory: &PreparedTheory, queries: &[QueryRef], evidence: &Evidence) -> Mismatch {
    let request = asked(queries[0], &["survey"], WIDE.steps);
    refused(theory, &request, evidence)
}

/// INVARIANT: a premise of a step is the body literal of its rule and not
/// any earlier row. The forgery applies `d x > e x` to the claim `c a`, and
/// a check that counted the premises alone would confirm `e a`.
#[test]
fn a_premise_that_is_another_row_is_refused() {
    let (theory, queries) = stated(&["d x > e x", "d x > s x y"], &["c a"], &["e a"]);
    let steps = [ChaseStep::Claim(0), applies(&theory, 0, "a", &[0])];
    let forged = by_hand(
        (&theory, queries[0]),
        &[],
        &steps,
        &[("c a", 0), ("e a", 0)],
    );
    let premise = Mismatch::Premise { step: 1, port: 0 };
    assert_eq!(mismatch(&theory, &queries, &forged), premise);
}

/// INVARIANT: every selected asserted claim is a row. The forgery holds no
/// row, which no rule contradicts, and a check of the rules alone would
/// deny `e a`, which follows.
#[test]
fn a_chase_that_leaves_out_a_claim_is_refused() {
    let (theory, queries) = stated(&["c x > s x y", "c x > e x"], &["c a"], &["e a"]);
    let forged = by_hand((&theory, queries[0]), &[], &[], &[]);
    let asserted = Mismatch::Asserted { claim: 0 };
    assert_eq!(mismatch(&theory, &queries, &forged), asserted);
}

/// INVARIANT: a row that a rule with no existential variable concludes is in
/// the pass that closes over its premises. The forgery derives `e a` one
/// pass later, from the row that a firing added. A check that asked only
/// for the row would accept a trigger that was tested before the closure.
#[test]
fn a_row_of_a_later_pass_than_its_rule_is_refused() {
    let rules = ["c x > e x", "s x y > e x", "c x > s x y"];
    let (theory, queries) = stated(&rules, &["c a"], &["e a"]);
    let (step, trigger, atom) = (2, 1, 0);
    let steps = [
        ChaseStep::Claim(0),
        fires(&theory, 2, "a", 0, &[0]),
        ChaseStep::Head { trigger, atom },
        applies(&theory, 1, "a 0", &[step]),
    ];
    let rows = [("c a", 0), ("s a 0", 1), ("e a", 1)];
    let forged = by_hand((&theory, queries[0]), &[(2, "a")], &steps, &rows);
    assert_eq!(
        mismatch(&theory, &queries, &forged),
        Mismatch::Law { rule: 0 }
    );
}

/// INVARIANT: a trigger is satisfied by the pass after the rows it reads.
/// The forgery leaves out the firing of the first rule and satisfies its
/// head two passes later, by way of another rule. A check that asked only
/// for some rows would accept a chase that passed over an active trigger.
#[test]
fn a_trigger_satisfied_after_the_next_pass_is_refused() {
    let rules = [
        "c x > s x y",
        "c x > r x y",
        "r x y > t x z",
        "t x y > s x y",
    ];
    let (theory, queries) = stated(&rules, &["c a"], &["c a"]);
    let atom = 0;
    let steps = [
        ChaseStep::Claim(0),
        fires(&theory, 1, "a", 0, &[0]),
        ChaseStep::Head { trigger: 1, atom },
        fires(&theory, 2, "a 0", 1, &[2]),
        ChaseStep::Head { trigger: 3, atom },
        applies(&theory, 3, "a 1", &[4]),
    ];
    let rows = [("c a", 0), ("r a 0", 1), ("t a 1", 2), ("s a 1", 2)];
    let forged = by_hand((&theory, queries[0]), &[(1, "a"), (2, "a")], &steps, &rows);
    let active = ChaseFault::Active { rule: 0 };
    assert_eq!(mismatch(&theory, &queries, &forged), active.into());
}

/// INVARIANT: the witnesses of two existential variables of one rule differ
/// in identity, and a firing names each for its own variable. An identity
/// without the ordinal would be one for both, and a check without it would
/// accept the two exchanged.
#[test]
fn the_witnesses_of_two_variables_have_two_identities() {
    let (theory, queries) = stated(&["c x > r x y, s x z"], &["c a"], &["c a"]);
    let report = ask(&theory, queries[0]);
    let chase = closure(&report);
    let ordinals: BTreeSet<u32> = chase.witnesses.iter().map(|held| held.variable).collect();
    assert_eq!(ordinals, BTreeSet::from([0, 1]));
    let frontier = [theory.snapshot()];
    let identity = |variable| witness_identity(&theory.rules()[0].identity, variable, &frontier);
    assert_ne!(identity(0), identity(1));

    let mut forged = report.closure.clone().unwrap();
    let Body::Chase(exchanged) = &mut forged.body else {
        panic!("expected a chase");
    };
    for witness in &mut exchanged.witnesses {
        witness.variable = 1 - witness.variable;
    }
    let refused = mismatch(&theory, &queries, &forged);
    let created = matches!(refused, Mismatch::Chase(ChaseFault::Created { .. }));
    assert!(created, "{refused:?}");
}

/// INVARIANT: the checker accepts the certificate before the first pass.
/// Under some ceiling the attempt has paid for that check and for no pass.
/// An engine that left it to the check of the evidence would search first,
/// under a certificate that nothing had checked.
#[test]
fn the_certificate_is_checked_before_the_first_pass() {
    let (theory, queries) = stated(&["c x > s x y", "s x y > d y"], &["c a"], &["d a"]);
    let spend = |steps| {
        let report = investigate(&theory, &asked(queries[0], &["survey"], steps));
        report.attempt.unwrap().spend
    };
    let whole = spend(WIDE.steps).work().steps;
    let checked = |&steps: &u64| {
        let spend = spend(steps);
        spend.checking > 0 && spend.search == 0
    };
    assert!((0..whole).any(|steps| checked(&steps)));
}

/// INVARIANT: the checker decides for itself whether a trigger is active.
/// The evidence is written by hand, apart from any chase. Without a filler
/// for `a` the chase that fires is accepted and the one that stops first is
/// refused, so a false claim that the head was satisfied does not pass. With
/// a filler among the claims the answers change places.
#[test]
fn a_trigger_left_active_and_a_firing_too_many_are_refused() {
    let checked = |facts: &[&str], fired: bool| {
        let (theory, queries) = stated(&["c x > s x y"], facts, &["s a a"]);
        let request = asked(queries[0], &["survey"], WIDE.steps);
        let claims = u32::try_from(facts.len()).unwrap();
        let mut steps: Vec<ChaseStep> = (0..claims).map(ChaseStep::Claim).collect();
        let mut rows: Vec<(&str, u32)> = facts.iter().map(|&fact| (fact, 0)).collect();
        let mut witnesses = Vec::new();
        if fired {
            witnesses.push((0, "a"));
            steps.push(fires(&theory, 0, "a", 0, &[0]));
            let (trigger, atom) = (claims, 0);
            steps.push(ChaseStep::Head { trigger, atom });
            rows.push(("s a 0", 1));
        }
        let evidence = by_hand((&theory, queries[0]), &witnesses, &steps, &rows);
        engine().verify(&theory, &request, &evidence)
    };
    let refused = |fault: ChaseFault| Err(Unverified::Mismatch(fault.into()));
    let decided = |facts: &[&str], fired| checked(facts, fired).map(|judgment| judgment.finding());
    let absent = Finding::Decided {
        supported: false,
        opposed: false,
    };
    assert_eq!(decided(&["c a"], true), Ok(absent));
    assert_eq!(
        decided(&["c a"], false),
        refused(ChaseFault::Active { rule: 0 })
    );
    let filled = ["c a", "s a b"];
    assert_eq!(decided(&filled, false), Ok(absent));
    assert_eq!(
        decided(&filled, true),
        refused(ChaseFault::Satisfied { step: 2 })
    );
}

/// INVARIANT: a scope that the request does not select gives the chase
/// nothing, and a claim it states is no row.
#[test]
fn an_unselected_scope_starts_no_chase() {
    let mut text = Text::new();
    text.rule("c x > s x y");
    text.fact("d a");
    let audit = text.order.draft.scope("audit").unwrap();
    let held = text.atom("c a", &BTreeMap::new());
    let source = crate::SourceRef::new("record-2");
    let force = crate::Force::Asserted;
    text.order.draft.claim(held, audit, force, source).unwrap();
    let query = text.query("c a");
    let theory = prepared(&text.order);
    let count = |scopes: &[&str]| {
        let report = investigate(&theory, &asked(query, scopes, WIDE.steps));
        (closure(&report).witnesses.len(), report.information)
    };
    assert_eq!(count(&["survey"]), (0, Information::Neither));
    assert_eq!(count(&["survey", "audit"]), (1, Information::Supported));
}

/// INVARIANT: an investigation pays for the closure it delivers and settles
/// both obligations from it. An account that knew no entries of a chase
/// would deliver it unpaid.
#[test]
fn an_investigation_charges_the_delivery_of_a_closure() {
    let (theory, queries) = stated(&["c x > s x y"], &["c a"], &["c a"]);
    let request = asked(queries[0], &["survey"], WIDE.steps);
    let engine = engine();
    let mut investigation = Investigation::open(&engine, &theory, request.clone()).unwrap();
    let selection = &request.envelopes.epistemic;
    let branch = investigation.begin(selection, WIDE.steps / 2, &Cancellation::new());
    let outcome = investigation.run(branch.unwrap()).unwrap();
    assert_eq!(outcome.obligations.support, Side::Holds);
    assert_eq!(outcome.obligations.opposition, Side::Fails);
    let evidence = outcome.report.closure.unwrap();
    // One step more delivers the report itself.
    assert_eq!(outcome.receipt.spent.output, evidence.entries() + 1);
}

/// INVARIANT: a rule that reads no row of the last pass has no new trigger,
/// and finding that out costs one step for each body literal. The two
/// literals of the rule join a relation that the last pass left as it was.
/// A test that read the body first and the newest rows after it would pay
/// for that join in every pass.
#[test]
fn a_body_that_gained_no_row_is_not_joined() {
    let rules = ["b x y, b y z > e x w", "c x > d x"];
    let (theory, _) = stated(&rules, &["b l m", "b m r", "c k"], &[]);
    let survey = [theory.scope("survey").unwrap()];
    let (mut passes, mut meter) = (Passes::default(), ledger());
    let mut instance = Instance::open(&theory, &survey, &mut passes, &mut meter).unwrap();
    instance.close(&mut meter).unwrap();
    let rule = &theory.rules()[0];
    let width = rule.variables.len();
    let mut read = |atom| instance.pattern(atom, width, &mut ledger());
    let body: Vec<_> = rule.body.iter().map(|atom| read(atom).unwrap()).collect();
    let found = instance.matches(&body, width, &mut meter).unwrap();
    assert_eq!(found.len(), 1);

    instance.add(&[], &[], &mut meter).unwrap();
    instance.close(&mut meter).unwrap();
    let found = instance.matches(&body, width, &mut meter).unwrap();
    assert_eq!(found.len(), 0);
    // The rows are read in two parts by now, so what is left is the test.
    let mut again = ledger();
    entailkit_evidence::Meter::attribute(&mut again, crate::Charge::Search);
    let found = instance.matches(&body, width, &mut again).unwrap();
    assert_eq!(found.len(), 0);
    assert_eq!(again.spend().work().steps, 2);
}
