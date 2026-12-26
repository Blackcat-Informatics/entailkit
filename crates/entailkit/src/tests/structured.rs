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
use entailkit_kernel::Refusal;
use thin_rust_error::{ErrorValue, ErrorVisitor, StructuredError};

use crate::{
    Bound, Cause, ContractError, Diagnostic, Digest, Fragment, HandleError, Incompatibility, Kind,
    Mismatch, Models, Negation, Rejection, RequestError, SourcePath, Stop, Syntax, TermError,
    TermStore, TheoryError, Unsupported, Unverified,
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
const NESTED: [(&dyn StructuredError, &str); 5] = [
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
];

/// The layers whose fields a constant fixes.
const LAYERS: [(&dyn StructuredError, &str); 10] = [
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
const TERMS: [(&dyn StructuredError, &str); 13] = [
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
    (
        &TheoryError::OutsideFragment(Fragment::VariableHead),
        "theory-outside-fragment fragment=code:variable-head",
    ),
    (&TheoryError::CeilingReached, "theory-ceiling-reached"),
];

/// The contract and request errors whose fields a constant fixes.
const REQUESTS: [(&dyn StructuredError, &str); 9] = [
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
    (&RequestError::CeilingReached, "request-ceiling-reached"),
    (&RequestError::Unaccounted, "request-unaccounted"),
    (&RequestError::Unfunded, "request-unfunded"),
];

/// The stops and the failed checks whose fields a constant fixes.
const CHECKS: [(&dyn StructuredError, &str); 26] = [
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
    assert_reads(&NESTED);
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
    assert_reads(&LAYERS);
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

    let named: [(&dyn StructuredError, &str); 6] = [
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
    ];
    assert_reads(&named);
    assert_reads(&TERMS);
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
    let named: [(&dyn StructuredError, &str); 3] = [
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
    ];
    assert_reads(&named);
    assert_reads(&REQUESTS);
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
    assert_reads(&CHECKS);
}
