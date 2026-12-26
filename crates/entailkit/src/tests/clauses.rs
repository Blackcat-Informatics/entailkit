// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Admission of clauses: the heads it lowers and the clauses it refuses.

use alloc::vec::Vec;

use super::{Fault, Order, fault};
use crate::{Cause, Kind, Literal, Premise, SymbolRef, TermRef, TheoryError, TypeRef, VariableRef};

/// A draft of comparisons with the unary relations `p` and `q`, the
/// variables `x` and `n`, and the atoms `p(x)`, `q(x)` and `q(n)`.
struct Clauses {
    order: Order,
    q_symbol: SymbolRef,
    x: VariableRef,
    n: VariableRef,
    px: Literal,
    qx: Literal,
    qn: Literal,
    unary: TypeRef,
}

impl Clauses {
    fn new() -> Self {
        let mut order = Order::new();
        let prop = order.draft.prop().unwrap();
        let unary = order.draft.arrow(order.item, prop).unwrap();
        let p_symbol = order.draft.symbol("p", unary).unwrap();
        let q_symbol = order.draft.symbol("q", unary).unwrap();
        let p = order.draft.constant(p_symbol).unwrap();
        let q = order.draft.constant(q_symbol).unwrap();
        let (x, x_term) = order.variable("x");
        let (n, n_term) = order.variable("n");
        let mut atom = |relation: TermRef, term: TermRef| {
            Literal::positive(order.draft.apply(relation, &[term]).unwrap())
        };
        let (px, qx, qn) = (atom(p, x_term), atom(q, x_term), atom(q, n_term));
        Self {
            order,
            q_symbol,
            x,
            n,
            px,
            qx,
            qn,
            unary,
        }
    }

    /// States a clause over `x` with the body `p(x)`.
    fn clause(&mut self, existentials: &[VariableRef], disjuncts: &[&[Literal]]) {
        let body = [Premise::Literal(self.px)];
        let draft = &mut self.order.draft;
        draft
            .clause(&[self.x], existentials, &body, disjuncts)
            .unwrap();
    }

    fn refused(&self) -> Vec<Fault> {
        self.order.refused()
    }
}

/// The one fault of a clause refused at a path.
fn refusal(kind: Kind, path: &str, cause: TheoryError) -> [Fault; 1] {
    [fault(kind, path, Cause::Theory(cause))]
}

/// INVARIANT: no evaluator covers a disjunctive head, so it is refused and
/// never read as one of its disjuncts.
#[test]
fn a_disjunctive_head_is_refused() {
    let mut case = Clauses::new();
    let (first, second) = (case.qx, case.px);
    case.clause(&[], &[&[first], &[second]]);
    let error = TheoryError::DisjunctiveHead;
    let expected = refusal(Kind::Unsupported, "rules[0].head", error);
    assert_eq!(case.refused(), expected);
}

/// INVARIANT: a head of no atom, whether no disjunct or an empty
/// conjunction, is refused and not dropped.
#[test]
fn a_head_of_no_atom_is_refused() {
    for disjuncts in [&[] as &[&[Literal]], &[&[]]] {
        let mut case = Clauses::new();
        case.clause(&[], disjuncts);
        let expected = refusal(Kind::Unsupported, "rules[0].head", TheoryError::EmptyHead);
        assert_eq!(case.refused(), expected);
    }
}

/// INVARIANT: negation as failure in a body is refused at its premise and
/// is not read as the literal it negates.
#[test]
fn negation_as_failure_in_a_body_is_refused() {
    let mut case = Clauses::new();
    let body = [
        Premise::Literal(case.px),
        Premise::NegationAsFailure(case.qx),
    ];
    let head: &[Literal] = &[case.qx];
    let draft = &mut case.order.draft;
    draft.clause(&[case.x], &[], &body, &[head]).unwrap();
    let error = TheoryError::NegationAsFailure;
    let expected = refusal(Kind::Unsupported, "rules[0].body[1]", error);
    assert_eq!(case.refused(), expected);
}

/// INVARIANT: a universal variable of a head is bound by the body, in a
/// rule with no body too. The same variable listed as existential is
/// admitted.
#[test]
fn a_head_variable_that_the_body_does_not_bind_is_refused() {
    let unbound = || TheoryError::UnboundHeadVariable { name: "n".into() };
    let mut case = Clauses::new();
    let head: &[Literal] = &[case.qx, case.qn];
    let body = [Premise::Literal(case.px)];
    let draft = &mut case.order.draft;
    draft
        .clause(&[case.x, case.n], &[], &body, &[head])
        .unwrap();
    let expected = refusal(Kind::InvalidInput, "rules[0].head[1]", unbound());
    assert_eq!(case.refused(), expected);

    let mut case = Clauses::new();
    case.order.draft.rule(&[case.n], &[], case.qn).unwrap();
    let expected = refusal(Kind::InvalidInput, "rules[0].head", unbound());
    assert_eq!(case.refused(), expected);

    let mut case = Clauses::new();
    let head = [case.qx, case.qn];
    case.clause(&[case.n], &[&head]);
    assert!(case.order.prepare().is_ok());
}

/// INVARIANT: an existential variable stands in the head and not in the
/// body.
#[test]
fn an_existential_variable_outside_the_head_is_refused() {
    let mut case = Clauses::new();
    let body = [Premise::Literal(case.px), Premise::Literal(case.qn)];
    let head: &[Literal] = &[case.qn];
    let draft = &mut case.order.draft;
    draft.clause(&[case.x], &[case.n], &body, &[head]).unwrap();
    let error = TheoryError::ExistentialInBody { name: "n".into() };
    let expected = refusal(Kind::InvalidInput, "rules[0].body[1]", error);
    assert_eq!(case.refused(), expected);

    let mut case = Clauses::new();
    let head = case.qx;
    case.clause(&[case.n], &[&[head]]);
    let error = TheoryError::ExistentialNotInHead { name: "n".into() };
    let expected = refusal(Kind::InvalidInput, "rules[0].existentials[0]", error);
    assert_eq!(case.refused(), expected);
}

/// INVARIANT: no head concludes a relation that is declared never derived,
/// with either sign, inside a conjunction or under an existential. A claim
/// about the relation stays admissible, and a declaration is content of the
/// theory.
#[test]
fn a_head_of_a_never_derived_relation_is_refused() {
    let forbidden = || TheoryError::ForbiddenHead {
        relation: "q".into(),
    };
    let refused = |existential: bool, negative: bool| {
        let mut case = Clauses::new();
        case.order.draft.never_derive(case.q_symbol).unwrap();
        let mut atom = if existential { case.qn } else { case.qx };
        if negative {
            atom = Literal::negative(atom.atom);
        }
        let listed = [case.n];
        let existentials = if existential { &listed[..] } else { &[] };
        let head = [case.px, atom];
        case.clause(existentials, &[&head]);
        case.refused()
    };
    for (existential, negative) in [(false, false), (false, true), (true, false)] {
        let expected = refusal(Kind::Refused, "rules[0].head[1]", forbidden());
        assert_eq!(refused(existential, negative), expected);
    }

    let stated = |declared: bool| {
        let mut case = Clauses::new();
        if declared {
            case.order.draft.never_derive(case.q_symbol).unwrap();
        }
        let a = case.order.individual("a");
        let q = case.order.draft.constant(case.q_symbol).unwrap();
        let fact = case.order.draft.apply(q, &[a]).unwrap();
        case.order.assert(fact);
        case.order.snapshot()
    };
    assert_ne!(stated(true), stated(false));

    let mut case = Clauses::new();
    let item = case.order.draft.symbol("a", case.order.item).unwrap();
    let other = case.order.draft.symbol("r", case.unary).unwrap();
    case.order.draft.never_derive(other).unwrap();
    case.order.draft.never_derive(item).unwrap();
    let error = TheoryError::NotProposition;
    let expected = refusal(Kind::InvalidInput, "never_derive[1]", error);
    assert_eq!(case.refused(), expected);
}

/// INVARIANT: a conjunctive head states what its atoms stated one by one
/// state: the same rules under the same identities and the same snapshot. A
/// clause of one atom is the rule. An existential head is not split.
#[test]
fn a_conjunctive_head_is_the_rules_of_its_atoms() {
    let identities = |case: &Clauses| {
        let theory = case.order.prepare().unwrap();
        let rules = theory.rules().iter();
        let rules: Vec<_> = rules.map(|rule| (rule.identity, rule.head.len())).collect();
        (rules, theory.snapshot(), theory.expanded_occurrences())
    };
    let mut together = Clauses::new();
    let head = [together.qx, together.px];
    together.clause(&[], &[&head]);
    let mut apart = Clauses::new();
    let body = [apart.px];
    for head in [apart.qx, apart.px] {
        apart.order.draft.rule(&[apart.x], &body, head).unwrap();
    }
    assert_eq!(identities(&together), identities(&apart));
    assert_eq!(identities(&together).0.len(), 2);

    let mut existential = Clauses::new();
    let head = [existential.qn, existential.px];
    existential.clause(&[existential.n], &[&head]);
    let theory = existential.order.prepare().unwrap();
    let [rule] = theory.rules() else {
        panic!("an existential head is one rule");
    };
    assert_eq!((rule.head.len(), rule.existentials), (2, 1));
    assert_eq!(theory.existential_rule(), Some(0));
}
