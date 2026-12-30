// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Preparation and admission through the public entry points, over a theory
//! of ordered comparisons.

use alloc::collections::BTreeSet;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::{
    Bound, Cause, ClosureKey, ContractError, Descriptor, Digest, Engine, Envelopes,
    EpistemicEnvelope, Force, HandleError, HostGrant, Incompatibility, Kind, Literal, MAX_ORDER,
    Negation, Port, PreparedTheory, Quantity, QueryRef, Rejection, Request, RequestError,
    ResourceEnvelope, ScopeGrant, ScopeRef, Selection, SourceRef, Status, TermRef, TheoryDraft,
    TheoryError, TypeRef, ValueEnvelope, VariableRef,
};

mod answers;
mod clauses;
mod finite;
mod graph;
mod regimes;
mod structured;

/// The ceilings the test host grants.
const GRANTED: ResourceEnvelope = ResourceEnvelope {
    source_units: 256,
    expanded_occurrences: 256,
    steps: 1024,
    ..ResourceEnvelope::UNBOUNDED
};

/// The ceilings with one of them in place: that of a quantity, or that of
/// the steps.
fn capping(
    mut resource: ResourceEnvelope,
    quantity: Option<Quantity>,
    amount: u64,
) -> ResourceEnvelope {
    *match quantity {
        None => &mut resource.steps,
        Some(Quantity::Joins) => &mut resource.joins,
        Some(Quantity::Facts) => &mut resource.facts,
        Some(Quantity::TermBytes) => &mut resource.term_bytes,
        Some(Quantity::ProofBytes) => &mut resource.proof_bytes,
        Some(Quantity::Memory) => &mut resource.memory,
    } = amount;
    resource
}

/// One fault as a host reads it: kind, source path and cause.
type Fault = (Kind, String, Cause);

fn fault(kind: Kind, path: &str, cause: Cause) -> Fault {
    (kind, path.to_string(), cause)
}

fn faults(rejection: &Rejection) -> Vec<Fault> {
    let read = |found: &crate::Diagnostic<Cause>| {
        (
            found.kind(),
            found.path().to_string(),
            found.cause().clone(),
        )
    };
    rejection.diagnostics().iter().map(read).collect()
}

fn engine() -> Engine {
    Engine::new(HostGrant {
        resource: GRANTED,
        scopes: ScopeGrant::Any,
    })
}

/// Prepares a draft under the signed-rule contract on a host that grants
/// these ceilings.
fn prepare_within(
    draft: &TheoryDraft,
    resource: ResourceEnvelope,
) -> Result<PreparedTheory, Rejection> {
    let engine = Engine::new(HostGrant {
        resource,
        scopes: ScopeGrant::Any,
    });
    engine.prepare(draft, &Selection::signed_rules())
}

/// The least step ceiling that admits a draft, found by trial from zero.
/// Every smaller ceiling refuses the draft.
fn least_steps(draft: &TheoryDraft, resource: ResourceEnvelope) -> u64 {
    let admits = |steps: &u64| {
        let within = ResourceEnvelope {
            steps: *steps,
            ..resource
        };
        prepare_within(draft, within).is_ok()
    };
    (0..=resource.steps).find(admits).unwrap()
}

/// A request for a query in the survey scope, at the granted ceilings.
fn request(question: QueryRef) -> Request {
    Request {
        question,
        scope: "survey".into(),
        contract: Selection::signed_rules(),
        envelopes: Envelopes {
            resource: GRANTED,
            epistemic: EpistemicEnvelope {
                scopes: BTreeSet::from(["survey".into()]),
            },
            value: ValueEnvelope::default(),
        },
    }
}

/// A draft of comparisons over one sort of items.
struct Order {
    draft: TheoryDraft,
    item: TypeRef,
    lt: TermRef,
    survey: ScopeRef,
}

impl Order {
    /// Declares the sort of items, the comparison `lt` and the survey
    /// scope, after any sorts named in `earlier`.
    fn after(earlier: &[&str]) -> Self {
        let mut draft = TheoryDraft::new();
        for name in earlier {
            draft.sort(name).unwrap();
        }
        let sort = draft.sort("item").unwrap();
        let item = draft.base(sort).unwrap();
        let prop = draft.prop().unwrap();
        let unary = draft.arrow(item, prop).unwrap();
        let binary = draft.arrow(item, unary).unwrap();
        let symbol = draft.symbol("lt", binary).unwrap();
        let lt = draft.constant(symbol).unwrap();
        let survey = draft.scope("survey").unwrap();
        Self {
            draft,
            item,
            lt,
            survey,
        }
    }

    fn new() -> Self {
        Self::after(&[])
    }

    /// The item of a name.
    fn individual(&mut self, name: &str) -> TermRef {
        let symbol = self.draft.symbol(name, self.item).unwrap();
        self.draft.constant(symbol).unwrap()
    }

    /// A variable over items with the term that refers to it.
    fn variable(&mut self, name: &str) -> (VariableRef, TermRef) {
        let variable = self.draft.variable(name, self.item).unwrap();
        (variable, self.draft.reference(variable).unwrap())
    }

    /// The comparison of two terms.
    fn less(&mut self, left: TermRef, right: TermRef) -> TermRef {
        self.draft.apply(self.lt, &[left, right]).unwrap()
    }

    /// Asserts an atom in the survey scope.
    fn assert(&mut self, atom: TermRef) {
        self.claim(atom, self.survey, Force::Asserted);
    }

    fn claim(&mut self, atom: TermRef, scope: ScopeRef, force: Force) {
        let source = SourceRef::new("survey-1");
        self.draft
            .claim(Literal::positive(atom), scope, force, source)
            .unwrap();
    }

    /// States that `lt` is asymmetric, over variables of these names.
    fn asymmetry(&mut self, first: &str, second: &str) {
        let (left, left_term) = self.variable(first);
        let (right, right_term) = self.variable(second);
        let forward = self.less(left_term, right_term);
        let backward = self.less(right_term, left_term);
        let body = [Literal::positive(forward)];
        self.draft
            .rule(&[left, right], &body, Literal::negative(backward))
            .unwrap();
    }

    fn prepare(&self) -> Result<PreparedTheory, Rejection> {
        prepare_within(&self.draft, GRANTED)
    }

    fn snapshot(&self) -> Digest {
        self.prepare().unwrap().snapshot()
    }

    fn refused(&self) -> Vec<Fault> {
        faults(&self.prepare().unwrap_err())
    }
}

/// An admissible theory: `a` is below `b`, `lt` is asymmetric, and the
/// question is whether `b` is below `a`.
struct Ordered {
    order: Order,
    a: TermRef,
    b: TermRef,
    query: QueryRef,
}

fn ordered() -> Ordered {
    let mut order = Order::new();
    let (a, b) = (order.individual("a"), order.individual("b"));
    let stated = order.less(a, b);
    order.assert(stated);
    order.asymmetry("x", "y");
    let converse = order.less(b, a);
    let query = order.draft.query(converse).unwrap();
    assert!(order.prepare().is_ok());
    Ordered { order, a, b, query }
}

/// INVARIANT: an argument is checked against the type its position accepts,
/// and the fault is reported at that argument.
#[test]
fn an_ill_sorted_argument_is_rejected_at_its_position() {
    let Ordered { mut order, a, .. } = ordered();
    let sort = order.draft.sort("place").unwrap();
    let place = order.draft.base(sort).unwrap();
    let symbol = order.draft.symbol("home", place).unwrap();
    let home = order.draft.constant(symbol).unwrap();
    let mixed = order.less(a, home);
    order.assert(mixed);

    let cause = Cause::Theory(TheoryError::IllSorted);
    let expected = [fault(
        Kind::InvalidInput,
        "claims[1].content.arguments[1]",
        cause,
    )];
    assert_eq!(order.refused(), expected);
}

/// INVARIANT: an atom is a relation applied to every argument it accepts.
/// Both a missing and a surplus operand are reported with the two counts.
#[test]
fn a_comparison_with_the_wrong_number_of_operands_is_rejected() {
    let Ordered { mut order, a, .. } = ordered();
    let short = order.draft.apply(order.lt, &[a]).unwrap();
    order.assert(short);
    let long = order.draft.apply(order.lt, &[a, a, a]).unwrap();
    order.assert(long);

    let arity = |given| Cause::Theory(TheoryError::WrongArity { accepted: 2, given });
    let expected = [
        fault(Kind::InvalidInput, "claims[1].content", arity(1)),
        fault(Kind::InvalidInput, "claims[2].content", arity(3)),
    ];
    assert_eq!(order.refused(), expected);
}

/// INVARIANT: a rule is closed by the variables it lists. A variable the
/// rule uses and does not list is reported at each literal that uses it.
#[test]
fn a_free_variable_in_a_rule_is_rejected() {
    let Ordered { mut order, .. } = ordered();
    let (listed, listed_term) = order.variable("u");
    let (_, unlisted_term) = order.variable("v");
    let forward = order.less(listed_term, unlisted_term);
    let backward = order.less(unlisted_term, listed_term);
    let body = [Literal::positive(forward)];
    order
        .draft
        .rule(&[listed], &body, Literal::negative(backward))
        .unwrap();

    let free = || Cause::Theory(TheoryError::FreeVariable { name: "v".into() });
    let expected = [
        fault(Kind::InvalidInput, "rules[1].body[0]", free()),
        fault(Kind::InvalidInput, "rules[1].head", free()),
    ];
    assert_eq!(order.refused(), expected);
}

/// INVARIANT: a symbol of the fourth order is admitted and one of the fifth
/// is an unsupported input that names both orders. A host reads the same
/// fault through a visitor, as codes and typed fields.
#[test]
fn a_symbol_above_fourth_order_is_rejected() {
    let Ordered { mut order, .. } = ordered();
    let prop = order.draft.prop().unwrap();
    let mut ty = order.item;
    for _ in 1..MAX_ORDER {
        ty = order.draft.arrow(ty, prop).unwrap();
    }
    order.draft.symbol("fourth", ty).unwrap();
    assert!(order.prepare().is_ok());

    let above = order.draft.arrow(ty, prop).unwrap();
    order.draft.symbol("fifth", above).unwrap();
    let rejection = order.prepare().unwrap_err();
    let cause = Cause::Theory(TheoryError::OrderExceeded { order: 5, limit: 4 });
    assert_eq!(
        faults(&rejection),
        [fault(Kind::Unsupported, "symbols[4].type", cause)]
    );
    let bound = Bound {
        name: "order",
        limit: 4,
        observed: 5,
    };
    assert_eq!(rejection.diagnostics()[0].bound(), Some(bound));
    assert_eq!(
        structured::read(&rejection),
        "rejection diagnostics=[cause:(diagnostic kind=code:unsupported \
         path=[code:symbols unsigned:4 code:type] \
         bound=record:(bound name=code:order limit=unsigned:4 observed=unsigned:5) \
         cause=cause:(cause-theory \
         cause=cause:(theory-order-exceeded order=unsigned:5 limit=unsigned:4)))]"
    );
}

/// INVARIANT: a handle is meaningful only in the draft that issued it. The
/// two drafts below are built alike, so each foreign handle has the index
/// of a like declaration here. Resolving a handle by index alone would
/// accept both.
#[test]
fn a_handle_of_another_draft_is_rejected() {
    let Ordered {
        b: foreign_term,
        query: foreign_query,
        ..
    } = ordered();
    let Ordered {
        mut order,
        a,
        query,
        ..
    } = ordered();
    let theory = order.prepare().unwrap();
    assert!(engine().admit(&theory, &request(query)).is_ok());

    let rejection = engine()
        .admit(&theory, &request(foreign_query))
        .unwrap_err();
    assert!(matches!(
        faults(&rejection).as_slice(),
        [(
            Kind::InvalidInput,
            path,
            Cause::Request(RequestError::Question(HandleError::ForeignGeneration { .. })),
        )] if path == "question"
    ));

    let mixed = order.less(a, foreign_term);
    order.assert(mixed);
    assert!(matches!(
        order.refused().as_slice(),
        [(
            Kind::InvalidInput,
            path,
            Cause::Theory(TheoryError::Handle(HandleError::ForeignGeneration { .. })),
        )] if path == "claims[1].content.arguments[1]"
    ));
}

/// INVARIANT: the names of bound variables are not content, and a use of a
/// variable belongs to the nearest binder of that variable. Binding every
/// use to the outermost binder would make the shadowing function equal to
/// the one that uses its outer variable.
#[test]
fn alpha_variants_share_content_and_a_shadowing_binder_stays_distinct() {
    let renamed = |first: &str, second: &str| {
        let mut order = Order::new();
        order.asymmetry(first, second);
        order.prepare().unwrap()
    };
    let (plain, other) = (renamed("x", "y"), renamed("u", "v"));
    assert_eq!(plain.rules()[0].identity, other.rules()[0].identity);
    assert_eq!(plain.snapshot(), other.snapshot());

    // Each case states `total(λ outer. λ inner. lt(left, right))`.
    let stated = |shape: fn(VariableRef, VariableRef) -> [VariableRef; 4]| {
        let mut order = Order::new();
        let prop = order.draft.prop().unwrap();
        let unary = order.draft.arrow(order.item, prop).unwrap();
        let binary = order.draft.arrow(order.item, unary).unwrap();
        let property = order.draft.arrow(binary, prop).unwrap();
        let symbol = order.draft.symbol("total", property).unwrap();
        let total = order.draft.constant(symbol).unwrap();
        let (first, _) = order.variable("x");
        let (second, _) = order.variable("y");
        let [outer, inner, left, right] = shape(first, second);
        let left = order.draft.reference(left).unwrap();
        let right = order.draft.reference(right).unwrap();
        let body = order.less(left, right);
        let function = order.draft.lambda(inner, body).unwrap();
        let function = order.draft.lambda(outer, function).unwrap();
        let atom = order.draft.apply(total, &[function]).unwrap();
        order.assert(atom);
        order.snapshot()
    };
    let uses_inner = stated(|x, y| [x, y, y, y]);
    let uses_outer = stated(|x, y| [x, y, x, x]);
    let shadowing = stated(|x, _| [x, x, x, x]);
    assert_eq!(shadowing, uses_inner);
    assert_ne!(shadowing, uses_outer);
}

/// INVARIANT: the order of operands is content, and two uses of one term
/// are two occurrences. Storing operands as a set would lose both.
#[test]
fn swapped_operands_differ_and_a_repeated_operand_keeps_both_occurrences() {
    let stated = |swapped: bool| {
        let mut order = Order::new();
        let (a, b) = (order.individual("a"), order.individual("b"));
        let atom = if swapped {
            order.less(b, a)
        } else {
            order.less(a, b)
        };
        order.assert(atom);
        order.snapshot()
    };
    assert_ne!(stated(false), stated(true));

    let mut order = Order::new();
    let a = order.individual("a");
    let twice = order.less(a, a);
    let query = order.draft.query(twice).unwrap();
    let theory = order.prepare().unwrap();
    let whole = theory.query(query).unwrap().occurrence;
    let operands: Vec<_> = theory
        .occurrences()
        .filter(|(_, part)| part.parent == Some(whole) && part.port != Port::Head)
        .map(|(_, part)| (part.port, part.content))
        .collect();
    let content = operands[0].1;
    assert_eq!(
        operands,
        [(Port::Argument(0), content), (Port::Argument(1), content)]
    );
}

/// INVARIANT: a quoted claim is kept with its force and is a different
/// claim from the assertion of the same content.
#[test]
fn a_quoted_claim_is_recorded_and_is_not_asserted() {
    let stated = |force: Force| {
        let mut order = Order::new();
        let (a, b) = (order.individual("a"), order.individual("b"));
        let atom = order.less(a, b);
        order.claim(atom, order.survey, force);
        order.prepare().unwrap()
    };
    let (asserted, quoted) = (stated(Force::Asserted), stated(Force::Quoted));
    assert_eq!(asserted.claims()[0].force, Force::Asserted);
    assert_eq!(quoted.claims()[0].force, Force::Quoted);
    assert_ne!(quoted.snapshot(), asserted.snapshot());
}

/// INVARIANT: preparation resolves the selection first. Negation as failure
/// with nothing declared closed is an invalid selection at its facet.
#[test]
fn negation_as_failure_without_a_closure_assumption_is_rejected() {
    let Ordered { order, .. } = ordered();
    let mut selection = Selection::signed_rules();
    selection.negation.insert(Negation::Failure);
    let rejection = engine().prepare(&order.draft, &selection).unwrap_err();
    let cause = ContractError::Incompatible(Incompatibility::FailureWithoutClosure);
    let expected = fault(
        Kind::InvalidInput,
        "contract.negation",
        Cause::Contract(cause),
    );
    assert!(faults(&rejection).contains(&expected));
}

/// INVARIANT: a literal that opposes its atom is admitted only under a
/// contract that selects explicit negation.
#[test]
fn an_opposing_literal_needs_explicit_negation() {
    let mut selection = Selection::signed_rules();
    selection.negation.clear();
    let mut order = Order::new();
    let (a, b) = (order.individual("a"), order.individual("b"));
    let atom = order.less(a, b);
    order.assert(atom);
    assert!(engine().prepare(&order.draft, &selection).is_ok());

    order.asymmetry("x", "y");
    let rejection = engine().prepare(&order.draft, &selection).unwrap_err();
    let cause = Cause::Theory(TheoryError::NegationNotSelected);
    assert_eq!(
        faults(&rejection),
        [fault(Kind::InvalidInput, "rules[0].head", cause)]
    );
}

/// INVARIANT: a request at the granted ceiling is admitted and one above it
/// is refused with the ceiling and the value it requests. It is never
/// narrowed to the grant.
#[test]
fn a_request_broader_than_the_host_grant_is_refused() {
    let Ordered { order, query, .. } = ordered();
    let theory = order.prepare().unwrap();
    let mut broad = request(query);
    assert!(engine().admit(&theory, &broad).is_ok());

    broad.envelopes.resource.source_units = GRANTED.source_units + 1;
    let rejection = engine().admit(&theory, &broad).unwrap_err();
    let cause = Cause::Contract(ContractError::BroaderThanGrant);
    let expected = [fault(
        Kind::Refused,
        "envelopes.resource.source_units",
        cause,
    )];
    assert_eq!(faults(&rejection), expected);
    let bound = Bound {
        name: "source_units",
        limit: GRANTED.source_units,
        observed: GRANTED.source_units + 1,
    };
    assert_eq!(rejection.diagnostics()[0].bound(), Some(bound));
}

/// INVARIANT: a rule set that reads its own conclusions is admitted. That
/// holds for a rule that reads the relation of its head, for a cycle
/// through two relations, and for a cycle that asymmetry closes through
/// the two signs of one relation.
#[test]
fn a_recursive_rule_set_is_admitted() {
    let Ordered { mut order, .. } = ordered();
    let (low, low_term) = order.variable("u");
    let (middle, middle_term) = order.variable("v");
    let (high, high_term) = order.variable("w");
    let lower = order.less(low_term, middle_term);
    let upper = order.less(middle_term, high_term);
    let outer = order.less(low_term, high_term);
    let body = [Literal::positive(lower), Literal::positive(upper)];
    order
        .draft
        .rule(&[low, middle, high], &body, Literal::positive(outer))
        .unwrap();
    assert!(order.prepare().is_ok());

    let mut cycle = Order::new();
    let (left, left_term) = cycle.variable("u");
    let (right, right_term) = cycle.variable("v");
    let below = cycle.less(left_term, right_term);
    let prop = cycle.draft.prop().unwrap();
    let unary = cycle.draft.arrow(cycle.item, prop).unwrap();
    let binary = cycle.draft.arrow(cycle.item, unary).unwrap();
    let symbol = cycle.draft.symbol("gt", binary).unwrap();
    let gt = cycle.draft.constant(symbol).unwrap();
    let above = cycle.draft.apply(gt, &[right_term, left_term]).unwrap();
    let variables = [left, right];
    let (below, above) = (Literal::positive(below), Literal::positive(above));
    cycle.draft.rule(&variables, &[below], above).unwrap();
    cycle.draft.rule(&variables, &[above], below).unwrap();
    assert!(cycle.prepare().is_ok());

    let mut signed = Order::new();
    let (left, left_term) = signed.variable("u");
    let (right, right_term) = signed.variable("v");
    let forward = signed.less(left_term, right_term);
    let backward = signed.less(right_term, left_term);
    let body = [Literal::negative(backward)];
    signed
        .draft
        .rule(&[left, right], &body, Literal::positive(forward))
        .unwrap();
    signed.asymmetry("x", "y");
    assert!(signed.prepare().is_ok());
}

/// One declaration of the theory the snapshot test states.
#[derive(Clone, Copy)]
enum Stated {
    /// The rule that `lt` is asymmetric.
    Asymmetry,
    /// The rule that nothing is below itself.
    Irreflexivity,
    /// The claim that one item is below another.
    Below(&'static str, &'static str),
    /// The sort of places and one place.
    Place,
    /// A scope that no claim is made in.
    Scope(&'static str),
}

/// INVARIANT: the snapshot identifies the content of a theory. It does not
/// depend on the order its sorts, symbols, rules or claims are declared in.
/// It follows a change to a claim and to the scopes the theory declares. A
/// digest over the rules or the claims in declaration order would tell the
/// two orders apart.
#[test]
fn the_snapshot_ignores_declaration_order_and_follows_a_changed_claim() {
    let stated = |earlier: &[&str], parts: &[Stated]| {
        let mut order = Order::after(earlier);
        for part in parts {
            match *part {
                Stated::Asymmetry => order.asymmetry("x", "y"),
                Stated::Irreflexivity => {
                    let (item, term) = order.variable("z");
                    let itself = order.less(term, term);
                    let body = [Literal::positive(itself)];
                    let head = Literal::negative(itself);
                    order.draft.rule(&[item], &body, head).unwrap();
                }
                Stated::Below(left, right) => {
                    let (left, right) = (order.individual(left), order.individual(right));
                    let atom = order.less(left, right);
                    order.assert(atom);
                }
                Stated::Place => {
                    let sort = order.draft.sort("place").unwrap();
                    let place = order.draft.base(sort).unwrap();
                    order.draft.symbol("home", place).unwrap();
                }
                Stated::Scope(name) => {
                    order.draft.scope(name).unwrap();
                }
            }
        }
        order.snapshot()
    };
    let (asymmetry, irreflexivity) = (Stated::Asymmetry, Stated::Irreflexivity);
    let (first, second) = (Stated::Below("a", "b"), Stated::Below("b", "c"));
    let forward = [asymmetry, irreflexivity, first, second, Stated::Place];
    let backward = [Stated::Place, second, first, irreflexivity, asymmetry];
    let snapshot = stated(&[], &forward);
    assert_eq!(snapshot, stated(&["place"], &backward));

    let changed = Stated::Below("c", "b");
    let other = [asymmetry, irreflexivity, first, changed, Stated::Place];
    assert_ne!(snapshot, stated(&[], &other));
    let scoped = [forward.as_slice(), &[Stated::Scope("census")]].concat();
    assert_ne!(snapshot, stated(&[], &scoped));
}

/// The least ceiling on term bytes at which a draft is admitted. Each
/// refusal states the amount that would have been reached.
fn least_term_bytes(draft: &TheoryDraft) -> u64 {
    let mut term_bytes = 0;
    while let Err(rejection) = prepare_within(
        draft,
        ResourceEnvelope {
            term_bytes,
            ..GRANTED
        },
    ) {
        term_bytes = rejection.diagnostics()[0].bound().unwrap().observed;
    }
    term_bytes
}

/// A closure key can exceed the entire grant even for an empty draft.
/// Preparation must refuse before copying that key into the contract.
#[test]
fn preparation_holds_the_keys_of_the_selected_closure() {
    let draft = TheoryDraft::new();
    let memory = 65_536;
    let host = Engine::new(HostGrant {
        resource: ResourceEnvelope { memory, ..GRANTED },
        scopes: ScopeGrant::Any,
    });
    let mut selection = Selection::signed_rules();
    assert!(host.prepare(&draft, &selection).is_ok());
    selection.closure.insert(ClosureKey {
        predicate: "p".repeat(65_536).into(),
        context: "survey".into(),
    });
    let denied = host.prepare(&draft, &selection).unwrap_err();
    let bound = denied.diagnostics()[0].bound().unwrap();
    assert_eq!((bound.name, bound.limit), ("memory", memory));
    assert!(bound.observed > memory);
    assert!(engine().prepare(&draft, &selection).is_ok());
}

/// INVARIANT: a theory at a granted ceiling is admitted and one unit above
/// it is refused with the ceiling and the size, for each ceiling.
#[test]
fn a_theory_above_a_granted_ceiling_is_refused() {
    let Ordered { order, .. } = ordered();
    let theory = order.prepare().unwrap();
    let exact = ResourceEnvelope {
        source_units: theory.source_units(),
        expanded_occurrences: theory.expanded_occurrences(),
        steps: least_steps(&order.draft, GRANTED),
        term_bytes: least_term_bytes(&order.draft),
        ..GRANTED
    };
    assert!(exact.term_bytes >= theory.terms().bytes());
    assert!(prepare_within(&order.draft, exact).is_ok());

    let below = [
        (
            "source_units",
            ResourceEnvelope {
                source_units: exact.source_units - 1,
                ..exact
            },
        ),
        (
            "expanded_occurrences",
            ResourceEnvelope {
                expanded_occurrences: exact.expanded_occurrences - 1,
                ..exact
            },
        ),
        (
            "steps",
            ResourceEnvelope {
                steps: exact.steps - 1,
                ..exact
            },
        ),
        (
            "term_bytes",
            ResourceEnvelope {
                term_bytes: exact.term_bytes - 1,
                ..exact
            },
        ),
    ];
    for (name, resource) in below {
        let rejection = prepare_within(&order.draft, resource).unwrap_err();
        let cause = Cause::Theory(TheoryError::CeilingReached);
        assert_eq!(
            faults(&rejection),
            [fault(Kind::LimitExceeded, "input", cause)]
        );
        let bound = rejection.diagnostics()[0].bound().unwrap();
        assert_eq!((bound.name, bound.observed - bound.limit), (name, 1));
    }
}

/// INVARIANT: the source size of a draft is its declarations, the entries
/// of the lists they hold and the bytes of its names and source references.
/// The ordered theory declares one sort, four types, three symbols, two
/// variables, nine terms, one scope, one rule, one claim and one query. Its
/// four comparisons hold two operands each and its rule lists two variables
/// and one body literal. A count of declarations alone would leave the
/// length of a variable list and of a name outside every ceiling.
#[test]
fn the_source_size_counts_declarations_list_entries_and_name_bytes() {
    let Ordered { order, .. } = ordered();
    let declarations = 1 + 4 + 3 + 2 + 9 + 1 + 1 + 1 + 1;
    let entries = 4 * 2 + 2 + 1;
    let names = ["item", "lt", "a", "b", "x", "y", "survey", "survey-1"];
    let bytes: usize = names.iter().map(|name| name.len()).sum();
    let size = declarations + entries + bytes as u64;
    assert_eq!(order.prepare().unwrap().source_units(), size);
}

/// A rule with no body that lists this many variables it does not use. Its
/// head applies a relation of this many places to one item.
fn listing(places: usize, listed: usize) -> TheoryDraft {
    let mut draft = TheoryDraft::new();
    let sort = draft.sort("item").unwrap();
    let item = draft.base(sort).unwrap();
    let mut relation = draft.prop().unwrap();
    for _ in 0..places {
        relation = draft.arrow(item, relation).unwrap();
    }
    let symbol = draft.symbol("related", relation).unwrap();
    let related = draft.constant(symbol).unwrap();
    let symbol = draft.symbol("a", item).unwrap();
    let a = draft.constant(symbol).unwrap();
    let head = draft.apply(related, &alloc::vec![a; places]).unwrap();
    let mut variables = Vec::new();
    for place in 0..listed {
        let name = alloc::format!("v{place}");
        variables.push(draft.variable(&name, item).unwrap());
    }
    draft
        .rule(&variables, &[], Literal::positive(head))
        .unwrap();
    draft
}

/// INVARIANT: a literal takes one step for each variable its rule lists,
/// and an application one step for each argument, once when it is built and
/// once when its atom is closed. A flat charge for a variable list or for
/// an application would admit a long one at the ceiling of a short one.
#[test]
fn a_rule_is_charged_for_its_variables_and_an_application_for_its_arguments() {
    let steps = |places, listed| least_steps(&listing(places, listed), GRANTED);
    let small = steps(2, 2);
    assert_eq!(steps(2, 34), small + 32);
    assert_eq!(steps(10, 2), small + 2 * 8);
}

/// The faults of a rule that lists one variable of this name forty times,
/// under this step ceiling.
fn repeated(name: &str, steps: u64) -> Vec<Fault> {
    let mut order = Order::new();
    let (variable, term) = order.variable(name);
    let head = order.less(term, term);
    order
        .draft
        .rule(&[variable; 40], &[], Literal::positive(head))
        .unwrap();
    let within = ResourceEnvelope { steps, ..GRANTED };
    faults(&prepare_within(&order.draft, within).unwrap_err())
}

/// INVARIANT: a diagnostic takes one step and one more for each byte of a
/// name it carries. A roomy ceiling reports every repeat of a listed
/// variable. A tight one reports the repeats it admits and then the
/// ceiling, and admits fewer for a longer name. A pass that reported for
/// free would return every repeat at any ceiling.
#[test]
fn a_diagnostic_is_charged_against_the_step_ceiling() {
    let repeat = Cause::Theory(TheoryError::RepeatedVariable { name: "x".into() });
    let at = |position: u32| alloc::format!("rules[0].variables[{position}]");
    let every: Vec<Fault> = (1..40)
        .map(|position| fault(Kind::InvalidInput, &at(position), repeat.clone()))
        .collect();
    assert_eq!(repeated("x", GRANTED.steps), every);

    let tight = repeated("x", 16);
    let cause = Cause::Theory(TheoryError::CeilingReached);
    assert_eq!(
        tight.last(),
        Some(&fault(Kind::LimitExceeded, "input", cause))
    );
    assert!((2..=16).contains(&tight.len()));
    assert!(repeated("a-longer-name", 16).len() < tight.len());
}

/// The least step ceiling at which a faulty draft is refused for its faults
/// and not for the ceiling.
fn least_reporting(draft: &TheoryDraft) -> u64 {
    let reports = |steps: &u64| {
        let within = ResourceEnvelope {
            steps: *steps,
            ..GRANTED
        };
        let rejection = prepare_within(draft, within).unwrap_err();
        let mut found = rejection.diagnostics().iter();
        found.all(|fault| fault.kind() != Kind::LimitExceeded)
    };
    (0..=GRANTED.steps).find(reports).unwrap()
}

/// Two faulty claims: a relation of this many places applied to nothing,
/// and a property of an ill-sorted application under this many functions.
fn faulty(places: usize, depth: usize) -> TheoryDraft {
    let mut draft = TheoryDraft::new();
    let sort = draft.sort("item").unwrap();
    let item = draft.base(sort).unwrap();
    let prop = draft.prop().unwrap();
    let mut relation = prop;
    for _ in 0..places {
        relation = draft.arrow(item, relation).unwrap();
    }
    let symbol = draft.symbol("related", relation).unwrap();
    let related = draft.constant(symbol).unwrap();

    let function = draft.arrow(item, item).unwrap();
    let symbol = draft.symbol("next", function).unwrap();
    let next = draft.constant(symbol).unwrap();
    let mut nested = draft.apply(next, &[next]).unwrap();
    for _ in 0..depth {
        nested = draft.apply(next, &[nested]).unwrap();
    }
    let property = draft.arrow(item, prop).unwrap();
    let symbol = draft.symbol("holds", property).unwrap();
    let holds = draft.constant(symbol).unwrap();
    let held = draft.apply(holds, &[nested]).unwrap();

    let survey = draft.scope("survey").unwrap();
    for content in [related, held] {
        let source = SourceRef::new("survey-1");
        draft
            .claim(Literal::positive(content), survey, Force::Asserted, source)
            .unwrap();
    }
    draft
}

/// INVARIANT: a fault is charged for the walk that finds it: one step for
/// each place of a relation whose arity is reported, and one for each part
/// between a claim and the faulty term it names. A function around the
/// faulty term takes two steps when it is built, so each level takes three.
/// A walk that took no step would report a deep fault at the ceiling of a
/// shallow one.
#[test]
fn a_fault_is_charged_for_the_walk_that_finds_it() {
    let steps = |places, depth| least_reporting(&faulty(places, depth));
    let small = steps(2, 2);
    assert_eq!(steps(10, 2), small + 8);
    assert_eq!(steps(2, 10), small + 3 * 8);
}

/// The claim that a relation of this many places holds of everything,
/// stated with one binder for each place around one application.
fn nested(places: u32) -> TheoryDraft {
    let mut draft = TheoryDraft::new();
    let sort = draft.sort("item").unwrap();
    let item = draft.base(sort).unwrap();
    let prop = draft.prop().unwrap();
    let mut relation = prop;
    let mut variables = Vec::new();
    for place in 0..places {
        relation = draft.arrow(item, relation).unwrap();
        let name = alloc::format!("x{place}");
        variables.push(draft.variable(&name, item).unwrap());
    }
    let symbol = draft.symbol("related", relation).unwrap();
    let head = draft.constant(symbol).unwrap();
    let mut operands = Vec::new();
    for variable in &variables {
        operands.push(draft.reference(*variable).unwrap());
    }
    let mut body = draft.apply(head, &operands).unwrap();
    for variable in variables.iter().rev() {
        body = draft.lambda(*variable, body).unwrap();
    }
    let property = draft.arrow(relation, prop).unwrap();
    let symbol = draft.symbol("universal", property).unwrap();
    let universal = draft.constant(symbol).unwrap();
    let atom = draft.apply(universal, &[body]).unwrap();
    let survey = draft.scope("survey").unwrap();
    let source = SourceRef::new("survey-1");
    draft
        .claim(Literal::positive(atom), survey, Force::Asserted, source)
        .unwrap();
    draft
}

/// INVARIANT: a binder is charged for the body it rebuilds, so the steps of
/// nested binders grow with the square of their depth. The deep draft has
/// less than four times the source size of the shallow one and is refused
/// at four times its steps. A charge of one step for each declaration or
/// each binder would admit it.
#[test]
fn nested_binders_are_charged_for_the_bodies_they_rebuild() {
    let (shallow, deep) = (nested(4), nested(16));
    let units = |draft: &TheoryDraft| prepare_within(draft, GRANTED).unwrap().source_units();
    assert!(units(&deep) < 4 * units(&shallow));

    let fourfold = ResourceEnvelope {
        steps: 4 * least_steps(&shallow, GRANTED),
        ..GRANTED
    };
    let rejection = prepare_within(&deep, fourfold).unwrap_err();
    let cause = Cause::Theory(TheoryError::CeilingReached);
    assert_eq!(
        faults(&rejection),
        [fault(Kind::LimitExceeded, "input", cause)]
    );
    let bound = rejection.diagnostics()[0].bound().unwrap();
    assert_eq!((bound.name, bound.limit), ("steps", fourfold.steps));
}

/// INVARIANT: only a term that a rule, a claim or a query reaches is checked
/// and charged. An ill-sorted application that nothing reaches is counted in
/// the source size with its one argument, takes no step and is not content
/// of the theory.
#[test]
fn a_term_that_nothing_reaches_is_counted_and_is_not_charged() {
    let Ordered { mut order, .. } = ordered();
    let before = order.prepare().unwrap();
    let steps = least_steps(&order.draft, GRANTED);
    order.draft.apply(order.lt, &[order.lt]).unwrap();

    let after = order.prepare().unwrap();
    assert_eq!(after.source_units(), before.source_units() + 2);
    assert_eq!(after.snapshot(), before.snapshot());
    assert_eq!(least_steps(&order.draft, GRANTED), steps);
}

/// INVARIANT: admission binds a request to one theory, and every fault of a
/// request is reported in one rejection.
#[test]
fn admission_checks_a_request_against_the_theory() {
    let Ordered {
        mut order,
        a,
        b,
        query,
    } = ordered();
    let census = order.draft.scope("census").unwrap();
    let counted = order.less(a, b);
    order.claim(counted, census, Force::Asserted);
    let theory = order.prepare().unwrap();

    let admitted = engine().admit(&theory, &request(query)).unwrap();
    assert_eq!(admitted.theory(), theory.snapshot());
    assert_eq!(admitted.question(), theory.query(query).unwrap());
    assert_eq!(admitted.premises(), [admitted.scope()]);
    assert_eq!(theory.scope_name(admitted.scope()).unwrap(), "survey");
    assert_eq!(admitted.contract().identity(), theory.contract());

    let mut unselected = request(query);
    unselected.scope = "census".into();
    let cause = Cause::Request(RequestError::ScopeNotSelected {
        scope: "census".into(),
    });
    let rejection = engine().admit(&theory, &unselected).unwrap_err();
    assert_eq!(
        faults(&rejection),
        [fault(Kind::InvalidInput, "scope", cause)]
    );

    let mut broad = request(query);
    broad.scope = "ledger".into();
    broad.envelopes.epistemic.scopes.insert("archive".into());
    let closed = ClosureKey {
        predicate: "lt".into(),
        context: "survey".into(),
    };
    broad.contract.closure.insert(closed);
    broad.envelopes.resource.expanded_occurrences = theory.expanded_occurrences() - 1;
    let mismatch = RequestError::ContractMismatch {
        prepared: theory.contract(),
        requested: broad.contract.resolve().unwrap().identity(),
    };
    let unknown = |scope: &str| {
        Cause::Request(RequestError::UnknownScope {
            scope: scope.into(),
        })
    };
    let expected = [
        fault(Kind::InvalidInput, "scope", unknown("ledger")),
        fault(
            Kind::InvalidInput,
            "envelopes.epistemic.scopes[0]",
            unknown("archive"),
        ),
        fault(Kind::InvalidInput, "contract", Cause::Request(mismatch)),
        fault(
            Kind::LimitExceeded,
            "envelopes.resource.expanded_occurrences",
            Cause::Request(RequestError::CeilingReached),
        ),
    ];
    assert_eq!(
        faults(&engine().admit(&theory, &broad).unwrap_err()),
        expected
    );
}

/// INVARIANT: discovery advertises as implemented only what can be called,
/// and agrees with what preparation admits and what an attempt evaluates.
/// The alternatives it reports as evaluated are exactly those of the one
/// selection the engine answers, and the syntax among them is limited.
#[test]
fn discovery_advertises_the_operations_and_the_one_selection_that_answer() {
    let capabilities = engine().discover();
    let ids = |implemented: bool| -> Vec<&str> {
        let operations = capabilities.operations.iter();
        let chosen = operations.filter(|each| each.status.is_implemented() == implemented);
        chosen.map(|operation| operation.id).collect()
    };
    assert_eq!(
        ids(true),
        [
            "prepare",
            "admit",
            "investigate",
            "resume",
            "explain",
            "verify",
            "materialize",
            "resume_materialization",
            "materialize_rif",
            "resume_rif",
            "verify_closure",
            "read_structure",
            "evaluate_sentences",
            "verify_sentence"
        ]
    );
    assert_eq!(ids(false), [] as [&str; 0]);
    let listed = |negation: Negation| capabilities.alternatives.contains(&negation.descriptor());
    assert!(
        listed(Negation::Explicit) && Negation::Explicit.descriptor().admission.is_implemented()
    );
    assert!(
        listed(Negation::Failure) && !Negation::Failure.descriptor().admission.is_implemented()
    );

    let chosen = Selection::signed_rules();
    let mut answered = alloc::vec![
        chosen.syntax.descriptor(),
        chosen.models.descriptor(),
        chosen.consequence.descriptor(),
        chosen.truth.descriptor(),
    ];
    answered.extend(chosen.negation.iter().map(|each| each.descriptor()));
    answered.extend([
        chosen.equality.descriptor(),
        chosen.context.descriptor(),
        chosen.evolution.descriptor(),
        chosen.grading.descriptor(),
        chosen.change.descriptor(),
        chosen.structure.descriptor(),
        chosen.assurance.descriptor(),
    ]);
    let alternatives = capabilities.alternatives.iter().copied();
    let evaluated: Vec<Descriptor> = alternatives
        .filter(|each| each.evaluation.is_implemented())
        .collect();
    assert_eq!(evaluated, answered);
    assert_eq!(chosen.syntax.descriptor().evaluation, Status::Limited);
}
