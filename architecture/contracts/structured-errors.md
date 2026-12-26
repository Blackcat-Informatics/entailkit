# Structured errors

A host that handles a failure reads its code and its fields, never its text. Every public error type of the libraries implements `StructuredError` of the first-party `thin-rust-error` package. A visitor receives one stable code for the variant and then each field as a typed value, with a nested error as a borrowed cause. Reading allocates nothing and renders no message. The `Display` output of each error is for people and carries no contract.

## Rules

- A **code** is a nonempty kebab-case name that identifies one variant and one list of fields. The name of the type family opens it, as in `mismatch-claim`. A code is never reused for another meaning. A new variant takes a new code, and a change of meaning takes a new code.
- A visitor reads the fields in the order the table gives. Each field occurs once, and an optional field that holds nothing is `absent` and is never left out.
- A field has one kind for good. The kinds the libraries use are `unsigned`, `signed`, `code`, `identifier`, `bytes`, `cause`, `record` and `absent`, and a list of values.
  - A `code` is a name that the libraries choose, such as a ceiling, a facet or a kind. The values of each `code` field are fixed and listed in the tables, except two. The `id` of a `descriptor` is the stable identifier of a registered alternative, and `Engine::discover` returns each one. A code in the `path` of a `diagnostic` names a field of the input.
  - An `identifier` is a name that the caller supplied, such as a symbol, a variable or a scope. Inspection neither parses nor normalizes it.
  - `bytes` is a content identity: the 32 bytes of a digest.
  - A `cause` is a nested error, and its field is named `cause`, except in `rejection`, which holds its errors in the list `diagnostics`, each a `diagnostic` with its own `cause`. A host follows `cause` through the layers of one failure and reads `diagnostics` where it meets a `rejection`. A `record` is a nested value that is no error.
- A generation number names one arena within one process. A host compares two for equality and never stores one.
- A visit reads the error in place. It leaves the error unchanged, and a host can skip a nested value, stop or fail without a second visit.
- Only `TermError` returns a nested error from `source`: the `HandleError` of `term-handle`. A host that wants the structure reads the `cause` field and does not rely on `source`.
- A host names `thin-rust-error` itself. The libraries re-export nothing of it.
- A test reads the code and the fields of every variant through a visitor, so a change of this schema fails a test.

## Values that nest

| Code | Value | Fields |
|---|---|---|
| `generation` | The identity of one arena | `value` unsigned |
| `handle` | A position in one arena | `index` unsigned; `generation` record `generation` |
| `bound` | A named ceiling and the value that met it | `name` code, one of `steps`, `source_units`, `expanded_occurrences`, `order`; `limit` unsigned; `observed` unsigned |
| `descriptor` | The record of one registered alternative | `facet` code, one of `syntax`, `models`, `consequence`, `truth`, `negation`, `equality`, `context`, `evolution`, `grading`, `change`, `structure`, `assurance`; `id` code; `admission` code and `evaluation` code, each one of `available`, `limited`, `planned` |
| `unsupported-operand` | An argument of an atom that is an application or a function | `atom` record `handle`; `position` unsigned |
| `unsupported-variable` | A variable that no body literal binds | `rule` unsigned; `variable` unsigned |

## Diagnostics and layers

| Code | Error | Fields |
|---|---|---|
| `diagnostic` | `Diagnostic` | `kind` code, one of `invalid-input`, `unsupported`, `refused`, `limit-exceeded`; `path` list, outermost step first, each entry a `code` for a named field or an `unsigned` position in an ordered list; `bound` record `bound` or `absent`; `cause` cause |
| `rejection` | `Rejection` | `diagnostics` list of causes, each a `diagnostic`, in the order the checks found them |
| `cause-theory` | `Cause::Theory` | `cause` cause `theory-*` |
| `cause-contract` | `Cause::Contract` | `cause` cause `contract-*` |
| `cause-request` | `Cause::Request` | `cause` cause `request-*` |
| `unverified-input` | `Unverified::Input` | `cause` cause `rejection` |
| `unverified-mismatch` | `Unverified::Mismatch` | `cause` cause `mismatch-*` |
| `unverified-stopped` | `Unverified::Stopped` | `cause` cause `stop-*` |
| `refusal-mismatch` | `Refusal::Mismatch` | `cause` cause `mismatch-*` |
| `refusal-stopped` | `Refusal::Stopped` | `cause` cause `stop-*` |
| `halt-stopped` | `Halt::Stopped` | `cause` cause `stop-*` |
| `halt-unsupported` | `Halt::Unsupported` | `part` record `unsupported-*` |
| `halt-failed` | `Halt::Failed` | `cause` cause `mismatch-*` |

## Handles, terms and theories

| Code | Variant | Fields |
|---|---|---|
| `handle-foreign-generation` | `HandleError::ForeignGeneration` | `expected` record `generation`; `found` record `generation` |
| `handle-out-of-range` | `HandleError::OutOfRange` | `index` unsigned; `length` unsigned |
| `handle-full` | `HandleError::Full` | none |
| `term-handle` | `TermError::Handle` | `cause` cause `handle-*` |
| `term-order-exceeded` | `TermError::OrderExceeded` | `order` unsigned; `limit` unsigned |
| `term-conflicting-symbol` | `TermError::ConflictingSymbol` | `name` identifier |
| `term-ill-sorted` | `TermError::IllSorted` | `position` unsigned; `expected` record `handle`; `found` record `handle` |
| `term-too-many-arguments` | `TermError::TooManyArguments` | `accepted` unsigned; `given` unsigned |
| `term-open` | `TermError::OpenTerm` | `variable` identifier |
| `term-repeated-binder` | `TermError::RepeatedBinder` | `variable` identifier |
| `theory-handle` | `TheoryError::Handle` | `cause` cause `handle-*` |
| `theory-order-exceeded` | `TheoryError::OrderExceeded` | `order` unsigned; `limit` unsigned |
| `theory-conflicting-symbol` | `TheoryError::ConflictingSymbol` | `name` identifier |
| `theory-ill-sorted` | `TheoryError::IllSorted` | none |
| `theory-wrong-arity` | `TheoryError::WrongArity` | `accepted` unsigned; `given` unsigned |
| `theory-not-proposition` | `TheoryError::NotProposition` | none |
| `theory-free-variable` | `TheoryError::FreeVariable` | `name` identifier |
| `theory-repeated-variable` | `TheoryError::RepeatedVariable` | `name` identifier |
| `theory-negation-not-selected` | `TheoryError::NegationNotSelected` | none |
| `theory-outside-fragment` | `TheoryError::OutsideFragment` | `fragment` code `variable-head` |
| `theory-ceiling-reached` | `TheoryError::CeilingReached` | none |

## Contracts and requests

| Code | Variant | Fields |
|---|---|---|
| `contract-incompatible` | `ContractError::Incompatible` | `incompatibility` code `failure-without-closure` |
| `contract-unavailable` | `ContractError::Unavailable` | `descriptor` record `descriptor` |
| `contract-broader-than-grant` | `ContractError::BroaderThanGrant` | none |
| `contract-scope-not-granted` | `ContractError::ScopeNotGranted` | `scope` identifier |
| `contract-value-constraint` | `ContractError::ValueConstraint` | none |
| `request-question` | `RequestError::Question` | `cause` cause `handle-*` |
| `request-continuation` | `RequestError::Continuation` | none |
| `request-unknown-scope` | `RequestError::UnknownScope` | `scope` identifier |
| `request-scope-not-selected` | `RequestError::ScopeNotSelected` | `scope` identifier |
| `request-contract-mismatch` | `RequestError::ContractMismatch` | `prepared` bytes; `requested` bytes |
| `request-ceiling-reached` | `RequestError::CeilingReached` | none |
| `request-stale-snapshot` | `RequestError::StaleSnapshot` | `expected` bytes; `found` bytes |
| `request-unaccounted` | `RequestError::Unaccounted` | none |
| `request-outside-investigation` | `RequestError::OutsideInvestigation` | `scope` identifier |
| `request-unfunded` | `RequestError::Unfunded` | none |

## Graphs and relations

| Code | Variant | Fields |
|---|---|---|
| `graph-unbound` | `GraphError::Unbound` | none |
| `graph-ambiguous` | `GraphError::Ambiguous` | none |
| `graph-term` | `GraphError::Term` | none |
| `graph-not-triple-term` | `GraphError::NotTripleTerm` | none |
| `graph-unbound-scope` | `GraphError::UnboundScope` | none |
| `graph-ambiguous-scope` | `GraphError::AmbiguousScope` | none |
| `graph-not-reifier` | `GraphError::NotReifier` | none |
| `graph-draft` | `GraphError::Draft` | `cause` cause `handle-*` |
| `underflow` | `Underflow` | `row` list of records `handle`, the terms of the row in order; `held` unsigned; `weight` signed |

## Checking and stopping

| Code | Variant | Fields |
|---|---|---|
| `stop-budget-exhausted` | `Stop::BudgetExhausted` | `bound` record `bound` |
| `stop-cancelled` | `Stop::Cancelled` | none |
| `mismatch-snapshot` | `Mismatch::Snapshot` | `expected` bytes; `found` bytes |
| `mismatch-foreign` | `Mismatch::Foreign` | none |
| `mismatch-length` | `Mismatch::Length` | none |
| `mismatch-question` | `Mismatch::Question` | none |
| `mismatch-unsupported` | `Mismatch::Unsupported` | `part` record `unsupported-*` |
| `mismatch-empty` | `Mismatch::Empty` | none |
| `mismatch-claim` | `Mismatch::Claim` | `step` unsigned |
| `mismatch-quoted` | `Mismatch::Quoted` | `step` unsigned |
| `mismatch-scope` | `Mismatch::Scope` | `step` unsigned |
| `mismatch-rule` | `Mismatch::Rule` | `step` unsigned |
| `mismatch-substitution` | `Mismatch::Substitution` | `step` unsigned; `expected` unsigned; `found` unsigned |
| `mismatch-sort` | `Mismatch::Sort` | `step` unsigned; `variable` unsigned |
| `mismatch-open` | `Mismatch::Open` | `step` unsigned; `variable` unsigned |
| `mismatch-value` | `Mismatch::Value` | `step` unsigned; `variable` unsigned |
| `mismatch-ports` | `Mismatch::Ports` | `step` unsigned; `expected` unsigned; `found` unsigned |
| `mismatch-order` | `Mismatch::Order` | `step` unsigned; `port` unsigned |
| `mismatch-premise` | `Mismatch::Premise` | `step` unsigned; `port` unsigned |
| `mismatch-conclusion` | `Mismatch::Conclusion` | none |
| `mismatch-table` | `Mismatch::Table` | `table` unsigned |
| `mismatch-row` | `Mismatch::Row` | `table` unsigned; `row` unsigned; `expected` unsigned; `found` unsigned |
| `mismatch-entry` | `Mismatch::Entry` | `table` unsigned; `row` unsigned; `operand` unsigned |
| `mismatch-asserted` | `Mismatch::Asserted` | `claim` unsigned |
| `mismatch-slice` | `Mismatch::Slice` | `rule` unsigned; `literal` unsigned |
| `mismatch-law` | `Mismatch::Law` | `rule` unsigned |
| `mismatch-holds` | `Mismatch::Holds` | none |

## Dependency

`thin-rust-error` is a first-party foundation package of `thin-rust`, from crates.io. Every library is `no_std`, so the workspace states it without default features and no library enables a feature of it. The [goals](../../GOALS.md#minimal-third-party-crates-and-dependencies) and the [dependency graph](../dependency-graph.md#foundation-packages) state the rule for such a package.

[Architecture index](../README.md)
