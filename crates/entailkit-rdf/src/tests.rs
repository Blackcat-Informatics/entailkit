// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Tests that read a graph and answer its questions through the engine.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use entailkit::{
    Cancellation, Engine, Envelopes, EpistemicEnvelope, Evaluation, Force, HandleError, HostGrant,
    Identities, Information, Kind, Literal as Signed, PreparedTheory, QueryRef, Report, Request,
    ResourceEnvelope, ScopeGrant, ScopeRef, Selection, SourceRef, Stop, SymbolRef, TermRef,
    TheoryDraft, TypeRef, ValueEnvelope,
};
use thin_rust_error::{ErrorValue, ErrorVisitor, StructuredError};

use crate::{Binding, GraphError, Literal, Relation, Term, Triple, elaborate, question};

const LT: &str = "urn:example:lt";
const CHAIN: &str = "urn:example:chain";
const REIFIES: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#reifies";
const IN_SCOPE: &str = "urn:example:scope";
const SURVEY: &str = "urn:example:survey";
const AUDIT: &str = "urn:example:audit";
const SOURCE: &str = "urn:example:survey-graph";
const A: &str = "urn:example:a";
const B: &str = "urn:example:b";
const C: &str = "urn:example:c";
const D: &str = "urn:example:d";
const E: &str = "urn:example:e";

const WIDE: ResourceEnvelope = ResourceEnvelope {
    source_units: 4096,
    expanded_occurrences: 4096,
    steps: 4096,
};

/// A host that grants the wide ceilings and every scope.
const GRANT: HostGrant = HostGrant {
    resource: WIDE,
    scopes: ScopeGrant::Any,
};

const fn triple(
    subject: &'static str,
    predicate: &'static str,
    object: &'static str,
) -> Triple<'static> {
    Triple {
        subject: Term::Iri(subject),
        predicate,
        object: Term::Iri(object),
    }
}

const fn reifying(reifier: &'static str, stated: &'static Triple<'static>) -> Triple<'static> {
    Triple {
        subject: Term::Blank(reifier),
        predicate: REIFIES,
        object: Term::Triple(stated),
    }
}

const fn annotated(reifier: &'static str, scope: &'static str) -> Triple<'static> {
    Triple {
        subject: Term::Blank(reifier),
        predicate: IN_SCOPE,
        object: Term::Iri(scope),
    }
}

/// The typed part of the comparison theory: the items, the relations `lt`
/// and `chain`, the scopes of the survey and of the audit, and two laws. A
/// chain is two steps of `lt`, and `lt` is asymmetric.
struct Vocabulary {
    draft: TheoryDraft,
    item: TypeRef,
    lt: SymbolRef,
    chain: SymbolRef,
    survey: ScopeRef,
    audit: ScopeRef,
}

impl Vocabulary {
    /// Declares the vocabulary, with the scopes and the laws in one order
    /// or in the opposite one.
    fn new(reversed: bool) -> Self {
        let mut draft = TheoryDraft::new();
        let sort = draft.sort("item").unwrap();
        let item = draft.base(sort).unwrap();
        let prop = draft.prop().unwrap();
        let unary = draft.arrow(item, prop).unwrap();
        let binary = draft.arrow(item, unary).unwrap();
        let mut names = ["survey", "audit"];
        if reversed {
            names.reverse();
        }
        let scopes: BTreeMap<&str, ScopeRef> = names
            .iter()
            .map(|&name| (name, draft.scope(name).unwrap()))
            .collect();
        let mut vocabulary = Self {
            lt: draft.symbol("lt", binary).unwrap(),
            chain: draft.symbol("chain", binary).unwrap(),
            survey: scopes["survey"],
            audit: scopes["audit"],
            draft,
            item,
        };
        if reversed {
            vocabulary.asymmetry();
            vocabulary.chaining();
        } else {
            vocabulary.chaining();
            vocabulary.asymmetry();
        }
        vocabulary
    }

    fn atom(&mut self, relation: SymbolRef, left: TermRef, right: TermRef) -> TermRef {
        let head = self.draft.constant(relation).unwrap();
        self.draft.apply(head, &[left, right]).unwrap()
    }

    /// States `chain(X, Z)` when `lt(X, Y)` and `lt(Y, Z)`.
    fn chaining(&mut self) {
        let variables = ["x", "y", "z"].map(|name| self.draft.variable(name, self.item).unwrap());
        let [x, y, z] = variables.map(|variable| self.draft.reference(variable).unwrap());
        let (first, second) = (self.atom(self.lt, x, y), self.atom(self.lt, y, z));
        let head = self.atom(self.chain, x, z);
        let body = [Signed::positive(first), Signed::positive(second)];
        self.draft
            .rule(&variables, &body, Signed::positive(head))
            .unwrap();
    }

    /// States that `lt(Y, X)` is opposed when `lt(X, Y)`.
    fn asymmetry(&mut self) {
        let variables = ["x", "y"].map(|name| self.draft.variable(name, self.item).unwrap());
        let [x, y] = variables.map(|variable| self.draft.reference(variable).unwrap());
        let (forward, backward) = (self.atom(self.lt, x, y), self.atom(self.lt, y, x));
        let body = [Signed::positive(forward)];
        self.draft
            .rule(&variables, &body, Signed::negative(backward))
            .unwrap();
    }

    fn relation(&self, predicate: &'static str, symbol: SymbolRef) -> Relation<'static> {
        Relation {
            predicate,
            symbol,
            subject: self.item,
            object: self.item,
        }
    }

    /// The identifiers of the survey graph: both relations and both scopes.
    fn bound(&self) -> Bound {
        Bound {
            relations: vec![self.relation(LT, self.lt), self.relation(CHAIN, self.chain)],
            scopes: vec![(SURVEY, self.survey), (AUDIT, self.audit)],
            graph: self.survey,
            source: SourceRef::new(SOURCE),
        }
    }

    fn prepare(&self) -> PreparedTheory {
        Engine::new(GRANT)
            .prepare(&self.draft, &Selection::signed_rules())
            .unwrap()
    }
}

/// The parts of a binding that it borrows.
struct Bound {
    relations: Vec<Relation<'static>>,
    scopes: Vec<(&'static str, ScopeRef)>,
    graph: ScopeRef,
    source: SourceRef,
}

impl Bound {
    fn binding(&self) -> Binding<'_> {
        Binding {
            relations: &self.relations,
            reifies: REIFIES,
            scope: IN_SCOPE,
            scopes: &self.scopes,
            graph: self.graph,
            source: &self.source,
        }
    }
}

/// The survey mentions that `c` is below `e`.
static MENTIONED: Triple<'static> = triple(C, LT, E);
/// The audit states that `b` is below `a`.
static AUDITED: Triple<'static> = triple(B, LT, A);

/// The graph of a survey. `a` is below `c` through `b` and through `d`. The
/// survey mentions that `c` is below `e` and does not assert it. A reifier
/// annotated with the audit states that `b` is below `a`, and its
/// annotation comes before its reifying triple.
static SURVEYED: [Triple<'static>; 7] = [
    triple(A, LT, B),
    triple(B, LT, C),
    triple(A, LT, D),
    triple(D, LT, C),
    reifying("mention", &MENTIONED),
    annotated("account", AUDIT),
    reifying("account", &AUDITED),
];

/// The questions: whether `a` chains to `c`, whether `c` is below `e`, and
/// whether `b` is below `a`.
static QUESTIONS: [Triple<'static>; 3] = [triple(A, CHAIN, C), triple(C, LT, E), triple(B, LT, A)];

/// A prepared theory with the queries of the questions.
struct Stated {
    theory: PreparedTheory,
    questions: Vec<QueryRef>,
}

/// The survey read from its graph.
fn read() -> Stated {
    let mut vocabulary = Vocabulary::new(false);
    let bound = vocabulary.bound();
    let binding = bound.binding();
    elaborate(&mut vocabulary.draft, &binding, &SURVEYED).unwrap();
    let ask = |asked: &Triple<'static>| question(&mut vocabulary.draft, &binding, asked).unwrap();
    let questions = QUESTIONS.iter().map(ask).collect();
    Stated {
        theory: vocabulary.prepare(),
        questions,
    }
}

/// The survey stated natively, with the vocabulary, the items and the
/// claims declared in the opposite order.
fn native() -> Stated {
    let mut vocabulary = Vocabulary::new(true);
    let mut items = BTreeMap::new();
    for name in [E, D, C, B, A] {
        let symbol = vocabulary.draft.symbol(name, vocabulary.item).unwrap();
        items.insert(name, vocabulary.draft.constant(symbol).unwrap());
    }
    let (survey, audit) = (vocabulary.survey, vocabulary.audit);
    let claims = [
        (B, A, audit, Force::Asserted),
        (C, E, survey, Force::Quoted),
        (D, C, survey, Force::Asserted),
        (A, D, survey, Force::Asserted),
        (B, C, survey, Force::Asserted),
        (A, B, survey, Force::Asserted),
    ];
    for (lower, upper, scope, force) in claims {
        let atom = vocabulary.atom(vocabulary.lt, items[lower], items[upper]);
        let (content, source) = (Signed::positive(atom), SourceRef::new(SOURCE));
        vocabulary
            .draft
            .claim(content, scope, force, source)
            .unwrap();
    }
    let asked = [
        (vocabulary.chain, A, C),
        (vocabulary.lt, C, E),
        (vocabulary.lt, B, A),
    ];
    let ask = |(relation, left, right): (SymbolRef, &str, &str)| {
        let atom = vocabulary.atom(relation, items[left], items[right]);
        vocabulary.draft.query(atom).unwrap()
    };
    let questions = asked.map(ask).to_vec();
    Stated {
        theory: vocabulary.prepare(),
        questions,
    }
}

/// Answers one question from the asserted claims of the named scopes.
fn investigate(stated: &Stated, asked: usize, scopes: &[&str]) -> Report {
    capped(stated, asked, scopes, WIDE.steps)
}

/// Answers one question within a step ceiling.
fn capped(stated: &Stated, asked: usize, scopes: &[&str], steps: u64) -> Report {
    let request = Request {
        question: stated.questions[asked],
        scope: scopes[0].into(),
        contract: Selection::signed_rules(),
        envelopes: Envelopes {
            resource: ResourceEnvelope { steps, ..WIDE },
            epistemic: EpistemicEnvelope {
                scopes: scopes.iter().map(|&name| name.into()).collect(),
            },
            value: ValueEnvelope::default(),
        },
    };
    Engine::new(GRANT).investigate(&stated.theory, &request, &Cancellation::new())
}

/// Each question with the scopes it reads and its answer.
const CASES: [(usize, &[&str], Information); 6] = [
    (0, &["survey"], Information::Supported),
    (0, &["audit"], Information::Neither),
    (1, &["survey", "audit"], Information::Neither),
    (2, &["survey"], Information::Opposed),
    (2, &["survey", "audit"], Information::Both),
    (2, &["audit"], Information::Supported),
];

/// INVARIANT: a theory read from a graph and the same theory stated
/// natively have one snapshot identity, and every question returns the same
/// result and the same evidence identities in both. The native draft
/// declares everything in the opposite order and `a` chains to `c` in two
/// ways, so an identity over handles or positions differs, and so does a
/// search that keeps the first derivation it meets. One step below the work
/// of a question, both stop with the budget exhausted, decide nothing and
/// hold no evidence.
#[test]
fn a_graph_and_its_native_statement_have_one_snapshot_and_answer_alike() {
    let (read, native) = (read(), native());
    assert_eq!(read.theory.snapshot(), native.theory.snapshot());
    for (asked, scopes, information) in CASES {
        let (found, stated) = (
            investigate(&read, asked, scopes),
            investigate(&native, asked, scopes),
        );
        assert_eq!(found.evaluation, Evaluation::Completed);
        assert_eq!(found.information, information, "{asked} in {scopes:?}");
        assert_eq!(found.input, stated.input);
        assert_eq!(found.evaluation, stated.evaluation);
        assert_eq!(found.completeness, stated.completeness);
        assert_eq!(found.preservation, stated.preservation);
        assert_eq!(found.information, stated.information);
        assert_eq!(found.attempt, stated.attempt);
        assert_eq!(found.identities, stated.identities);
        assert_ne!(found.identities, Identities::default());
    }

    let needed = investigate(&read, 0, &["survey"]).attempt.unwrap().work;
    for stated in [&read, &native] {
        let stopped = capped(stated, 0, &["survey"], needed.steps - 1);
        let Evaluation::Stopped(stop) = stopped.evaluation else {
            panic!(
                "an attempt below its work completes: {:?}",
                stopped.evaluation
            );
        };
        assert!(matches!(stop, Stop::BudgetExhausted(_)));
        assert_eq!(stopped.information, Information::Undetermined);
        assert_eq!(stopped.identities, Identities::default());
        assert_eq!(stopped.proof, None);
    }
}

/// INVARIANT: a triple term that is reified and not asserted stays
/// unasserted. The survey mentions that `c` is below `e`: the theory holds
/// that as one quoted claim in the scope of the graph, and the question does
/// not follow in any scope. A reading that asserts every triple term
/// supports it.
#[test]
fn a_reified_triple_term_is_quoted_and_is_never_a_premise() {
    let read = read();
    let claims = read.theory.claims();
    let quoted: Vec<_> = claims
        .iter()
        .filter(|claim| claim.force == Force::Quoted)
        .collect();
    assert_eq!(quoted.len(), 1);
    assert_eq!(read.theory.scope_name(quoted[0].scope), Ok("survey"));
    assert_eq!(quoted[0].source, SourceRef::new(SOURCE));
    let report = investigate(&read, 1, &["survey", "audit"]);
    assert_eq!(report.information, Information::Neither);
    assert_eq!(report.proof, None);
}

/// INVARIANT: a reifier that carries a bound scope annotation asserts its
/// triple term in that scope only. The account that `b` is below `a` is one
/// claim of the audit, whichever of its two triples comes first. A request
/// that reads the survey alone finds it opposed, one that reads both scopes
/// finds it supported and opposed, and one that reads the audit alone finds
/// it supported. A reading that also asserts it in the scope of the graph
/// supports it from the survey, and one that drops the annotation never
/// supports it. A reifier with two annotations asserts its triple term in
/// both scopes, where a reading that keeps one scope for each reifier states
/// one claim.
#[test]
fn a_scope_annotation_asserts_its_triple_term_in_that_scope_only() {
    let read = read();
    let audit = read.theory.scope("audit").unwrap();
    let claims = read.theory.claims();
    assert_eq!(claims.len(), 6);
    let audited: Vec<_> = claims.iter().filter(|claim| claim.scope == audit).collect();
    assert_eq!(audited.len(), 1);
    assert_eq!(audited[0].force, Force::Asserted);
    let cases: [(&[&str], Information); 3] = [
        (&["survey"], Information::Opposed),
        (&["survey", "audit"], Information::Both),
        (&["audit"], Information::Supported),
    ];
    for (scopes, information) in cases {
        assert_eq!(investigate(&read, 2, scopes).information, information);
    }

    let mut vocabulary = Vocabulary::new(false);
    let bound = vocabulary.bound();
    let twice = [
        annotated("account", AUDIT),
        reifying("account", &AUDITED),
        annotated("account", SURVEY),
    ];
    elaborate(&mut vocabulary.draft, &bound.binding(), &twice).unwrap();
    let theory = vocabulary.prepare();
    let name = |claim: &entailkit::Claim| theory.scope_name(claim.scope).unwrap();
    let mut scopes: Vec<_> = theory.claims().iter().map(name).collect();
    scopes.sort_unstable();
    assert_eq!(scopes, ["audit", "survey"]);
}

/// The kind, the path and the cause of a diagnostic.
type Fault<'a> = (Kind, &'a str, GraphError);

/// Reads a graph that is at fault and expects exactly these faults, in
/// the order of the graph.
fn rejected(
    bound: &Bound,
    vocabulary: &mut Vocabulary,
    graph: &[Triple<'static>],
    faults: &[Fault<'_>],
) {
    let found = elaborate(&mut vocabulary.draft, &bound.binding(), graph).unwrap_err();
    let paths: Vec<String> = found.iter().map(|each| each.path().to_string()).collect();
    let found: Vec<Fault<'_>> = found
        .iter()
        .zip(&paths)
        .map(|(each, path)| (each.kind(), path.as_str(), *each.cause()))
        .collect();
    assert_eq!(found, faults);
}

/// A triple term over a predicate that the binding does not cover.
static NEAR: Triple<'static> = triple(A, "urn:example:near", B);
/// A triple term whose object is a triple term.
static NESTED: Triple<'static> = Triple {
    subject: Term::Iri(A),
    predicate: LT,
    object: Term::Triple(&MENTIONED),
};

/// A graph whose first and last triples are read. Each of the others is at
/// fault in its own way.
fn uncovered() -> [Triple<'static>; 12] {
    let number = Term::Literal(Literal {
        lexical: "3",
        datatype: "http://www.w3.org/2001/XMLSchema#integer",
        language: None,
        direction: None,
    });
    [
        triple(A, LT, B),
        triple(A, "urn:example:near", B),
        Triple {
            object: number,
            ..triple(A, LT, B)
        },
        Triple {
            subject: Term::Blank("someone"),
            ..triple(A, LT, B)
        },
        Triple {
            object: Term::Iri(B),
            ..reifying("mention", &MENTIONED)
        },
        reifying("mention", &NEAR),
        reifying("mention", &NESTED),
        annotated("mention", "urn:example:census"),
        annotated("nothing", AUDIT),
        Triple {
            subject: Term::Iri("mention"),
            ..annotated("mention", AUDIT)
        },
        Triple {
            subject: number,
            ..reifying("mention", &MENTIONED)
        },
        triple(B, LT, C),
    ]
}

/// INVARIANT: a triple that the binding does not cover is rejected with a
/// diagnostic that names it and the part at fault, and the triples after it
/// are still read. Nothing is dropped in silence: a predicate with no
/// binding, an operand that is not an identifier, a reifying triple with no
/// triple term, a triple term the binding does not cover, a scope the
/// binding does not name and an annotation of something that reifies
/// nothing are each reported. An identifier and a blank node with one text
/// are two nodes, so an annotation of the identifier does not reach the
/// reifier that the blank node is. A question over a predicate that states
/// no relation has no binding. A question at fault adds nothing to the
/// draft: its subject names no symbol the draft lacks, where a reading that
/// declares the subject before it checks the object changes the snapshot.
#[test]
fn a_triple_the_binding_does_not_cover_is_rejected_at_its_position() {
    let graph = uncovered();
    let mut vocabulary = Vocabulary::new(false);
    let expected = [
        (Kind::Unsupported, "triples[1]", GraphError::Unbound),
        (Kind::Unsupported, "triples[2].object", GraphError::Term),
        (Kind::Unsupported, "triples[3].subject", GraphError::Term),
        (
            Kind::InvalidInput,
            "triples[4].object",
            GraphError::NotTripleTerm,
        ),
        (Kind::Unsupported, "triples[5].object", GraphError::Unbound),
        (
            Kind::Unsupported,
            "triples[6].object.object",
            GraphError::Term,
        ),
        (
            Kind::Unsupported,
            "triples[7].object",
            GraphError::UnboundScope,
        ),
        (
            Kind::InvalidInput,
            "triples[8].subject",
            GraphError::NotReifier,
        ),
        (
            Kind::InvalidInput,
            "triples[9].subject",
            GraphError::NotReifier,
        ),
        (Kind::Unsupported, "triples[10].subject", GraphError::Term),
    ];
    rejected(&vocabulary.bound(), &mut vocabulary, &graph, &expected);

    let binding = vocabulary.bound();
    let asked = question(&mut vocabulary.draft, &binding.binding(), &graph[1]).unwrap_err();
    assert_eq!(asked.path().to_string(), "question");
    assert_eq!(asked.cause(), &GraphError::Unbound);
    let before = vocabulary.prepare();
    let unread = Triple {
        subject: Term::Iri(E),
        ..graph[2]
    };
    let asked = question(&mut vocabulary.draft, &binding.binding(), &unread).unwrap_err();
    assert_eq!(asked.path().to_string(), "question.object");
    assert_eq!(vocabulary.prepare().snapshot(), before.snapshot());
    let asked = question(&mut vocabulary.draft, &binding.binding(), &graph[8]).unwrap_err();
    assert_eq!(asked.cause(), &GraphError::Unbound);
}

/// INVARIANT: a predicate with two bindings is read under neither. Each
/// triple that uses it is rejected, as a triple of the graph, inside a
/// triple term and as a question, and so is an annotation whose object names
/// two scopes. A predicate that is both a relation and the reifying
/// predicate has two bindings. A reading that takes the first binding reads
/// every one of these triples.
#[test]
fn a_predicate_with_two_bindings_is_rejected_at_each_triple_that_uses_it() {
    let mut vocabulary = Vocabulary::new(false);
    let mut bound = vocabulary.bound();
    bound
        .relations
        .push(vocabulary.relation(LT, vocabulary.chain));
    bound.scopes.push((AUDIT, vocabulary.survey));
    let graph = [
        triple(A, LT, B),
        triple(A, CHAIN, B),
        reifying("mention", &MENTIONED),
        annotated("mention", AUDIT),
        annotated("mention", SURVEY),
    ];
    let expected = [
        (Kind::InvalidInput, "triples[0]", GraphError::Ambiguous),
        (
            Kind::InvalidInput,
            "triples[2].object",
            GraphError::Ambiguous,
        ),
        (
            Kind::InvalidInput,
            "triples[3].object",
            GraphError::AmbiguousScope,
        ),
    ];
    rejected(&bound, &mut vocabulary, &graph, &expected);
    let asked = question(&mut vocabulary.draft, &bound.binding(), &graph[0]).unwrap_err();
    assert_eq!(asked.cause(), &GraphError::Ambiguous);

    let mut bound = vocabulary.bound();
    bound
        .relations
        .push(vocabulary.relation(REIFIES, vocabulary.lt));
    let expected = [(Kind::InvalidInput, "triples[2]", GraphError::Ambiguous)];
    rejected(&bound, &mut vocabulary, &graph[..3], &expected);
}

/// The codes a host reads from a graph fault: its own, then that of each
/// cause beneath it. A graph fault holds no other field.
#[derive(Default)]
struct Codes(Vec<&'static str>);

impl<'error> ErrorVisitor<'error> for Codes {
    fn variant(&mut self, code: &'static str) {
        self.0.push(code);
    }

    fn value(&mut self, name: Option<&'static str>, value: ErrorValue<'error>) {
        if let (Some("cause"), ErrorValue::Cause(cause)) = (name, value) {
            cause.visit(self);
        } else {
            self.0.push("unexpected field");
        }
    }

    fn begin_list(&mut self, _: Option<&'static str>, _: usize) {
        self.0.push("unexpected list");
    }

    fn end_list(&mut self) {}

    fn begin_record(&mut self, _: Option<&'static str>, _: &'static str) {
        self.0.push("unexpected record");
    }

    fn end_record(&mut self) {}
}

/// INVARIANT: a host reads each graph fault by its documented code, and a
/// fault of the draft with the handle error beneath it.
#[test]
fn each_graph_fault_reads_as_its_documented_code() {
    let cases = [
        (GraphError::Unbound, &["graph-unbound"][..]),
        (GraphError::Ambiguous, &["graph-ambiguous"]),
        (GraphError::Term, &["graph-term"]),
        (GraphError::NotTripleTerm, &["graph-not-triple-term"]),
        (GraphError::UnboundScope, &["graph-unbound-scope"]),
        (GraphError::AmbiguousScope, &["graph-ambiguous-scope"]),
        (GraphError::NotReifier, &["graph-not-reifier"]),
        (
            GraphError::Draft(HandleError::Full),
            &["graph-draft", "handle-full"],
        ),
    ];
    for (fault, expected) in cases {
        let mut codes = Codes::default();
        fault.visit(&mut codes);
        assert_eq!(codes.0, expected);
    }
}
