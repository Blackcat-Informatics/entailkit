// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Answers and checked evidence through the public entry points, over
//! theories of ordered comparisons.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_datalog::Halt;
use entailkit_kernel::{Inputs, Refusal, check};
use entailkit_session::Ledger;

use super::{GRANTED, Order};
use crate::engine::{Delivery, Settled, accept, report};
use crate::{
    Amounts, Body, Cancellation, Completeness, Derivation, Engine, Envelopes, EpistemicEnvelope,
    Evaluation, Evidence, Finding, Force, HostGrant, Information, Input, Interpretation, Literal,
    Mismatch, PreparedTheory, Preservation, Query, QueryRef, Report, Request, ResourceEnvelope,
    ScopeGrant, ScopeRef, Selection, Sign, SourceRef, Step, Stop, Table, Term, TermId, TermRef,
    TypeRef, Unsupported, Unverified, ValueEnvelope, VariableRef,
};

mod budget;
mod chase;
mod existential;
mod explain;
mod limits;
mod recursion;
mod selections;

/// The ceilings of the host that runs the generated theories.
const WIDE: ResourceEnvelope = ResourceEnvelope {
    source_units: 4096,
    expanded_occurrences: 4096,
    steps: 1 << 20,
    ..ResourceEnvelope::UNBOUNDED
};

fn engine() -> Engine {
    Engine::new(HostGrant {
        resource: WIDE,
        scopes: ScopeGrant::Any,
    })
}

/// A request for a query in the first of these scopes that reads all of
/// them under this step ceiling.
fn asked(question: QueryRef, scopes: &[&str], steps: u64) -> Request {
    Request {
        question,
        scope: scopes[0].into(),
        contract: Selection::signed_rules(),
        envelopes: Envelopes {
            resource: ResourceEnvelope { steps, ..WIDE },
            epistemic: EpistemicEnvelope {
                scopes: scopes.iter().map(|&name| name.into()).collect(),
            },
            value: ValueEnvelope::default(),
        },
    }
}

/// The request under another step ceiling.
fn capped(request: &Request, steps: u64) -> Request {
    let mut request = request.clone();
    request.envelopes.resource.steps = steps;
    request
}

/// The theory a draft states under the host that runs these tests.
fn prepared(order: &Order) -> PreparedTheory {
    prepared_by(&engine(), order)
}

fn prepared_by(engine: &Engine, order: &Order) -> PreparedTheory {
    engine
        .prepare(&order.draft, &Selection::signed_rules())
        .unwrap()
}

fn investigate(theory: &PreparedTheory, request: &Request) -> Report {
    engine().investigate(theory, request, &Cancellation::new())
}

fn derivation(theory: &PreparedTheory, steps: Vec<Step>) -> Evidence {
    Evidence {
        snapshot: theory.snapshot(),
        body: Body::Derivation(Derivation {
            steps: steps.into(),
        }),
    }
}

fn interpretation(theory: &PreparedTheory, tables: Vec<Table>) -> Evidence {
    Evidence {
        snapshot: theory.snapshot(),
        body: Body::Interpretation(Interpretation {
            tables: tables.into(),
        }),
    }
}

/// Checks proposals as an attempt does and keeps what the checker accepts.
fn settle(inputs: &Inputs<'_>, proposals: Vec<Body>, ledger: &mut Ledger) -> Result<Settled, Halt> {
    let mut settled = Settled::default();
    accept(inputs, proposals, Delivery::Unpriced, ledger, &mut settled)?;
    Ok(settled)
}

/// The mismatch that refuses a piece of evidence.
fn refused(theory: &PreparedTheory, request: &Request, evidence: &Evidence) -> Mismatch {
    match engine().verify(theory, request, evidence) {
        Err(Unverified::Mismatch(mismatch)) => mismatch,
        other => panic!("expected a mismatch, found {other:?}"),
    }
}

/// The operands of the content of a claim.
fn operands(theory: &PreparedTheory, claim: usize) -> Vec<TermId> {
    let atom = theory.claims()[claim].content.term;
    theory.arguments(atom).unwrap().to_vec()
}

/// A draft with a second scope, a second sort and the relations the tests
/// derive.
struct World {
    order: Order,
    audit: ScopeRef,
    /// The type of places, which no comparison accepts.
    place: TypeRef,
    /// The relations `gt` and `chain` over two items.
    gt: TermRef,
    chain: TermRef,
    /// The relations `same` and `top` over one item.
    same: TermRef,
    top: TermRef,
    /// The relation `between` over three items.
    between: TermRef,
}

impl World {
    fn new() -> Self {
        let mut order = Order::new();
        let sort = order.draft.sort("place").unwrap();
        let place = order.draft.base(sort).unwrap();
        let prop = order.draft.prop().unwrap();
        let unary = order.draft.arrow(order.item, prop).unwrap();
        let binary = order.draft.arrow(order.item, unary).unwrap();
        let mut relation = |name: &str, ty| {
            let symbol = order.draft.symbol(name, ty).unwrap();
            order.draft.constant(symbol).unwrap()
        };
        let (gt, chain) = (relation("gt", binary), relation("chain", binary));
        let (same, top) = (relation("same", unary), relation("top", unary));
        let ternary = order.draft.arrow(order.item, binary).unwrap();
        let between = {
            let symbol = order.draft.symbol("between", ternary).unwrap();
            order.draft.constant(symbol).unwrap()
        };
        let audit = order.draft.scope("audit").unwrap();
        Self {
            order,
            audit,
            place,
            gt,
            chain,
            same,
            top,
            between,
        }
    }

    fn atom(&mut self, relation: TermRef, operands: &[TermRef]) -> TermRef {
        self.order.draft.apply(relation, operands).unwrap()
    }

    fn state(&mut self, literal: Literal, scope: ScopeRef, force: Force) {
        let source = SourceRef::new("record-1");
        self.order
            .draft
            .claim(literal, scope, force, source)
            .unwrap();
    }

    fn rule(&mut self, variables: &[VariableRef], body: &[Literal], head: Literal) {
        self.order.draft.rule(variables, body, head).unwrap();
    }

    /// States a head over `X` and `Z` when `lt(X, Y)` and `lt(Y, Z)`.
    fn two_steps(&mut self, head: fn(&mut Self, TermRef, TermRef) -> TermRef) {
        let (x, x_term) = self.order.variable("x");
        let (y, y_term) = self.order.variable("y");
        let (z, z_term) = self.order.variable("z");
        let first = self.order.less(x_term, y_term);
        let second = self.order.less(y_term, z_term);
        let head = head(self, x_term, z_term);
        let body = [Literal::positive(first), Literal::positive(second)];
        self.rule(&[x, y, z], &body, Literal::positive(head));
    }

    /// States `chain(X, Z)` when `lt(X, Y)` and `lt(Y, Z)`.
    fn chaining(&mut self) {
        self.two_steps(|world, x, z| world.atom(world.chain, &[x, z]));
    }

    /// States `gt(Z, X)` when `lt(X, Y)` and `lt(Y, Z)`.
    fn above_in_two_steps(&mut self) {
        self.two_steps(|world, x, z| world.atom(world.gt, &[z, x]));
    }

    /// States `gt(Z, X)` when `chain(X, Z)`.
    fn above_a_chain(&mut self) {
        let (x, x_term) = self.order.variable("x");
        let (z, z_term) = self.order.variable("z");
        let chained = self.atom(self.chain, &[x_term, z_term]);
        let head = self.atom(self.gt, &[z_term, x_term]);
        let body = [Literal::positive(chained)];
        self.rule(&[x, z], &body, Literal::positive(head));
    }

    fn query(&mut self, atom: TermRef) -> QueryRef {
        self.order.draft.query(atom).unwrap()
    }

    fn prepare(&self) -> PreparedTheory {
        prepared(&self.order)
    }
}

/// `a` is below `b` and `b` below `c` in the survey, a chain is two steps
/// of `lt`, `lt` is asymmetric, and the question is whether `a` chains to
/// `c`. A third claim places something `here`.
struct Chained {
    theory: PreparedTheory,
    request: Request,
    /// The request that asks whether `c` chains to `a`.
    reverse: Request,
    /// The items `a`, `b` and `c` as the theory holds them.
    items: [TermId; 3],
    /// The place `here` as the theory holds it.
    here: TermId,
}

fn chained() -> Chained {
    let mut world = World::new();
    let [a, b, c] = ["a", "b", "c"].map(|name| world.order.individual(name));
    let (lower, upper) = (world.order.less(a, b), world.order.less(b, c));
    world.order.assert(lower);
    world.order.assert(upper);
    world.chaining();
    world.order.asymmetry("p", "q");
    let prop = world.order.draft.prop().unwrap();
    let located = world.order.draft.arrow(world.place, prop).unwrap();
    let symbol = world.order.draft.symbol("at", located).unwrap();
    let at = world.order.draft.constant(symbol).unwrap();
    let symbol = world.order.draft.symbol("here", world.place).unwrap();
    let here = world.order.draft.constant(symbol).unwrap();
    let placed = world.atom(at, &[here]);
    world.order.assert(placed);
    let (goal, converse) = (
        world.atom(world.chain, &[a, c]),
        world.atom(world.chain, &[c, a]),
    );
    let (query, reverse) = (world.query(goal), world.query(converse));
    let theory = world.prepare();
    let (first, second) = (operands(&theory, 0), operands(&theory, 1));
    Chained {
        request: asked(query, &["survey"], GRANTED.steps),
        reverse: asked(reverse, &["survey"], GRANTED.steps),
        items: [first[0], first[1], second[1]],
        here: operands(&theory, 2)[0],
        theory,
    }
}

impl Chained {
    /// The proof that `a` chains to `c`.
    fn proof(&self) -> Vec<Step> {
        vec![
            Step::Claim(0),
            Step::Claim(1),
            Step::Rule {
                rule: 0,
                substitution: self.items.into(),
                premises: [0, 1].into(),
            },
        ]
    }

    /// The proof with its last step replaced.
    fn ending(&self, rule: u32, substitution: &[TermId], premises: &[u32]) -> Evidence {
        let mut steps = self.proof();
        steps[2] = Step::Rule {
            rule,
            substitution: substitution.into(),
            premises: premises.into(),
        };
        derivation(&self.theory, steps)
    }
}

/// INVARIANT: a supported comparison returns a derivation whose steps are in
/// topological order, each with its rule, its premises and its substitution,
/// and the checker accepts it. The opposite does not follow, and an
/// interpretation shows that.
#[test]
fn a_supported_comparison_returns_a_proof_the_checker_accepts() {
    let chained = chained();
    let Chained {
        theory, request, ..
    } = &chained;
    let report = investigate(theory, request);
    assert_eq!(report.input, Input::Valid);
    assert_eq!(report.evaluation, Evaluation::Completed);
    assert!(matches!(report.completeness, Completeness::Complete { .. }));
    assert_eq!(report.preservation, Preservation::Exact);
    assert_eq!(report.information, Information::Supported);
    assert_eq!(report.counterproof, None);

    let proof = report.proof.unwrap();
    let stated = derivation(theory, chained.proof())
        .identity(theory)
        .unwrap();
    assert_eq!(proof.identity(theory), Ok(stated));
    assert_eq!(report.identities.proof, Some(stated));
    let judgment = engine().verify(theory, request, &proof).unwrap();
    assert_eq!(judgment.finding(), Finding::Holds(Sign::Positive));
    assert_eq!(judgment.snapshot(), theory.snapshot());

    let countermodel = report.countermodel.unwrap();
    let judgment = engine().verify(theory, request, &countermodel).unwrap();
    let fails = Finding::Fails {
        positive: false,
        negative: true,
    };
    assert_eq!(judgment.finding(), fails);
    let attempt = report.attempt.unwrap();
    assert_eq!(attempt.snapshot, theory.snapshot());
    assert_eq!(attempt.budget, request.envelopes.resource);
}

/// An admissible theory in two scopes: the survey states that `a` is below
/// `b`, `lt` is asymmetric, and the audit may state the converse.
struct Accounts {
    theory: PreparedTheory,
    /// Whether `a` is below `b`, and whether `b` is below `a`.
    forward: QueryRef,
    backward: QueryRef,
    /// Whether `a` is above `b`.
    above: QueryRef,
}

fn accounts(survey: Force, audited: bool) -> Accounts {
    let mut world = World::new();
    let (a, b) = (world.order.individual("a"), world.order.individual("b"));
    let (forward, backward) = (world.order.less(a, b), world.order.less(b, a));
    world.state(Literal::positive(forward), world.order.survey, survey);
    world.order.asymmetry("x", "y");
    if audited {
        world.state(Literal::positive(backward), world.audit, Force::Asserted);
    }
    let above = world.atom(world.gt, &[a, b]);
    Accounts {
        forward: world.query(forward),
        backward: world.query(backward),
        above: world.query(above),
        theory: world.prepare(),
    }
}

/// INVARIANT: a comparison that a law opposes returns a derivation of its
/// opposite and is opposed. No derivation of the comparison is reported.
#[test]
fn a_comparison_a_law_opposes_returns_a_counterproof() {
    let Accounts {
        theory, backward, ..
    } = accounts(Force::Asserted, false);
    let request = asked(backward, &["survey"], GRANTED.steps);
    let report = investigate(&theory, &request);
    assert_eq!(report.information, Information::Opposed);
    assert_eq!(report.proof, None);

    let [a, b] = operands(&theory, 0)[..] else {
        panic!("a comparison has two operands");
    };
    let steps = vec![
        Step::Claim(0),
        Step::Rule {
            rule: 0,
            substitution: [a, b].into(),
            premises: [0].into(),
        },
    ];
    let counterproof = report.counterproof.unwrap();
    assert_eq!(counterproof, derivation(&theory, steps));
    let judgment = engine().verify(&theory, &request, &counterproof).unwrap();
    assert_eq!(judgment.finding(), Finding::Holds(Sign::Negative));
    assert_eq!(judgment.opposed(), Some(true));
    assert_eq!(judgment.supported(), None);
}

/// INVARIANT: a claim of a scope the request does not select is never a
/// premise. A contradictory account in the audit leaves the answer in the
/// survey as it is without the audit, and a request that reads both scopes
/// finds the comparison supported and opposed. An evaluator that ignored
/// scope would answer `both` for the survey alone.
#[test]
fn a_contradictory_account_in_another_scope_changes_only_a_request_that_reads_it() {
    let alone = accounts(Force::Asserted, false);
    let audited = accounts(Force::Asserted, true);
    let survey = |accounts: &Accounts| {
        let request = asked(accounts.forward, &["survey"], GRANTED.steps);
        investigate(&accounts.theory, &request)
    };
    let (before, after) = (survey(&alone), survey(&audited));
    assert_eq!(before.information, Information::Supported);
    assert_eq!(after.information, Information::Supported);
    let steps = |report: &Report| report.proof.clone().map(|proof| proof.body);
    assert_eq!(steps(&after), steps(&before));
    assert_eq!(after.counterproof, None);

    let shared = asked(audited.forward, &["survey", "audit"], GRANTED.steps);
    let report = investigate(&audited.theory, &shared);
    assert_eq!(report.information, Information::Both);
    assert_eq!(report.countermodel, None);
    let (proof, counterproof) = (report.proof.unwrap(), report.counterproof.unwrap());
    let theory = &audited.theory;
    assert!(engine().verify(theory, &shared, &proof).is_ok());
    assert!(engine().verify(theory, &shared, &counterproof).is_ok());
    let alone = asked(audited.forward, &["survey"], GRANTED.steps);
    assert!(engine().verify(theory, &alone, &proof).is_ok());
    let mismatch = refused(theory, &alone, &counterproof);
    assert_eq!(mismatch, Mismatch::Scope { step: 0 });
}

/// INVARIANT: a quoted claim is never a premise. With only the quotation in
/// scope the comparison is neither supported nor opposed, and a derivation
/// that uses the quotation is refused at that step. The same derivation is
/// accepted when the claim is asserted.
#[test]
fn a_quoted_claim_is_never_a_premise() {
    let quoted = accounts(Force::Quoted, false);
    let request = asked(quoted.forward, &["survey"], GRANTED.steps);
    let report = investigate(&quoted.theory, &request);
    assert_eq!(report.evaluation, Evaluation::Completed);
    assert_eq!(report.information, Information::Neither);
    assert_eq!((report.proof, report.counterproof), (None, None));

    let cited = derivation(&quoted.theory, vec![Step::Claim(0)]);
    let mismatch = refused(&quoted.theory, &request, &cited);
    assert_eq!(mismatch, Mismatch::Quoted { step: 0 });

    let asserted = accounts(Force::Asserted, false);
    let cited = derivation(&asserted.theory, vec![Step::Claim(0)]);
    let request = asked(asserted.forward, &["survey"], GRANTED.steps);
    assert!(engine().verify(&asserted.theory, &request, &cited).is_ok());
}

/// INVARIANT: a derivation answers the comparison it concludes and no
/// other. A checker that ignored operand order would accept the claim that
/// `a` is below `b` as a derivation that `b` is below `a`, and one that
/// ignored the relation would accept it as a derivation that `a` is above
/// `b`. A judgment is about the atom the question holds: the checker
/// refuses a question that names `lt` over the atom that `a` is above `b`,
/// which the claim would otherwise conclude.
#[test]
fn a_derivation_answers_only_the_comparison_it_concludes() {
    let Accounts {
        theory,
        forward,
        backward,
        above,
    } = accounts(Force::Asserted, false);
    let stated = derivation(&theory, vec![Step::Claim(0)]);
    let request = asked(forward, &["survey"], GRANTED.steps);
    assert!(engine().verify(&theory, &request, &stated).is_ok());
    for other in [backward, above] {
        let request = asked(other, &["survey"], GRANTED.steps);
        assert_eq!(refused(&theory, &request, &stated), Mismatch::Conclusion);
    }

    let admit = |query| {
        let request = asked(query, &["survey"], GRANTED.steps);
        engine().admit(&theory, &request).unwrap()
    };
    let (below, other) = (admit(forward), admit(above));
    let forged = Query {
        relation: below.question().relation,
        ..*other.question()
    };
    let inputs = Inputs {
        theory: &theory,
        question: forged,
        premises: other.premises(),
    };
    let mut ledger = Ledger::new(GRANTED.steps, Amounts::UNBOUNDED, &Cancellation::new());
    let refusal = check(&inputs, &stated, &mut ledger).unwrap_err();
    assert_eq!(refusal, Refusal::Mismatch(Mismatch::Question));
}

/// INVARIANT: a rule that names a constant applies only to that constant.
/// `b` chains to each item that `a` is below, and nothing follows from what
/// `b` is below. An evaluator or a checker that read a constant as a
/// variable would derive that `b` chains to `a`. A checker that matched no
/// constant would accept an interpretation without the chain that follows.
#[test]
fn a_rule_that_names_a_constant_applies_only_to_that_constant() {
    let mut world = World::new();
    let (a, b) = (world.order.individual("a"), world.order.individual("b"));
    let (forward, backward) = (world.order.less(a, b), world.order.less(b, a));
    world.order.assert(forward);
    world.order.assert(backward);
    let (x, x_term) = world.order.variable("x");
    let body = world.order.less(a, x_term);
    let head = world.atom(world.chain, &[b, x_term]);
    world.rule(&[x], &[Literal::positive(body)], Literal::positive(head));
    let follows = world.atom(world.chain, &[b, b]);
    let absent = world.atom(world.chain, &[b, a]);
    let (follows, absent) = (world.query(follows), world.query(absent));
    let theory = world.prepare();
    let [first, second] = operands(&theory, 0)[..] else {
        panic!("a comparison has two operands");
    };
    let applied = |claim: u32, value: TermId| {
        let rule = Step::Rule {
            rule: 0,
            substitution: [value].into(),
            premises: [0].into(),
        };
        derivation(&theory, vec![Step::Claim(claim), rule])
    };

    let request = asked(follows, &["survey"], GRANTED.steps);
    let report = investigate(&theory, &request);
    assert_eq!(report.information, Information::Supported);
    assert_eq!(report.proof, Some(applied(0, second)));

    let request = asked(absent, &["survey"], GRANTED.steps);
    let report = investigate(&theory, &request);
    assert_eq!(report.information, Information::Neither);
    let misread = Mismatch::Premise { step: 1, port: 0 };
    assert_eq!(refused(&theory, &request, &applied(1, first)), misread);

    let Some(Body::Interpretation(model)) = report.countermodel.map(|found| found.body) else {
        panic!("a question that does not follow has a countermodel");
    };
    let chain = (Sign::Positive, theory.rules()[0].head[0].relation);
    let mut tables = model.tables.into_vec();
    for table in &mut tables {
        if (table.sign, table.relation) == chain {
            assert_eq!(table.rows.len(), 1);
            table.rows = Box::default();
        }
    }
    let emptied = interpretation(&theory, tables);
    assert_eq!(
        refused(&theory, &request, &emptied),
        Mismatch::Law { rule: 0 }
    );
}

/// `a` is below `b`, `lt` is asymmetric, and the question is whether `a` is
/// below `c`. Nothing relates `a` and `c`.
struct Unrelated {
    theory: PreparedTheory,
    request: Request,
    /// The operands of the claim and of the question.
    stated: [TermId; 2],
    asked: [TermId; 2],
    /// The relation `lt` as the theory holds it.
    lt: crate::SymbolId,
}

fn unrelated() -> Unrelated {
    let mut world = World::new();
    let [a, b, c] = ["a", "b", "c"].map(|name| world.order.individual(name));
    let stated = world.order.less(a, b);
    world.order.assert(stated);
    world.order.asymmetry("x", "y");
    let goal = world.order.less(a, c);
    let query = world.query(goal);
    let theory = world.prepare();
    let request = asked(query, &["survey"], GRANTED.steps);
    let admitted = engine().admit(&theory, &request).unwrap();
    let goal = theory.arguments(admitted.question().goal).unwrap();
    let pair = operands(&theory, 0);
    Unrelated {
        stated: [pair[0], pair[1]],
        asked: [goal[0], goal[1]],
        lt: admitted.question().relation,
        request,
        theory,
    }
}

impl Unrelated {
    fn table(&self, sign: Sign, rows: &[[TermId; 2]]) -> Table {
        Table {
            sign,
            relation: self.lt,
            rows: rows.iter().map(|row| row.as_slice().into()).collect(),
        }
    }

    /// The interpretation in which exactly the consequences of the survey
    /// hold.
    fn least(&self) -> Vec<Table> {
        let [a, b] = self.stated;
        vec![
            self.table(Sign::Positive, &[[a, b]]),
            self.table(Sign::Negative, &[[b, a]]),
        ]
    }
}

/// INVARIANT: a comparison that does not follow returns a finite
/// interpretation in which the premises and the laws hold and the comparison
/// fails, and the checker evaluates it. A failed search decides no negation:
/// the answer is `neither` and no derivation of the opposite is reported.
#[test]
fn a_comparison_that_does_not_follow_returns_a_countermodel_and_no_negation() {
    let unrelated = unrelated();
    let Unrelated {
        theory, request, ..
    } = &unrelated;
    let report = investigate(theory, request);
    assert_eq!(report.evaluation, Evaluation::Completed);
    assert_eq!(report.information, Information::Neither);
    assert_eq!((report.proof, report.counterproof), (None, None));

    let countermodel = report.countermodel.unwrap();
    assert_eq!(countermodel, interpretation(theory, unrelated.least()));
    let judgment = engine().verify(theory, request, &countermodel).unwrap();
    let fails = Finding::Fails {
        positive: true,
        negative: true,
    };
    assert_eq!(judgment.finding(), fails);
    assert_eq!(
        (judgment.supported(), judgment.opposed()),
        (Some(false), Some(false))
    );
}

/// INVARIANT: the checker refuses an interpretation that does not satisfy
/// the selected premises and the laws, and names the first obligation that
/// fails: a premise that is not a row, a law whose head is not a row, a
/// table whose rule reads a relation with no table, and an interpretation
/// in which the question holds. The interpretation of the consequences is
/// the control, and so is one that holds more than follows. Two tables of
/// one signed relation hold for the rows of both: a checker that kept the
/// first or the last of them would refuse the split interpretation.
#[test]
fn an_interpretation_in_which_a_premise_or_a_law_fails_is_refused() {
    let unrelated = unrelated();
    let Unrelated {
        theory, request, ..
    } = &unrelated;
    let ([a, b], [_, c]) = (unrelated.stated, unrelated.asked);
    let judged = |tables: Vec<Table>| {
        let evidence = interpretation(theory, tables);
        engine().verify(theory, request, &evidence)
    };
    assert!(judged(unrelated.least()).is_ok());
    let larger = vec![
        unrelated.table(Sign::Positive, &[[a, b], [b, c]]),
        unrelated.table(Sign::Negative, &[[b, a], [c, b]]),
    ];
    assert!(judged(larger).is_ok());
    let split = vec![
        unrelated.table(Sign::Positive, &[[b, c]]),
        unrelated.table(Sign::Positive, &[[a, b]]),
        unrelated.table(Sign::Negative, &[[b, a]]),
        unrelated.table(Sign::Negative, &[[c, b]]),
    ];
    assert!(judged(split).is_ok());

    let mismatch = |tables: Vec<Table>| match judged(tables) {
        Err(Unverified::Mismatch(mismatch)) => mismatch,
        other => panic!("expected a mismatch, found {other:?}"),
    };
    let positive = |rows: &[[TermId; 2]]| unrelated.table(Sign::Positive, rows);
    let negative = |rows: &[[TermId; 2]]| unrelated.table(Sign::Negative, rows);
    assert_eq!(
        mismatch(vec![positive(&[]), negative(&[[b, a]])]),
        Mismatch::Asserted { claim: 0 }
    );
    assert_eq!(
        mismatch(vec![positive(&[[a, b]]), negative(&[])]),
        Mismatch::Law { rule: 0 }
    );
    assert_eq!(
        mismatch(vec![positive(&[[a, b]]), negative(&[[a, b]])]),
        Mismatch::Law { rule: 0 }
    );
    assert_eq!(
        mismatch(vec![negative(&[[b, a]])]),
        Mismatch::Slice {
            rule: 0,
            literal: 0
        }
    );
    assert_eq!(mismatch(vec![positive(&[[a, b], [a, c]])]), Mismatch::Holds);
    assert_eq!(mismatch(Vec::new()), Mismatch::Holds);
}

/// INVARIANT: the checker refuses an interpretation with a malformed table
/// before it reads the table, and names the table and the row: a row that
/// is too short or too long, an entry of another sort, an entry that is a
/// rule variable, a term of another instance of the theory and a table of a
/// symbol that is not a relation. Each case adds one row or one table to
/// the countermodel the checker accepts, so a checker that validated
/// nothing would accept every one of them.
#[test]
fn an_interpretation_with_a_malformed_table_is_refused() {
    let case = chained();
    let Chained {
        theory, reverse, ..
    } = &case;
    let ([a, b, _], here) = (case.items, case.here);
    let accepted = investigate(theory, reverse).countermodel.unwrap();
    assert!(engine().verify(theory, reverse, &accepted).is_ok());
    let Body::Interpretation(model) = &accepted.body else {
        panic!("a countermodel is an interpretation");
    };
    let row = u32::try_from(model.tables[0].rows.len()).unwrap();
    let with_row = |entries: &[TermId]| {
        let mut tables = model.tables.to_vec();
        let mut rows = tables[0].rows.to_vec();
        rows.push(entries.into());
        tables[0].rows = rows.into();
        refused(theory, reverse, &interpretation(theory, tables))
    };
    let length = |found| Mismatch::Row {
        table: 0,
        row,
        expected: 2,
        found,
    };
    assert_eq!(with_row(&[a]), length(1));
    assert_eq!(with_row(&[a, b, a]), length(3));
    let entry = Mismatch::Entry {
        table: 0,
        row,
        operand: 1,
    };
    assert_eq!(with_row(&[a, here]), entry);
    let variable = theory.arguments(theory.rules()[0].head[0].term).unwrap()[0];
    assert_eq!(with_row(&[a, variable]), entry);

    let other = chained();
    assert_eq!(with_row(&[a, other.items[1]]), Mismatch::Foreign);
    let foreign = investigate(&other.theory, &other.reverse).countermodel;
    assert_eq!(
        refused(theory, reverse, &foreign.unwrap()),
        Mismatch::Foreign
    );

    let Term::Const(item) = *theory.terms().term(a).unwrap() else {
        panic!("an item is a constant");
    };
    let mut tables = model.tables.to_vec();
    tables.push(Table {
        sign: Sign::Positive,
        relation: item,
        rows: Box::default(),
    });
    let table = u32::try_from(model.tables.len()).unwrap();
    let evidence = interpretation(theory, tables);
    assert_eq!(
        refused(theory, reverse, &evidence),
        Mismatch::Table { table }
    );
}

/// INVARIANT: the checker refuses a derivation at the first obligation it
/// fails and names it. Each case changes a proof the checker accepts: a
/// truncated proof, a rule tag that names no rule or another rule, a
/// premise that is its own step or a later one, a premise that concludes
/// another literal, a missing premise and a claim the theory does not hold.
#[test]
fn a_corrupted_derivation_is_refused_at_its_first_failed_obligation() {
    let case = chained();
    let Chained {
        theory,
        request,
        items,
        ..
    } = &case;
    let control = derivation(theory, case.proof());
    assert!(engine().verify(theory, request, &control).is_ok());

    let prefix = |length: usize| {
        let steps = case.proof()[..length].to_vec();
        refused(theory, request, &derivation(theory, steps))
    };
    assert_eq!(prefix(0), Mismatch::Empty);
    assert_eq!(prefix(1), Mismatch::Conclusion);
    assert_eq!(prefix(2), Mismatch::Conclusion);

    let ending = |rule, premises: &[u32]| {
        let evidence = case.ending(rule, items, premises);
        refused(theory, request, &evidence)
    };
    assert_eq!(ending(9, &[0, 1]), Mismatch::Rule { step: 2 });
    let other = Mismatch::Substitution {
        step: 2,
        expected: 2,
        found: 3,
    };
    assert_eq!(ending(1, &[0, 1]), other);
    assert_eq!(ending(0, &[0, 2]), Mismatch::Order { step: 2, port: 1 });
    assert_eq!(ending(0, &[3, 1]), Mismatch::Order { step: 2, port: 0 });
    assert_eq!(ending(0, &[1, 0]), Mismatch::Premise { step: 2, port: 0 });
    let missing = Mismatch::Ports {
        step: 2,
        expected: 2,
        found: 1,
    };
    assert_eq!(ending(0, &[0]), missing);

    let mut steps = case.proof();
    steps[1] = Step::Claim(7);
    let unknown = refused(theory, request, &derivation(theory, steps));
    assert_eq!(unknown, Mismatch::Claim { step: 1 });
}

/// INVARIANT: a substitution gives each variable of its rule one constant
/// of the type of the variable, from this instance of the theory. The
/// checker refuses a substitution of the wrong length, a term of another
/// sort, a term with a variable in it, values in another order, a term of
/// another instance of the same theory and evidence about another theory.
#[test]
fn a_substitution_that_does_not_fit_its_rule_is_refused() {
    let case = chained();
    let Chained {
        theory,
        request,
        items,
        here,
        ..
    } = &case;
    let [a, b, c] = *items;
    let ending = |rule, substitution: &[TermId], premises: &[u32]| {
        let evidence = case.ending(rule, substitution, premises);
        refused(theory, request, &evidence)
    };
    let short = Mismatch::Substitution {
        step: 2,
        expected: 3,
        found: 2,
    };
    assert_eq!(ending(0, &[a, b], &[0, 1]), short);
    let mistyped = Mismatch::Sort {
        step: 2,
        variable: 1,
    };
    assert_eq!(ending(0, &[a, *here, c], &[0, 1]), mistyped);
    let variable = theory.arguments(theory.rules()[0].head[0].term).unwrap()[0];
    let open = Mismatch::Open {
        step: 2,
        variable: 0,
    };
    assert_eq!(ending(0, &[variable, b, c], &[0, 1]), open);
    let reversed = Mismatch::Premise { step: 2, port: 0 };
    assert_eq!(ending(0, &[c, b, a], &[0, 1]), reversed);
    assert_eq!(ending(1, &[a, b], &[0]), Mismatch::Conclusion);

    let twin = chained();
    assert_eq!(twin.theory.snapshot(), theory.snapshot());
    let foreign = derivation(theory, twin.proof());
    assert_eq!(refused(theory, request, &foreign), Mismatch::Foreign);

    let found = accounts(Force::Asserted, false).theory.snapshot();
    let moved = Evidence {
        snapshot: found,
        ..derivation(theory, case.proof())
    };
    let expected = theory.snapshot();
    let elsewhere = Mismatch::Snapshot { expected, found };
    assert_eq!(refused(theory, request, &moved), elsewhere);
}

/// INVARIANT: a premise used for two body literals of one rule keeps two
/// ports. The proof that `a` chains to itself names the one claim twice,
/// and the same step with one premise is refused.
#[test]
fn a_premise_used_twice_keeps_two_ports() {
    let mut world = World::new();
    let a = world.order.individual("a");
    let reflexive = world.order.less(a, a);
    world.order.assert(reflexive);
    world.chaining();
    let goal = world.atom(world.chain, &[a, a]);
    let query = world.query(goal);
    let theory = world.prepare();
    let request = asked(query, &["survey"], GRANTED.steps);
    let item = operands(&theory, 0)[0];
    let ending = |premises: &[u32]| {
        let step = Step::Rule {
            rule: 0,
            substitution: [item; 3].into(),
            premises: premises.into(),
        };
        derivation(&theory, vec![Step::Claim(0), step])
    };
    let report = investigate(&theory, &request);
    assert_eq!(report.information, Information::Supported);
    assert_eq!(report.proof, Some(ending(&[0, 0])));
    let collapsed = Mismatch::Ports {
        step: 1,
        expected: 2,
        found: 1,
    };
    assert_eq!(refused(&theory, &request, &ending(&[0])), collapsed);
}

/// INVARIANT: an attempt takes no step past its ceiling. At the ceiling
/// equal to its work it completes and reports that work. At every smaller
/// ceiling it stops with the budget exhausted, reports the work it
/// consumed, no evidence and an undetermined answer. A check stops in the
/// same way.
#[test]
fn an_attempt_stops_below_the_ceiling_its_work_needs_and_decides_nothing() {
    let case = chained();
    let Chained {
        theory, request, ..
    } = &case;
    let within = |steps: u64| capped(request, steps);
    let needed = investigate(theory, request).attempt.unwrap().work.steps;
    let exact = investigate(theory, &within(needed));
    assert_eq!(exact.evaluation, Evaluation::Completed);
    assert_eq!(exact.information, Information::Supported);
    assert_eq!(exact.attempt.unwrap().work.steps, needed);

    for steps in 0..needed {
        let report = investigate(theory, &within(steps));
        let Evaluation::Stopped(Stop::BudgetExhausted(bound)) = report.evaluation else {
            panic!("a ceiling of {steps} steps did not stop the attempt");
        };
        assert_eq!((bound.name, bound.limit), ("steps", steps));
        assert!(bound.observed > steps);
        assert_eq!(report.information, Information::Undetermined);
        assert_eq!(report.completeness, Completeness::Incomplete);
        let evidence = (report.proof, report.counterproof, report.countermodel);
        assert_eq!(evidence, (None, None, None));
        assert!(report.attempt.unwrap().work.steps <= steps);
    }
    let last = investigate(theory, &within(needed - 1));
    assert!(last.attempt.unwrap().work.steps > 0);

    let proof = derivation(theory, case.proof());
    let stopped = engine().verify(theory, &within(0), &proof);
    assert!(matches!(
        stopped,
        Err(Unverified::Stopped(Stop::BudgetExhausted(_)))
    ));
}

/// INVARIANT: an attempt reserves steps for each part before it reads it,
/// in evaluation and in every check, so its work is the sum over those
/// parts and none is free. Over the chained theory, evaluation takes 187
/// steps: 25 to read the question, two rules, three claims and one scope,
/// to order the relations and to read the chaining rule, 29 to give the
/// three items ids in the order of their digests, 6 to give the three
/// patterns of the chaining rule those ids, 28 to state two `lt` facts,
/// 98 to derive one `chain` fact from them, and 1 for the opposite
/// relation, which no rule concludes and no claim states. Of the 98, 1
/// finds no stated `chain` row, 6 open the one application of the
/// chaining rule (1 for the rule, 3 for its variables and 2 for its body
/// literals), 22 pay for row traffic, 42 for join buffers, 5 for a
/// reader of each variable and literal, and 22 to store the row and
/// record the fact. The first join reserves 20 entries
/// and the second 22, with a prefix key and one more result column.
///
/// The question is then sought in the rows: 2 steps for its terms and 3
/// to find `chain(a, c)`, or 1 to miss the converse. The proof of three
/// steps takes 23 more to build and 21 to check. The empty table of the
/// opposite takes 2 to build and 11 to check: 2 of those read the operand
/// types of its relation. The three tables that answer the converse take
/// 22 to build and 62 to check: 6 read the operand types of the three
/// relations, and 5 read the two body literals and the three variables of
/// the chaining rule.
#[test]
fn an_attempt_charges_every_part_it_reads_in_evaluation_and_in_checking() {
    let case = chained();
    let theory = &case.theory;
    let least = |request: &Request, evidence: &Evidence| {
        let finishes = |steps: &u64| {
            let request = capped(request, *steps);
            engine().verify(theory, &request, evidence).is_ok()
        };
        (0..=GRANTED.steps).find(finishes)
    };
    let forward = investigate(theory, &case.request);
    let (proof, model) = (forward.proof.unwrap(), forward.countermodel.unwrap());
    assert_eq!(least(&case.request, &proof), Some(21));
    assert_eq!(least(&case.request, &model), Some(11));
    assert_eq!(
        forward.attempt.unwrap().work.steps,
        187 + 5 + 23 + 21 + 2 + 11
    );

    let reverse = investigate(theory, &case.reverse);
    assert_eq!(reverse.information, Information::Neither);
    let model = reverse.countermodel.unwrap();
    assert_eq!(least(&case.reverse, &model), Some(62));
    assert_eq!(reverse.attempt.unwrap().work.steps, 187 + 3 + 22 + 62);
}

/// INVARIANT: a cancelled attempt takes no step after the cancellation and
/// reports it. A flag set before the attempt begins stops it at its first
/// reservation, so the attempt reports no work and no evidence.
#[test]
fn a_cancelled_attempt_stops_at_its_next_step_and_reports_the_cancellation() {
    let Chained {
        theory, request, ..
    } = chained();
    let cancellation = Cancellation::new();
    cancellation.cancel();
    let report = engine().investigate(&theory, &request, &cancellation);
    assert_eq!(report.evaluation, Evaluation::Stopped(Stop::Cancelled));
    assert_eq!(report.information, Information::Undetermined);
    assert_eq!(report.completeness, Completeness::Incomplete);
    assert_eq!(report.attempt.unwrap().work.steps, 0);
    let evidence = (report.proof, report.counterproof, report.countermodel);
    assert_eq!(evidence, (None, None, None));
}

/// INVARIANT: a question that depends on an atom with an applied operand is
/// reported as unsupported at that operand and is not evaluated, whether a
/// claim or a rule holds the atom. The checker refuses a derivation that
/// uses the atom, and a substitution that gives a variable an application.
#[test]
fn a_question_that_depends_on_an_applied_operand_is_not_evaluated() {
    let mut world = World::new();
    let (a, b) = (world.order.individual("a"), world.order.individual("b"));
    let item = world.order.item;
    let successor = world.order.draft.arrow(item, item).unwrap();
    let symbol = world.order.draft.symbol("next", successor).unwrap();
    let next = world.order.draft.constant(symbol).unwrap();
    let after = world.atom(next, &[a]);
    let stated = world.order.less(after, b);
    world.order.assert(stated);
    world.chaining();
    let (x, x_term) = world.order.variable("x");
    let shifted = world.atom(next, &[x_term]);
    let (body, head) = (
        world.atom(world.top, &[x_term]),
        world.atom(world.same, &[shifted]),
    );
    world.rule(&[x], &[Literal::positive(body)], Literal::positive(head));
    let (goal, ruled) = (world.order.less(a, b), world.atom(world.same, &[a]));
    let (query, ruled) = (world.query(goal), world.query(ruled));
    let theory = world.prepare();
    let request = asked(query, &["survey"], GRANTED.steps);

    let law = theory.rules().iter().find(|law| law.body.len() == 1);
    let atom = law.unwrap().head[0].occurrence;
    let part = Unsupported::Operand { atom, position: 0 };
    let report = investigate(&theory, &asked(ruled, &["survey"], GRANTED.steps));
    assert_eq!(report.evaluation, Evaluation::Unsupported(part));

    let atom = theory.claims()[0].content.occurrence;
    let part = Unsupported::Operand { atom, position: 0 };
    let report = investigate(&theory, &request);
    assert_eq!(report.evaluation, Evaluation::Unsupported(part));
    assert_eq!(report.information, Information::NotEvaluated);
    assert_eq!(report.completeness, Completeness::Unknown);
    assert_eq!(report.preservation, Preservation::Inapplicable);
    assert!(report.attempt.is_some());
    let evidence = (report.proof, report.counterproof, report.countermodel);
    assert_eq!(evidence, (None, None, None));

    let cited = derivation(&theory, vec![Step::Claim(0)]);
    let mismatch = refused(&theory, &request, &cited);
    assert_eq!(mismatch, Mismatch::Unsupported(part));
    let [applied, constant] = operands(&theory, 0)[..] else {
        panic!("a comparison has two operands");
    };
    let step = Step::Rule {
        rule: 0,
        substitution: [applied, constant, constant].into(),
        premises: [0, 0].into(),
    };
    let mismatch = refused(&theory, &request, &derivation(&theory, vec![step]));
    let value = Mismatch::Value {
        step: 0,
        variable: 0,
    };
    assert_eq!(mismatch, value);
}

/// INVARIANT: a listed variable that no body literal binds has no value the
/// evaluator can find. A question that depends on such a rule is reported
/// as unsupported. The checker needs no value from the body: it accepts a
/// derivation that states one, and refuses an interpretation that lacks the
/// head.
#[test]
fn a_rule_whose_body_leaves_a_variable_unbound_is_not_evaluated() {
    let mut world = World::new();
    let a = world.order.individual("a");
    let reflexive = world.order.less(a, a);
    world.order.assert(reflexive);
    let (x, x_term) = world.order.variable("x");
    let (y, _) = world.order.variable("y");
    let body = world.order.less(x_term, x_term);
    let head = world.atom(world.gt, &[x_term, x_term]);
    world.rule(&[x, y], &[Literal::positive(body)], Literal::positive(head));
    let goal = world.atom(world.gt, &[a, a]);
    let query = world.query(goal);
    let theory = world.prepare();
    let request = asked(query, &["survey"], GRANTED.steps);

    let part = Unsupported::Variable {
        rule: 0,
        variable: 1,
    };
    let report = investigate(&theory, &request);
    assert_eq!(report.evaluation, Evaluation::Unsupported(part));
    assert_eq!(report.information, Information::NotEvaluated);

    let item = operands(&theory, 0)[0];
    let applied = Step::Rule {
        rule: 0,
        substitution: [item, item].into(),
        premises: [0].into(),
    };
    let proof = derivation(&theory, vec![Step::Claim(0), applied]);
    let judgment = engine().verify(&theory, &request, &proof).unwrap();
    assert_eq!(judgment.finding(), Finding::Holds(Sign::Positive));

    let table = |relation, rows: &[[TermId; 2]]| Table {
        sign: Sign::Positive,
        relation,
        rows: rows.iter().map(|row| row.as_slice().into()).collect(),
    };
    let tables = vec![
        table(theory.claims()[0].content.relation, &[[item, item]]),
        table(theory.rules()[0].head[0].relation, &[]),
    ];
    let mismatch = refused(&theory, &request, &interpretation(&theory, tables));
    assert_eq!(mismatch, Mismatch::Law { rule: 0 });
}

/// INVARIANT: a request that is not admitted is reported as invalid input
/// with its diagnostics. Nothing is evaluated or checked, and no attempt is
/// recorded.
#[test]
fn an_inadmissible_request_is_invalid_input_and_nothing_is_evaluated() {
    let case = chained();
    let broad = capped(&case.request, WIDE.steps + 1);
    let report = investigate(&case.theory, &broad);
    let Input::Invalid(rejection) = &report.input else {
        panic!("a request broader than the grant was admitted");
    };
    assert_eq!(rejection.diagnostics().len(), 1);
    assert_eq!(report.evaluation, Evaluation::Inapplicable);
    assert_eq!(report.information, Information::NotEvaluated);
    assert_eq!(report.preservation, Preservation::Inapplicable);
    assert_eq!(report.attempt, None);

    let proof = derivation(&case.theory, case.proof());
    let unverified = engine().verify(&case.theory, &broad, &proof);
    assert_eq!(unverified, Err(Unverified::Input(rejection.clone())));
}

/// INVARIANT: an answer is read from the judgments of the checker and never
/// from a proposal. A search that proposed the claim that `a` is below `b`
/// as a derivation that `b` is below `a` reports a failed evaluation, no
/// evidence and an undetermined answer. An engine that trusted its search
/// would report the comparison as supported. A search that proposed nothing
/// decides nothing either, and its attempt is incomplete.
#[test]
fn a_proposal_the_checker_refuses_is_not_reported_and_decides_nothing() {
    let Accounts {
        theory, backward, ..
    } = accounts(Force::Asserted, false);
    let request = asked(backward, &["survey"], GRANTED.steps);
    let admitted = engine().admit(&theory, &request).unwrap();
    let inputs = Inputs {
        theory: &theory,
        question: *admitted.question(),
        premises: admitted.premises(),
    };
    let converse = Body::Derivation(Derivation {
        steps: [Step::Claim(0)].into(),
    });
    let mut ledger = Ledger::new(GRANTED.steps, Amounts::UNBOUNDED, &Cancellation::new());
    let silent = report(settle(&inputs, Vec::new(), &mut ledger), None);
    assert_eq!(silent.evaluation, Evaluation::Completed);
    assert_eq!(silent.information, Information::Undetermined);
    assert_eq!(silent.completeness, Completeness::Incomplete);

    let found = settle(&inputs, vec![converse], &mut ledger);
    let report = report(found, None);
    let failed = Evaluation::Failed(Mismatch::Conclusion);
    assert_eq!(report.evaluation, failed);
    assert_eq!(report.information, Information::Undetermined);
    assert_eq!(report.completeness, Completeness::Unknown);
    let evidence = (report.proof, report.counterproof, report.countermodel);
    assert_eq!(evidence, (None, None, None));
}

/// BOUNDARY: a relation with no operands is an atom that is not an
/// application, and the one row it can hold is empty. `done` follows from
/// `ok`, and `late` needs `idle` as well, which nothing states. A reader
/// that took the empty row for no row would lose the proof of `done` and
/// refuse the countermodel of `late`, in which `ok` holds.
#[test]
fn a_relation_with_no_operands_is_answered_like_any_other() {
    let mut world = World::new();
    let prop = world.order.draft.prop().unwrap();
    let mut nullary = |name: &str| {
        let symbol = world.order.draft.symbol(name, prop).unwrap();
        world.order.draft.constant(symbol).unwrap()
    };
    let [ok, idle, done, late] = ["ok", "idle", "done", "late"].map(&mut nullary);
    world.order.assert(ok);
    world.rule(&[], &[Literal::positive(ok)], Literal::positive(done));
    let body = [Literal::positive(ok), Literal::positive(idle)];
    world.rule(&[], &body, Literal::positive(late));
    let (done, late) = (world.query(done), world.query(late));
    let theory = world.prepare();

    let report = investigate(&theory, &asked(done, &["survey"], GRANTED.steps));
    assert_eq!(report.information, Information::Supported);
    assert!(report.proof.is_some());

    let report = investigate(&theory, &asked(late, &["survey"], GRANTED.steps));
    assert_eq!(report.information, Information::Neither);
    let Some(Body::Interpretation(model)) = report.countermodel.map(|model| model.body) else {
        panic!("a question that does not follow has a countermodel");
    };
    let rows = |table: &Table| table.rows.iter().map(|row| row.len()).collect::<Vec<_>>();
    let held: Vec<_> = model.tables.iter().map(rows).collect();
    assert_eq!(held.iter().filter(|rows| **rows == [0]).count(), 1);
    assert_eq!(
        held.iter().filter(|rows| rows.is_empty()).count(),
        held.len() - 1
    );
}

/// A relation of the generated theories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Relation {
    Lt,
    Gt,
    Chain,
    Same,
    Top,
    Between,
}

/// A literal: its sign, its relation and its operands. An operand numbers a
/// variable in a law and an item in a statement.
type Shape = (Sign, Relation, &'static [usize]);

/// A ground literal over numbered items.
type Fact = (Sign, Relation, Vec<usize>);

/// A rule over numbered variables.
struct Law {
    variables: usize,
    body: &'static [Shape],
    head: Shape,
}

/// A claim: its content, whether the audit makes it, and its force.
type Statement = (Shape, bool, Force);

/// The items of a generated theory and the relations asked about, each
/// with the number of its operands.
struct Frame {
    items: usize,
    relations: &'static [(Relation, u32)],
}

/// Two items and the relations the laws conclude.
const PAIR: Frame = Frame {
    items: 2,
    relations: &[
        (Relation::Lt, 2),
        (Relation::Gt, 2),
        (Relation::Chain, 2),
        (Relation::Same, 1),
        (Relation::Top, 1),
    ],
};

const LAWS: [Law; 6] = [
    // gt(Y, X) when lt(X, Y)
    Law {
        variables: 2,
        body: &[(Sign::Positive, Relation::Lt, &[0, 1])],
        head: (Sign::Positive, Relation::Gt, &[1, 0]),
    },
    // not lt(Y, X) when lt(X, Y)
    Law {
        variables: 2,
        body: &[(Sign::Positive, Relation::Lt, &[0, 1])],
        head: (Sign::Negative, Relation::Lt, &[1, 0]),
    },
    // chain(X, Z) when lt(X, Y) and lt(Y, Z)
    Law {
        variables: 3,
        body: &[
            (Sign::Positive, Relation::Lt, &[0, 1]),
            (Sign::Positive, Relation::Lt, &[1, 2]),
        ],
        head: (Sign::Positive, Relation::Chain, &[0, 2]),
    },
    // not gt(X, Y) when not lt(Y, X)
    Law {
        variables: 2,
        body: &[(Sign::Negative, Relation::Lt, &[1, 0])],
        head: (Sign::Negative, Relation::Gt, &[0, 1]),
    },
    // same(X) when lt(X, X)
    Law {
        variables: 1,
        body: &[(Sign::Positive, Relation::Lt, &[0, 0])],
        head: (Sign::Positive, Relation::Same, &[0]),
    },
    // top(X) when chain(X, Y) and gt(Y, X)
    Law {
        variables: 2,
        body: &[
            (Sign::Positive, Relation::Chain, &[0, 1]),
            (Sign::Positive, Relation::Gt, &[1, 0]),
        ],
        head: (Sign::Positive, Relation::Top, &[0]),
    },
];

const STATED: [Statement; 5] = [
    (
        (Sign::Positive, Relation::Lt, &[0, 1]),
        false,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Lt, &[1, 0]),
        true,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Lt, &[0, 0]),
        true,
        Force::Asserted,
    ),
    (
        (Sign::Negative, Relation::Lt, &[0, 1]),
        true,
        Force::Asserted,
    ),
    (
        (Sign::Positive, Relation::Lt, &[1, 1]),
        false,
        Force::Quoted,
    ),
];

/// Every atom of every relation of a frame over its items, by relation
/// and then with the first operand slowest.
fn questions(frame: &Frame) -> Vec<(Relation, Vec<usize>)> {
    let mut questions = Vec::new();
    for &(relation, arity) in frame.relations {
        for code in 0..frame.items.pow(arity) {
            let item = |place: u32| code / frame.items.pow(arity - 1 - place) % frame.items;
            questions.push((relation, (0..arity).map(item).collect()));
        }
    }
    questions
}

/// The entries of a pool that a mask selects.
fn chosen<T>(pool: &[T], mask: usize) -> Vec<&T> {
    let selected = |(place, _): &(usize, &T)| mask >> place & 1 == 1;
    let entries = pool.iter().enumerate().filter(selected);
    entries.map(|(_, entry)| entry).collect()
}

/// The literals that follow from the asserted statements of these scopes,
/// by trying every assignment of items to the variables of every law until
/// nothing new follows.
fn consequences(
    laws: &[&Law],
    stated: &[&Statement],
    scopes: &[&str],
    items: usize,
) -> BTreeSet<Fact> {
    let selected = |audit: bool| scopes.contains(if audit { &"audit" } else { &"survey" });
    let mut known = BTreeSet::new();
    for ((sign, relation, items), audit, force) in stated {
        if *force == Force::Asserted && selected(*audit) {
            known.insert((*sign, *relation, items.to_vec()));
        }
    }
    loop {
        let before = known.len();
        for law in laws {
            let width = u32::try_from(law.variables).unwrap();
            for code in 0..items.pow(width) {
                let instance = |(sign, relation, operands): &Shape| {
                    let value =
                        |place: &usize| code / items.pow(u32::try_from(*place).unwrap()) % items;
                    (*sign, *relation, operands.iter().map(value).collect())
                };
                if law
                    .body
                    .iter()
                    .all(|literal| known.contains(&instance(literal)))
                {
                    known.insert(instance(&law.head));
                }
            }
        }
        if known.len() == before {
            return known;
        }
    }
}

impl World {
    /// A literal whose operands number entries of `terms`.
    fn literal(
        &mut self,
        sign: Sign,
        relation: Relation,
        operands: &[usize],
        terms: &[TermRef],
    ) -> Literal {
        let relation = match relation {
            Relation::Lt => self.order.lt,
            Relation::Gt => self.gt,
            Relation::Chain => self.chain,
            Relation::Same => self.same,
            Relation::Top => self.top,
            Relation::Between => self.between,
        };
        let operands: Vec<TermRef> = operands.iter().map(|&operand| terms[operand]).collect();
        let atom = self.atom(relation, &operands);
        match sign {
            Sign::Positive => Literal::positive(atom),
            Sign::Negative => Literal::negative(atom),
        }
    }
}

/// The theory of these laws and statements over the items of a frame, with
/// one query for each of its `questions`.
fn generated(
    laws: &[&Law],
    stated: &[&Statement],
    frame: &Frame,
) -> (PreparedTheory, Vec<QueryRef>) {
    let mut world = World::new();
    let names = ["a", "b", "c", "d", "e"].iter().take(frame.items);
    let items: Vec<TermRef> = names.map(|name| world.order.individual(name)).collect();
    for (place, law) in laws.iter().enumerate() {
        let mut variables = Vec::new();
        let mut terms = Vec::new();
        for variable in 0..law.variables {
            let (declared, term) = world.order.variable(&format!("r{place}v{variable}"));
            variables.push(declared);
            terms.push(term);
        }
        let mut read =
            |(sign, relation, operands): &Shape| world.literal(*sign, *relation, operands, &terms);
        let body: Vec<Literal> = law.body.iter().map(&mut read).collect();
        let head = read(&law.head);
        world.rule(&variables, &body, head);
    }
    for ((sign, relation, operands), audit, force) in stated {
        let literal = world.literal(*sign, *relation, operands, &items);
        let scope = if *audit {
            world.audit
        } else {
            world.order.survey
        };
        world.state(literal, scope, *force);
    }
    let mut queries = Vec::new();
    for (relation, operands) in questions(frame) {
        let Literal { atom, .. } = world.literal(Sign::Positive, relation, &operands, &items);
        queries.push(world.query(atom));
    }
    (world.prepare(), queries)
}

/// The scope selections the generated theories are asked under.
const SELECTIONS: [&[&str]; 3] = [&["survey"], &["audit"], &["survey", "audit"]];

/// Asks every question of a frame under one selection and checks each
/// answer, and the evidence it carries, against the consequences the
/// reference found. Returns the reports in the order of the questions.
fn answered(
    theory: &PreparedTheory,
    queries: &[QueryRef],
    known: &BTreeSet<Fact>,
    frame: &Frame,
    scopes: &[&str],
) -> Vec<Report> {
    let mut reports = Vec::new();
    for (query, (relation, items)) in queries.iter().zip(questions(frame)) {
        let holds = |sign| known.contains(&(sign, relation, items.clone()));
        let (supported, opposed) = (holds(Sign::Positive), holds(Sign::Negative));
        let expected = match (supported, opposed) {
            (true, true) => Information::Both,
            (true, false) => Information::Supported,
            (false, true) => Information::Opposed,
            (false, false) => Information::Neither,
        };
        let report = investigate(theory, &asked(*query, scopes, WIDE.steps));
        assert_eq!(report.evaluation, Evaluation::Completed);
        assert_eq!(
            report.information, expected,
            "{relation:?}{items:?} in {scopes:?}"
        );
        assert_eq!(report.proof.is_some(), supported);
        assert_eq!(report.counterproof.is_some(), opposed);
        assert_eq!(report.countermodel.is_some(), !(supported && opposed));
        reports.push(report);
    }
    reports
}

/// INVARIANT: on every question of every scope selection over theories of
/// two items, the engine gives the answer of a reference that tries every
/// assignment. The theories are every subset of six laws under all the
/// statements and every subset of the statements under all the laws. Some
/// answer differs between the survey alone and both scopes, which defeats
/// an evaluator that ignores scope, and some differs between a comparison
/// and its converse, which defeats one that ignores operand order.
#[test]
fn the_engine_agrees_with_a_reference_that_tries_every_assignment() {
    let (all_laws, all_stated) = (chosen(&LAWS, usize::MAX), chosen(&STATED, usize::MAX));
    let by_laws = (0..1 << LAWS.len()).map(|mask| (chosen(&LAWS, mask), all_stated.clone()));
    let by_stated = (0..1 << STATED.len()).map(|mask| (all_laws.clone(), chosen(&STATED, mask)));
    let (mut by_scope, mut by_order) = (false, false);
    for (laws, stated) in by_laws.chain(by_stated) {
        let (theory, queries) = generated(&laws, &stated, &PAIR);
        let mut answers = Vec::new();
        for scopes in SELECTIONS {
            let known = consequences(&laws, &stated, scopes, PAIR.items);
            let reports = answered(&theory, &queries, &known, &PAIR, scopes);
            answers.extend(reports.iter().map(|report| report.information));
        }
        let asked = queries.len();
        by_scope |= answers[..asked] != answers[2 * asked..];
        by_order |= answers[1] != answers[2];
    }
    assert!(by_scope && by_order);
}

/// `a` is below `c` through `b` and through `d` in the survey, and the audit
/// repeats that `a` is below `b` and below `d`. A chain is two steps of `lt`,
/// `lt` is asymmetric, and `gt(Z, X)` follows from `chain(X, Z)` and, by a
/// second rule, from two steps of `lt`. The items, the claims and the rules
/// are declared in one order or in the opposite one. The requests ask from
/// the survey whether `a` chains to `c` and whether `c` chains to `a`, and
/// from both scopes whether `c` is above `a`.
fn forked(reversed: bool) -> (PreparedTheory, [Request; 3]) {
    let mut world = World::new();
    let (survey, audit) = (world.order.survey, world.audit);
    let mut names = ["a", "b", "c", "d"];
    let mut pairs = [
        ("a", "b", survey),
        ("b", "c", survey),
        ("a", "d", survey),
        ("d", "c", survey),
        ("a", "b", audit),
        ("a", "d", audit),
    ];
    let mut laws: [fn(&mut World); 4] = [
        World::chaining,
        World::above_a_chain,
        World::above_in_two_steps,
        |world| world.order.asymmetry("x", "y"),
    ];
    if reversed {
        names.reverse();
        pairs.reverse();
        laws.reverse();
    }
    let items: BTreeMap<&str, TermRef> = names
        .iter()
        .map(|&name| (name, world.order.individual(name)))
        .collect();
    for (lower, upper, scope) in pairs {
        let atom = world.order.less(items[lower], items[upper]);
        world.state(Literal::positive(atom), scope, Force::Asserted);
    }
    for law in laws {
        law(&mut world);
    }
    let goal = world.atom(world.chain, &[items["a"], items["c"]]);
    let converse = world.atom(world.chain, &[items["c"], items["a"]]);
    let above = world.atom(world.gt, &[items["c"], items["a"]]);
    let [query, reverse, higher] = [goal, converse, above].map(|atom| world.query(atom));
    let requests = [
        asked(query, &["survey"], WIDE.steps),
        asked(reverse, &["survey"], WIDE.steps),
        asked(higher, &["survey", "audit"], WIDE.steps),
    ];
    (world.prepare(), requests)
}

/// INVARIANT: an answer follows the content of a theory and not the order of
/// its declarations. Two drafts that declare one theory in opposite orders
/// return the same fields, the same work and the same evidence identities. A
/// search that keeps the first derivation in declaration order chains through
/// `b` in one and through `d` in the other. For `c` above `a` it applies the
/// first of the two rules with that head and reads the first of the two
/// claims of one atom, and each is another rule and another claim in the
/// other draft. An identity over positions differs for the same derivation.
#[test]
fn an_answer_follows_the_content_of_a_theory_and_not_its_declaration_order() {
    let ((theory, requests), (twin, twins)) = (forked(false), forked(true));
    assert_eq!(theory.snapshot(), twin.snapshot());
    let expected = [
        Information::Supported,
        Information::Neither,
        Information::Supported,
    ];
    for ((request, other), information) in requests.iter().zip(&twins).zip(expected) {
        let (report, mirror) = (investigate(&theory, request), investigate(&twin, other));
        assert_eq!(report.evaluation, Evaluation::Completed);
        assert_eq!(report.information, information);
        assert_eq!(mirror.information, information);
        assert_eq!(report.attempt, mirror.attempt);
        assert_eq!(report.identities, mirror.identities);
        let present = report.identities;
        assert_eq!(present.proof.is_some(), report.proof.is_some());
        assert_eq!(
            present.counterproof.is_some(),
            report.counterproof.is_some()
        );
        assert_eq!(
            present.countermodel.is_some(),
            report.countermodel.is_some()
        );
        assert!(present.countermodel.is_some());
    }
}

/// INVARIANT: the identity of a derivation covers what it concludes and how.
/// A renumbering and a step the conclusion does not rest on keep it. Another
/// order of the premise ports, another value of a variable and a shorter
/// derivation change it. A derivation with no identity names the part that
/// has none.
#[test]
fn the_identity_of_a_derivation_covers_its_content_and_not_its_numbering() {
    let chained = chained();
    let theory = &chained.theory;
    let stated = derivation(theory, chained.proof())
        .identity(theory)
        .unwrap();
    let renumbered = vec![
        Step::Claim(2),
        Step::Claim(1),
        Step::Claim(0),
        Step::Rule {
            rule: 0,
            substitution: chained.items.into(),
            premises: [2, 1].into(),
        },
    ];
    assert_eq!(derivation(theory, renumbered).identity(theory), Ok(stated));

    let crossed = chained.ending(0, &chained.items, &[1, 0]);
    assert_ne!(crossed.identity(theory), Ok(stated));
    let [a, b, _] = chained.items;
    let valued = chained.ending(0, &[a, b, a], &[0, 1]);
    assert_ne!(valued.identity(theory), Ok(stated));
    let shorter = derivation(theory, vec![Step::Claim(0)]);
    assert_ne!(shorter.identity(theory), Ok(stated));

    let empty = derivation(theory, Vec::new());
    assert_eq!(empty.identity(theory), Err(Mismatch::Empty));
    let absent = derivation(theory, vec![Step::Claim(9)]);
    assert_eq!(absent.identity(theory), Err(Mismatch::Claim { step: 0 }));
    let later = chained.ending(0, &chained.items, &[0, 2]);
    let order = Mismatch::Order { step: 2, port: 1 };
    assert_eq!(later.identity(theory), Err(order));
    let other = unrelated().theory;
    let found = derivation(theory, chained.proof()).identity(&other);
    assert!(matches!(found, Err(Mismatch::Snapshot { .. })));
}

/// INVARIANT: the identity of an interpretation covers the rows of each
/// signed relation it closes. The order of tables and rows, a relation split
/// over two tables and a repeated row keep it. A further row changes it, and
/// so does a table with no row, which closes a relation that was open. So do
/// another entry of a row, the other sign of a table and another symbol of a
/// table.
#[test]
fn the_identity_of_an_interpretation_covers_its_rows_and_the_relations_it_closes() {
    let unrelated = unrelated();
    let theory = &unrelated.theory;
    let [a, b] = unrelated.stated;
    let identity = |tables: Vec<Table>| interpretation(theory, tables).identity(theory).unwrap();
    let least = identity(unrelated.least());
    let rearranged = vec![
        unrelated.table(Sign::Negative, &[[b, a], [b, a]]),
        unrelated.table(Sign::Positive, &[]),
        unrelated.table(Sign::Positive, &[[a, b]]),
    ];
    assert_eq!(identity(rearranged), least);

    let larger = vec![
        unrelated.table(Sign::Positive, &[[a, b], [b, a]]),
        unrelated.table(Sign::Negative, &[[b, a]]),
    ];
    assert_ne!(identity(larger), least);
    let open = identity(vec![unrelated.table(Sign::Positive, &[[a, b]])]);
    let closed = vec![
        unrelated.table(Sign::Positive, &[[a, b]]),
        unrelated.table(Sign::Negative, &[]),
    ];
    assert_ne!(identity(closed), open);

    let turned = unrelated.table(Sign::Positive, &[[b, a]]);
    assert_ne!(identity(vec![turned]), open);
    let opposed = unrelated.table(Sign::Negative, &[[a, b]]);
    assert_ne!(identity(vec![opposed]), open);
    let Ok(&Term::Const(named)) = theory.terms().term(a) else {
        panic!("the operand of a claim is a constant");
    };
    let renamed = Table {
        relation: named,
        ..unrelated.table(Sign::Positive, &[[a, b]])
    };
    assert_ne!(identity(vec![renamed]), open);
}
