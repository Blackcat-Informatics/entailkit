// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A host's reading of each public error: its code and its fields through a
//! visitor, without a rendered message. The expected readings are those the
//! structured error schema of the architecture book states.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::fmt::Write;

use entailkit_core::Arena;
use entailkit_datalog::Halt;
use entailkit_entailment::{GraphFault, RifFault, Unread};
use entailkit_ir::Unprepared;
use entailkit_kernel::Refusal;
use entailkit_rdf::GraphError;
use thin_rust_error::{ErrorValue, ErrorVisitor, StructuredError};

use crate::{
    Bound, Cancellation, Cause, ChaseFault, ContractError, Denial, Diagnostic, Digest, Fragment,
    HandleError, Incompatibility, Kind, Mismatch, Models, Negation, Refused, Rejection,
    RequestError, SourcePath, Stop, Syntax, TermError, TermStore, TheoryError, Uncertain,
    Unsupported, Unverified,
};

/// A visit written out: the code, then each field as `name=kind:value`. A
/// nested cause or record stands in parentheses after its kind, and a list
/// stands in brackets.
#[derive(Default)]
struct Transcript(String);

impl Transcript {
    /// Starts an entry: a space after an earlier one, then the name of the
    /// field. A list entry has no name.
    fn entry(&mut self, name: Option<&'static str>) {
        if !self.0.is_empty() && !self.0.ends_with(['(', '[']) {
            self.0.push(' ');
        }
        if let Some(name) = name {
            self.0.push_str(name);
            self.0.push('=');
        }
    }

    /// Writes a nested value through this visitor.
    fn nested(&mut self, kind: &str, value: &dyn StructuredError) {
        self.0.push_str(kind);
        self.0.push_str(":(");
        value.visit(self);
        self.0.push(')');
    }
}

impl<'error> ErrorVisitor<'error> for Transcript {
    fn variant(&mut self, code: &'static str) {
        self.0.push_str(code);
    }

    fn value(&mut self, name: Option<&'static str>, value: ErrorValue<'error>) {
        self.entry(name);
        match value {
            ErrorValue::Absent => self.0.push_str("absent"),
            ErrorValue::Unsigned(number) => write!(self.0, "unsigned:{number}").unwrap(),
            ErrorValue::Signed(number) => write!(self.0, "signed:{number}").unwrap(),
            ErrorValue::Code(code) => write!(self.0, "code:{code}").unwrap(),
            ErrorValue::Identifier(name) => write!(self.0, "identifier:{name}").unwrap(),
            ErrorValue::Bytes(bytes) => {
                self.0.push_str("bytes:");
                for byte in bytes {
                    write!(self.0, "{byte:02x}").unwrap();
                }
            }
            ErrorValue::Cause(cause) => self.nested("cause", cause),
            ErrorValue::Record(record) => self.nested("record", record),
            // The schema uses no other kind, so another one fails a reading.
            _ => self.0.push_str("other-kind"),
        }
    }

    fn begin_list(&mut self, name: Option<&'static str>, _length: usize) {
        self.entry(name);
        self.0.push('[');
    }

    fn end_list(&mut self) {
        self.0.push(']');
    }

    fn begin_record(&mut self, name: Option<&'static str>, code: &'static str) {
        self.entry(name);
        write!(self.0, "record:({code}").unwrap();
    }

    fn end_record(&mut self) {
        self.0.push(')');
    }
}

/// The transcript of a visit to one error.
pub(super) fn read(error: &dyn StructuredError) -> String {
    let mut transcript = Transcript::default();
    error.visit(&mut transcript);
    transcript.0
}

/// The bytes of a digest as a transcript writes them.
fn bytes(digest: &Digest) -> String {
    let mut text = String::from("bytes:");
    for byte in digest.as_bytes() {
        write!(text, "{byte:02x}").unwrap();
    }
    text
}

/// Asserts the reading of each error of a table.
fn assert_reads(table: &[(&dyn StructuredError, &str)]) {
    for (error, expected) in table {
        assert_eq!(read(*error), *expected);
    }
}

const STEPS: Bound = Bound {
    name: "steps",
    limit: 8,
    observed: 9,
};

const STEPS_READ: &str = "bound name=code:steps limit=unsigned:8 observed=unsigned:9";

/// The nested values whose fields a constant fixes.
const NESTED: &[(&dyn StructuredError, &str)] = &[
    (&STEPS, STEPS_READ),
    (
        &Syntax::SignedRules.descriptor(),
        "descriptor facet=code:syntax id=code:signed-rules admission=code:limited \
         evaluation=code:limited",
    ),
    (
        &Models::Least.descriptor(),
        "descriptor facet=code:models id=code:least admission=code:available \
         evaluation=code:available",
    ),
    (
        &Negation::Failure.descriptor(),
        "descriptor facet=code:negation id=code:failure admission=code:planned \
         evaluation=code:planned",
    ),
    (
        &Unsupported::Variable {
            rule: 2,
            variable: 3,
        },
        "unsupported-variable rule=unsigned:2 variable=unsigned:3",
    ),
    (
        &Unsupported::Existential { rule: 2 },
        "unsupported-existential rule=unsigned:2",
    ),
    (
        &Unsupported::Uncertified { rule: 2 },
        "unsupported-uncertified rule=unsigned:2",
    ),
];

/// The layers whose fields a constant fixes.
const LAYERS: &[(&dyn StructuredError, &str)] = &[
    (
        &Cause::Theory(TheoryError::NotProposition),
        "cause-theory cause=cause:(theory-not-proposition)",
    ),
    (
        &Cause::Contract(ContractError::ValueConstraint),
        "cause-contract cause=cause:(contract-value-constraint)",
    ),
    (
        &Cause::Request(RequestError::Continuation),
        "cause-request cause=cause:(request-continuation)",
    ),
    (
        &Cause::Graph(GraphFault::Subject),
        "cause-graph cause=cause:(graph-fault-subject)",
    ),
    (
        &Unverified::Mismatch(Mismatch::Holds),
        "unverified-mismatch cause=cause:(mismatch-holds)",
    ),
    (
        &Unverified::Stopped(Stop::Cancelled),
        "unverified-stopped cause=cause:(stop-cancelled)",
    ),
    (
        &Refusal::Mismatch(Mismatch::Conclusion),
        "refusal-mismatch cause=cause:(mismatch-conclusion)",
    ),
    (
        &Refusal::Stopped(Stop::Cancelled),
        "refusal-stopped cause=cause:(stop-cancelled)",
    ),
    (
        &Halt::Stopped(Stop::Cancelled),
        "halt-stopped cause=cause:(stop-cancelled)",
    ),
    (
        &Halt::Unsupported(Unsupported::Variable {
            rule: 2,
            variable: 3,
        }),
        "halt-unsupported part=record:(unsupported-variable rule=unsigned:2 variable=unsigned:3)",
    ),
    (
        &Halt::Failed(Mismatch::Law { rule: 1 }),
        "halt-failed cause=cause:(mismatch-law rule=unsigned:1)",
    ),
];

/// The handle, term and theory errors whose fields a constant fixes.
const TERMS: &[(&dyn StructuredError, &str)] = &[
    (
        &HandleError::OutOfRange {
            index: 7,
            length: 2,
        },
        "handle-out-of-range index=unsigned:7 length=unsigned:2",
    ),
    (&HandleError::Full, "handle-full"),
    (
        &TermError::Handle(HandleError::Full),
        "term-handle cause=cause:(handle-full)",
    ),
    (
        &TermError::OrderExceeded { order: 5, limit: 4 },
        "term-order-exceeded order=unsigned:5 limit=unsigned:4",
    ),
    (
        &TermError::TooManyArguments {
            accepted: 2,
            given: 3,
        },
        "term-too-many-arguments accepted=unsigned:2 given=unsigned:3",
    ),
    (
        &TheoryError::Handle(HandleError::Full),
        "theory-handle cause=cause:(handle-full)",
    ),
    (
        &TheoryError::OrderExceeded { order: 5, limit: 4 },
        "theory-order-exceeded order=unsigned:5 limit=unsigned:4",
    ),
    (&TheoryError::IllSorted, "theory-ill-sorted"),
    (
        &TheoryError::WrongArity {
            accepted: 2,
            given: 3,
        },
        "theory-wrong-arity accepted=unsigned:2 given=unsigned:3",
    ),
    (&TheoryError::NotProposition, "theory-not-proposition"),
    (
        &TheoryError::NegationNotSelected,
        "theory-negation-not-selected",
    ),
    (&TheoryError::DisjunctiveHead, "theory-disjunctive-head"),
    (&TheoryError::EmptyHead, "theory-empty-head"),
    (
        &TheoryError::NegationAsFailure,
        "theory-negation-as-failure",
    ),
    (
        &TheoryError::OutsideFragment(Fragment::VariableHead),
        "theory-outside-fragment fragment=code:variable-head",
    ),
    (&TheoryError::CeilingReached, "theory-ceiling-reached"),
];

/// The contract and request errors whose fields a constant fixes.
const REQUESTS: &[(&dyn StructuredError, &str)] = &[
    (
        &ContractError::Incompatible(Incompatibility::FailureWithoutClosure),
        "contract-incompatible incompatibility=code:failure-without-closure",
    ),
    (
        &ContractError::Unavailable {
            descriptor: Negation::Failure.descriptor(),
        },
        "contract-unavailable descriptor=record:(descriptor facet=code:negation id=code:failure \
         admission=code:planned evaluation=code:planned)",
    ),
    (
        &ContractError::BroaderThanGrant,
        "contract-broader-than-grant",
    ),
    (&ContractError::ValueConstraint, "contract-value-constraint"),
    (
        &RequestError::Question(HandleError::Full),
        "request-question cause=cause:(handle-full)",
    ),
    (&RequestError::Continuation, "request-continuation"),
    (&RequestError::ChasedSelection, "request-chased-selection"),
    (&RequestError::OtherProfile, "request-other-profile"),
    (&RequestError::OtherGraph, "request-other-graph"),
    (&RequestError::CeilingReached, "request-ceiling-reached"),
    (&RequestError::Unaccounted, "request-unaccounted"),
    (&RequestError::Unfunded, "request-unfunded"),
];

/// The stops and the failed checks whose fields a constant fixes.
const CHECKS: &[(&dyn StructuredError, &str)] = &[
    (
        &Stop::BudgetExhausted(STEPS),
        "stop-budget-exhausted bound=record:(bound name=code:steps limit=unsigned:8 \
         observed=unsigned:9)",
    ),
    (&Stop::Cancelled, "stop-cancelled"),
    (&Mismatch::Foreign, "mismatch-foreign"),
    (&Mismatch::Length, "mismatch-length"),
    (&Mismatch::Question, "mismatch-question"),
    (
        &Mismatch::Unsupported(Unsupported::Variable {
            rule: 2,
            variable: 3,
        }),
        "mismatch-unsupported part=record:(unsupported-variable rule=unsigned:2 \
         variable=unsigned:3)",
    ),
    (&Mismatch::Empty, "mismatch-empty"),
    (
        &Mismatch::Claim { step: 4 },
        "mismatch-claim step=unsigned:4",
    ),
    (
        &Mismatch::Quoted { step: 4 },
        "mismatch-quoted step=unsigned:4",
    ),
    (
        &Mismatch::Scope { step: 4 },
        "mismatch-scope step=unsigned:4",
    ),
    (&Mismatch::Rule { step: 4 }, "mismatch-rule step=unsigned:4"),
    (
        &Mismatch::Substitution {
            step: 4,
            expected: 1,
            found: 2,
        },
        "mismatch-substitution step=unsigned:4 expected=unsigned:1 found=unsigned:2",
    ),
    (
        &Mismatch::Sort {
            step: 4,
            variable: 1,
        },
        "mismatch-sort step=unsigned:4 variable=unsigned:1",
    ),
    (
        &Mismatch::Open {
            step: 4,
            variable: 1,
        },
        "mismatch-open step=unsigned:4 variable=unsigned:1",
    ),
    (
        &Mismatch::Value {
            step: 4,
            variable: 1,
        },
        "mismatch-value step=unsigned:4 variable=unsigned:1",
    ),
    (
        &Mismatch::Ports {
            step: 4,
            expected: 2,
            found: 3,
        },
        "mismatch-ports step=unsigned:4 expected=unsigned:2 found=unsigned:3",
    ),
    (
        &Mismatch::Order { step: 4, port: 1 },
        "mismatch-order step=unsigned:4 port=unsigned:1",
    ),
    (
        &Mismatch::Premise { step: 4, port: 1 },
        "mismatch-premise step=unsigned:4 port=unsigned:1",
    ),
    (&Mismatch::Conclusion, "mismatch-conclusion"),
    (
        &Mismatch::Identity { step: 4 },
        "mismatch-identity step=unsigned:4",
    ),
    (
        &Mismatch::Levels {
            expected: 2,
            found: 1,
        },
        "mismatch-levels expected=unsigned:2 found=unsigned:1",
    ),
    (
        &Mismatch::Base { claim: 5 },
        "mismatch-base claim=unsigned:5",
    ),
    (
        &Mismatch::Level { rule: 6 },
        "mismatch-level rule=unsigned:6",
    ),
    (
        &Mismatch::Lower { height: 3 },
        "mismatch-lower height=unsigned:3",
    ),
    (
        &Mismatch::Table { table: 5 },
        "mismatch-table table=unsigned:5",
    ),
    (
        &Mismatch::Row {
            table: 5,
            row: 6,
            expected: 2,
            found: 3,
        },
        "mismatch-row table=unsigned:5 row=unsigned:6 expected=unsigned:2 found=unsigned:3",
    ),
    (
        &Mismatch::Entry {
            table: 5,
            row: 6,
            operand: 1,
        },
        "mismatch-entry table=unsigned:5 row=unsigned:6 operand=unsigned:1",
    ),
    (
        &Mismatch::Asserted { claim: 7 },
        "mismatch-asserted claim=unsigned:7",
    ),
    (
        &Mismatch::Slice {
            rule: 2,
            literal: 1,
        },
        "mismatch-slice rule=unsigned:2 literal=unsigned:1",
    ),
    (&Mismatch::Law { rule: 2 }, "mismatch-law rule=unsigned:2"),
    (&Mismatch::Holds, "mismatch-holds"),
    (&Mismatch::Uncovered, "mismatch-uncovered"),
    (
        &Mismatch::Repeated { table: 4, row: 3 },
        "mismatch-repeated table=unsigned:4 row=unsigned:3",
    ),
    (
        &Mismatch::Unfounded { table: 3, row: 7 },
        "mismatch-unfounded table=unsigned:3 row=unsigned:7",
    ),
    (
        &Mismatch::Termination(Uncertain::Schedule),
        "mismatch-termination cause=cause:(uncertain-schedule)",
    ),
    (
        &Mismatch::Chase(ChaseFault::Active { rule: 1 }),
        "mismatch-chase cause=cause:(chase-active rule=unsigned:1)",
    ),
];

/// INVARIANT: a nested value reads as its documented record. A handle reads
/// as its position and the generation of the arena that issued it, and two
/// arenas read as two generations.
#[test]
fn a_nested_value_reads_as_its_documented_record() {
    let mut arena = Arena::new();
    let first = arena.push('a').unwrap();
    let second = arena.push('b').unwrap();
    let generation = read(&arena.generation());
    let value = generation
        .strip_prefix("generation value=unsigned:")
        .unwrap();
    assert!(value.parse::<u64>().is_ok(), "{generation}");
    assert_ne!(read(&Arena::<char>::new().generation()), generation);
    let handle = |index| format!("handle index=unsigned:{index} generation=record:({generation})");
    assert_eq!(read(&first), handle(0));
    assert_eq!(read(&second), handle(1));

    let theory = super::ordered().order.prepare().unwrap();
    let (atom, _) = theory.occurrences().next().unwrap();
    let operand = Unsupported::Operand { atom, position: 1 };
    let expected = format!(
        "unsupported-operand atom=record:({}) position=unsigned:1",
        read(&atom)
    );
    assert_eq!(read(&operand), expected);
    assert_reads(NESTED);
}

/// INVARIANT: every registered alternative reads with a documented facet
/// code and two documented status codes, and every facet has one.
#[test]
fn every_registered_alternative_reads_with_documented_codes() {
    const FACETS: [&str; 12] = [
        "syntax",
        "models",
        "consequence",
        "truth",
        "negation",
        "equality",
        "context",
        "evolution",
        "grading",
        "change",
        "structure",
        "assurance",
    ];
    const STATUSES: [&str; 3] = ["available", "limited", "planned"];
    let mut facets = BTreeSet::new();
    for descriptor in super::engine().discover().alternatives {
        let text = read(&descriptor);
        let fields: Vec<&str> = text.split(' ').collect();
        let &["descriptor", facet, _, admission, evaluation] = fields.as_slice() else {
            panic!("{text}");
        };
        let facet = facet.strip_prefix("facet=code:").unwrap();
        assert!(FACETS.contains(&facet), "{text}");
        let admission = admission.strip_prefix("admission=code:").unwrap();
        let evaluation = evaluation.strip_prefix("evaluation=code:").unwrap();
        assert!(
            STATUSES.contains(&admission) && STATUSES.contains(&evaluation),
            "{text}"
        );
        facets.insert(facet.to_string());
    }
    assert_eq!(facets.len(), FACETS.len());
}

/// INVARIANT: a diagnostic reads as its kind, its path from the outermost
/// step, its bound or `absent`, and its cause. A rejection lists its
/// diagnostics in order, and each layer reads with the error beneath it as
/// its cause.
#[test]
fn a_diagnostic_reads_as_its_kind_path_bound_and_cause() {
    let path = SourcePath::root().field("rules").index(2).field("head");
    let steps = "path=[code:rules unsigned:2 code:head]";
    let ill_sorted = Cause::Theory(TheoryError::IllSorted);
    let theory = "cause=cause:(cause-theory cause=cause:(theory-ill-sorted))";
    for (kind, code) in [
        (Kind::InvalidInput, "invalid-input"),
        (Kind::Unsupported, "unsupported"),
        (Kind::Refused, "refused"),
        (Kind::LimitExceeded, "limit-exceeded"),
    ] {
        let diagnostic = Diagnostic::new(kind, path.clone(), ill_sorted.clone());
        let expected = format!("diagnostic kind=code:{code} {steps} bound=absent {theory}");
        assert_eq!(read(&diagnostic), expected);
    }

    let ceiling = Cause::Request(RequestError::CeilingReached);
    let bounded = Diagnostic::new(Kind::LimitExceeded, SourcePath::root(), ceiling);
    let bounded = bounded.with_bound(STEPS);
    let bounded_read = format!(
        "diagnostic kind=code:limit-exceeded path=[] bound=record:({STEPS_READ}) \
         cause=cause:(cause-request cause=cause:(request-ceiling-reached))"
    );
    assert_eq!(read(&bounded), bounded_read);
    let refused = Diagnostic::new(Kind::Refused, path, ill_sorted);
    let refused_read = format!("diagnostic kind=code:refused {steps} bound=absent {theory}");
    let rejection = Rejection::new(vec![refused, bounded.clone()]);
    let expected = format!("rejection diagnostics=[cause:({refused_read}) cause:({bounded_read})]");
    assert_eq!(read(&rejection), expected);
    let input = Unverified::Input(Rejection::new(vec![bounded]));
    let expected =
        format!("unverified-input cause=cause:(rejection diagnostics=[cause:({bounded_read})])");
    assert_eq!(read(&input), expected);
    assert_reads(LAYERS);
}

/// INVARIANT: each handle, term and theory error reads with its documented
/// code and fields. A handle of another arena names both generations, and
/// a name the caller supplied reads as an identifier.
#[test]
fn each_handle_term_and_theory_error_reads_with_its_documented_fields() {
    let (mut home, mut other) = (Arena::new(), Arena::new());
    home.push(()).unwrap();
    let foreign = other.push(()).unwrap();
    let error = home.get(foreign).unwrap_err();
    let expected = format!(
        "handle-foreign-generation expected=record:({}) found=record:({})",
        read(&home.generation()),
        read(&other.generation())
    );
    assert_eq!(read(&error), expected);

    let mut store = TermStore::new();
    let prop = store.prop().unwrap();
    let sort = store.sort("item").unwrap();
    let item = store.base(sort).unwrap();
    let ill_sorted = TermError::IllSorted {
        position: 1,
        expected: item,
        found: prop,
    };
    let expected = format!(
        "term-ill-sorted position=unsigned:1 expected=record:({}) found=record:({})",
        read(&item),
        read(&prop)
    );
    assert_eq!(read(&ill_sorted), expected);

    assert_reads(&[
        (
            &TermError::ConflictingSymbol { name: "lt".into() },
            "term-conflicting-symbol name=identifier:lt",
        ),
        (
            &TermError::OpenTerm {
                variable: "x".into(),
            },
            "term-open variable=identifier:x",
        ),
        (
            &TermError::RepeatedBinder {
                variable: "x".into(),
            },
            "term-repeated-binder variable=identifier:x",
        ),
        (
            &TheoryError::ConflictingSymbol { name: "lt".into() },
            "theory-conflicting-symbol name=identifier:lt",
        ),
        (
            &TheoryError::FreeVariable { name: "v".into() },
            "theory-free-variable name=identifier:v",
        ),
        (
            &TheoryError::RepeatedVariable { name: "v".into() },
            "theory-repeated-variable name=identifier:v",
        ),
        (
            &TheoryError::UnboundHeadVariable { name: "v".into() },
            "theory-unbound-head-variable name=identifier:v",
        ),
        (
            &TheoryError::ExistentialInBody { name: "v".into() },
            "theory-existential-in-body name=identifier:v",
        ),
        (
            &TheoryError::ExistentialNotInHead { name: "v".into() },
            "theory-existential-not-in-head name=identifier:v",
        ),
        (
            &TheoryError::ForbiddenHead {
                relation: "lt".into(),
            },
            "theory-forbidden-head relation=identifier:lt",
        ),
    ]);
    assert_reads(TERMS);
}

/// INVARIANT: a refused construction reads as the name of its constructor
/// and the code of its fault, with the position of the part when one part is
/// at fault and `absent` otherwise. A fault of a triple term in the evidence
/// names it or its step.
#[test]
fn a_refused_construction_reads_with_its_documented_fields() {
    use entailkit_ir::ConstructionFault;

    assert_reads(&[
        (
            &TheoryError::Construction {
                constructor: "quoted".into(),
                fault: ConstructionFault::Recursive,
            },
            "theory-construction constructor=identifier:quoted fault=code:recursive \
             position=absent",
        ),
        (
            &TheoryError::Construction {
                constructor: "quoted".into(),
                fault: ConstructionFault::Part { position: 1 },
            },
            "theory-construction constructor=identifier:quoted fault=code:part \
             position=unsigned:1",
        ),
        (
            &ChaseFault::Part { quoted: 12 },
            "chase-part quoted=unsigned:12",
        ),
        (
            &ChaseFault::Same { quoted: 13 },
            "chase-same quoted=unsigned:13",
        ),
        (
            &ChaseFault::Unbuilt { quoted: 14 },
            "chase-unbuilt quoted=unsigned:14",
        ),
        (
            &ChaseFault::Unnamed { step: 15 },
            "chase-unnamed step=unsigned:15",
        ),
    ]);
}

/// INVARIANT: a refusal by the account and a faulty draft have distinct
/// codes. Both retain the nested cause.
#[test]
fn preparation_distinguishes_a_stop_from_a_fault() {
    let faults = Unprepared::<Stop>::Faults(vec![Diagnostic::new(
        Kind::InvalidInput,
        SourcePath::root().field("claims").index(1),
        TheoryError::IllSorted,
    )]);
    let bound = Bound {
        name: "memory",
        ..STEPS
    };
    assert_reads(&[
        (
            &Unprepared::Stopped(bound),
            "unprepared-stopped cause=cause:(bound name=code:memory limit=unsigned:8 observed=unsigned:9)",
        ),
        (
            &faults,
            "unprepared-faults diagnostics=[cause:(diagnostic kind=code:invalid-input \
            path=[code:claims unsigned:1] bound=absent cause=cause:(theory-ill-sorted))]",
        ),
    ]);
}

/// INVARIANT: each contract and request error reads with its documented
/// code and fields. A content identity reads as the bytes of its digest.
#[test]
fn each_contract_and_request_error_reads_with_its_documented_fields() {
    let (prepared, requested) = (Digest::of(b"prepared"), Digest::of(b"requested"));
    let mismatch = RequestError::ContractMismatch {
        prepared,
        requested,
    };
    let expected = format!(
        "request-contract-mismatch prepared={} requested={}",
        bytes(&prepared),
        bytes(&requested)
    );
    assert_eq!(read(&mismatch), expected);
    let stale = RequestError::StaleSnapshot {
        expected: prepared,
        found: requested,
    };
    assert_eq!(
        read(&stale),
        format!(
            "request-stale-snapshot expected={} found={}",
            bytes(&prepared),
            bytes(&requested)
        )
    );
    assert_reads(&[
        (
            &ContractError::ScopeNotGranted {
                scope: "audit".into(),
            },
            "contract-scope-not-granted scope=identifier:audit",
        ),
        (
            &RequestError::UnknownScope {
                scope: "audit".into(),
            },
            "request-unknown-scope scope=identifier:audit",
        ),
        (
            &RequestError::ScopeNotSelected {
                scope: "audit".into(),
            },
            "request-scope-not-selected scope=identifier:audit",
        ),
        (
            &RequestError::OutsideInvestigation {
                scope: "audit".into(),
            },
            "request-outside-investigation scope=identifier:audit",
        ),
    ]);
    assert_reads(REQUESTS);
}

/// INVARIANT: each stop and each failed check reads with its documented
/// code and fields.
#[test]
fn each_stop_and_failed_check_reads_with_its_documented_fields() {
    let (expected, found) = (Digest::of(b"expected"), Digest::of(b"found"));
    let snapshot = Mismatch::Snapshot { expected, found };
    let read_snapshot = format!(
        "mismatch-snapshot expected={} found={}",
        bytes(&expected),
        bytes(&found)
    );
    assert_eq!(read(&snapshot), read_snapshot);
    assert_reads(CHECKS);
}

/// A refused branch exposes the denial and the identity and work of any
/// continuation that it returns.
#[test]
fn a_refused_branch_preserves_the_reason_and_the_returned_continuation() {
    let rejection = Rejection::new(vec![Diagnostic::new(
        Kind::Refused,
        SourcePath::root(),
        Cause::Request(RequestError::Unfunded),
    )]);
    let mut refused = Refused {
        denial: Denial::Rejected(rejection),
        continuation: None,
    };
    assert_eq!(
        read(&refused),
        "refused cause=cause:(denial-rejected cause=cause:(rejection \
        diagnostics=[cause:(diagnostic kind=code:refused path=[] bound=absent \
        cause=cause:(cause-request cause=cause:(request-unfunded)))])) continuation=absent"
    );

    let case = super::ordered();
    let theory = case.order.prepare().unwrap();
    let request = super::request(case.query);
    let report = super::engine().investigate(&theory, &request, &Cancellation::new());
    let held = report.continuation.unwrap();
    let expected = format!(
        "refused cause=cause:(denial-stopped cause=cause:(stop-cancelled)) \
            continuation=record:(continuation snapshot={} question={} steps=unsigned:{})",
        bytes(&held.snapshot()),
        bytes(&held.question()),
        held.work().steps
    );
    refused.denial = Denial::Stopped(Stop::Cancelled);
    refused.continuation = Some(held);
    assert_eq!(read(&refused), expected);
}

/// A host can distinguish graph binding errors from faults in a graph or in
/// the rules given to a regime and follow the diagnostics of an unread graph.
#[test]
fn graph_readers_name_the_fault_and_preserve_its_causes() {
    let faults = Unread::Faults(vec![Diagnostic::new(
        Kind::InvalidInput,
        SourcePath::root()
            .field("triples")
            .index(2)
            .field("subject"),
        GraphFault::Subject,
    )]);
    assert_reads(&[
        (&GraphError::Unbound, "graph-unbound"),
        (&GraphError::Ambiguous, "graph-ambiguous"),
        (&GraphError::Term, "graph-term"),
        (&GraphError::NotTripleTerm, "graph-not-triple-term"),
        (&GraphError::UnboundScope, "graph-unbound-scope"),
        (&GraphError::AmbiguousScope, "graph-ambiguous-scope"),
        (&GraphError::NotReifier, "graph-not-reifier"),
        (
            &GraphError::Draft(HandleError::Full),
            "graph-draft cause=cause:(handle-full)",
        ),
        (&entailkit_theories::Unread::IllTyped, "datatype-ill-typed"),
        (
            &entailkit_theories::Unread::Restricted,
            "datatype-restricted",
        ),
        (
            &GraphFault::IllTyped(crate::entailment::Datatype::Integer),
            "graph-fault-ill-typed datatype=identifier:http://www.w3.org/2001/XMLSchema#integer",
        ),
        (
            &GraphFault::Full(HandleError::Full),
            "graph-fault-full cause=cause:(handle-full)",
        ),
        (&RifFault::Blank, "rif-fault-blank"),
        (&RifFault::TripleTerm, "rif-fault-triple-term"),
        (
            &RifFault::Unsafe {
                variable: "x".into(),
            },
            "rif-fault-unsafe variable=identifier:x",
        ),
        (
            &Unread::Stopped(Stop::Cancelled),
            "unread-stopped cause=cause:(stop-cancelled)",
        ),
        (
            &faults,
            "unread-faults diagnostics=[cause:(diagnostic kind=code:invalid-input \
            path=[code:triples unsigned:2 code:subject] bound=absent cause=cause:(graph-fault-subject))]",
        ),
    ]);
}

/// A failed termination certificate identifies the obligation it failed
/// and distinguishes the positions, rules and identities involved.
#[test]
fn a_termination_fault_identifies_the_failed_obligation() {
    let (expected, found) = (Digest::of(b"expected"), Digest::of(b"found"));
    let identities = format!("expected={} found={}", bytes(&expected), bytes(&found));
    assert_reads(&[
        (
            &Uncertain::Law {
                expected: 1,
                found: 2,
            },
            "uncertain-law expected=unsigned:1 found=unsigned:2",
        ),
        (
            &Uncertain::Program { expected, found },
            &format!("uncertain-program {identities}"),
        ),
        (&Uncertain::Schedule, "uncertain-schedule"),
        (
            &Uncertain::Source { expected, found },
            &format!("uncertain-source {identities}"),
        ),
        (
            &Uncertain::Position { entry: 3 },
            "uncertain-position entry=unsigned:3",
        ),
        (
            &Uncertain::Unranked { rule: 2 },
            "uncertain-unranked rule=unsigned:2",
        ),
        (
            &Uncertain::Order { rule: 1 },
            "uncertain-order rule=unsigned:1",
        ),
        (
            &Uncertain::Flow {
                written: 2,
                read: 3,
            },
            "uncertain-flow written=unsigned:2 read=unsigned:3",
        ),
        (
            &Uncertain::Unreached {
                rule: 1,
                variable: 2,
            },
            "uncertain-unreached rule=unsigned:1 variable=unsigned:2",
        ),
        (
            &Uncertain::Reach { entry: 5 },
            "uncertain-reach entry=unsigned:5",
        ),
        (
            &Uncertain::Escape { entry: 2, rule: 1 },
            "uncertain-escape entry=unsigned:2 rule=unsigned:1",
        ),
        (
            &Uncertain::Precedence { entry: 1, rule: 2 },
            "uncertain-precedence entry=unsigned:1 rule=unsigned:2",
        ),
        (
            &Uncertain::Block { entry: 7 },
            "uncertain-block entry=unsigned:7",
        ),
        (
            &Uncertain::Replay { entry: 1, step: 4 },
            "uncertain-replay entry=unsigned:1 step=unsigned:4",
        ),
        (
            &Uncertain::Row { table: 2, row: 6 },
            "uncertain-row table=unsigned:2 row=unsigned:6",
        ),
        (
            &Uncertain::Open { entry: 8 },
            "uncertain-open entry=unsigned:8",
        ),
    ]);
}

/// A failed chase distinguishes an absent question from a question with a
/// digest and identifies the witness, step or rule of every other fault.
#[test]
fn a_chase_fault_names_its_question_or_position() {
    let digest = Digest::of(b"question");
    let question = bytes(&digest);
    assert_reads(&[
        (
            &ChaseFault::Question {
                expected: None,
                found: Some(digest),
            },
            &format!("chase-question expected=absent found={question}"),
        ),
        (
            &ChaseFault::Question {
                expected: Some(digest),
                found: None,
            },
            &format!("chase-question expected={question} found=absent"),
        ),
        (
            &ChaseFault::Witness { witness: 1 },
            "chase-witness witness=unsigned:1",
        ),
        (
            &ChaseFault::Twin { witness: 2 },
            "chase-twin witness=unsigned:2",
        ),
        (
            &ChaseFault::Orphan { witness: 3 },
            "chase-orphan witness=unsigned:3",
        ),
        (&ChaseFault::Kind { step: 4 }, "chase-kind step=unsigned:4"),
        (
            &ChaseFault::Created { step: 5 },
            "chase-created step=unsigned:5",
        ),
        (&ChaseFault::Atom { step: 6 }, "chase-atom step=unsigned:6"),
        (
            &ChaseFault::Unlisted { step: 7 },
            "chase-unlisted step=unsigned:7",
        ),
        (
            &ChaseFault::Again { step: 8 },
            "chase-again step=unsigned:8",
        ),
        (&ChaseFault::Pass { step: 9 }, "chase-pass step=unsigned:9"),
        (
            &ChaseFault::Satisfied { step: 10 },
            "chase-satisfied step=unsigned:10",
        ),
        (
            &ChaseFault::Active { rule: 11 },
            "chase-active rule=unsigned:11",
        ),
    ]);
}

/// A host reads why a finite structure was refused.
#[test]
fn a_fault_of_a_finite_structure_reads_with_a_documented_code() {
    use crate::finite::{FiniteFault, Unstructured};

    let name = || "f".into();
    let path = SourcePath::root().field("carriers").index(1);
    let faults = Unstructured::<Stop>::Faults(vec![Diagnostic::new(
        Kind::InvalidInput,
        path,
        FiniteFault::EmptyDomain,
    )]);
    assert_reads(&[
        (
            &FiniteFault::Repeated { name: name() },
            "finite-fault-repeated name=identifier:f",
        ),
        (&FiniteFault::EmptyDomain, "finite-fault-empty-domain"),
        (&FiniteFault::Position, "finite-fault-position"),
        (
            &FiniteFault::Uninterpreted { name: name() },
            "finite-fault-uninterpreted name=identifier:f",
        ),
        (
            &FiniteFault::Element { size: 2, given: 3 },
            "finite-fault-element size=unsigned:2 given=unsigned:3",
        ),
        (
            &FiniteFault::WrongArity {
                accepted: 2,
                given: 3,
            },
            "finite-fault-wrong-arity accepted=unsigned:2 given=unsigned:3",
        ),
        (&FiniteFault::IllSorted, "finite-fault-ill-sorted"),
        (
            &FiniteFault::FreeVariable { name: name() },
            "finite-fault-free-variable name=identifier:f",
        ),
        (
            &FiniteFault::Function { name: name() },
            "finite-fault-function name=identifier:f",
        ),
        (
            &FiniteFault::Definition { name: name() },
            "finite-fault-definition name=identifier:f",
        ),
        (&FiniteFault::CeilingReached, "finite-fault-ceiling-reached"),
        (
            &Unstructured::Stopped(Stop::Cancelled),
            "unstructured-stopped cause=cause:(stop-cancelled)",
        ),
        (
            &faults,
            "unstructured-faults diagnostics=[cause:(diagnostic kind=code:invalid-input \
             path=[code:carriers unsigned:1] bound=absent cause=cause:(finite-fault-empty-domain))]",
        ),
    ]);
}

/// A host reads why a strategy does not show the value of a sentence.
#[test]
fn a_fault_of_a_strategy_reads_with_a_documented_code() {
    use crate::finite::{StrategyFault, Unsettled};

    let (expected, found) = (Digest::of(b"expected"), Digest::of(b"found"));
    let identities = format!("expected={} found={}", bytes(&expected), bytes(&found));
    assert_reads(&[
        (
            &Unsettled::Fault(StrategyFault::Unused { choices: 4 }),
            "unsettled-fault cause=cause:(strategy-fault-unused choices=unsigned:4)",
        ),
        (
            &Unsettled::Stopped(Stop::Cancelled),
            "unsettled-stopped cause=cause:(stop-cancelled)",
        ),
        (
            &StrategyFault::Law {
                expected: 1,
                found: 2,
            },
            "strategy-fault-law expected=unsigned:1 found=unsigned:2",
        ),
        (
            &StrategyFault::Structure { expected, found },
            &format!("strategy-fault-structure {identities}"),
        ),
        (
            &StrategyFault::Sentence { expected, found },
            &format!("strategy-fault-sentence {identities}"),
        ),
        (
            &StrategyFault::NoSentence { position: 1 },
            "strategy-fault-no-sentence position=unsigned:1",
        ),
        (
            &StrategyFault::Unanswered { formula: 1 },
            "strategy-fault-unanswered formula=unsigned:1",
        ),
        (
            &StrategyFault::Choice {
                formula: 1,
                choice: 2,
            },
            "strategy-fault-choice formula=unsigned:1 choice=unsigned:2",
        ),
        (
            &StrategyFault::Refuted { formula: 1 },
            "strategy-fault-refuted formula=unsigned:1",
        ),
    ]);
}
