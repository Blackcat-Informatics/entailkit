# Structured errors

A host that handles a failure reads its code and its fields, never its text. The libraries implement `StructuredError` of the first-party `thin-rust-error` package for their public errors. For `Unprepared<S>` the account's stop type `S` must also implement the trait. A visitor receives one stable code for the variant and then each field as a typed value, with a nested error as a borrowed cause. Reading allocates nothing and renders no message. The `Display` output of each error is for people and carries no contract.

## Rules

- A **code** is a nonempty kebab-case name that identifies one variant and one list of fields. The name of the type family opens it, as in `mismatch-claim`. A code is never reused for another meaning. A new variant takes a new code, and a change of meaning takes a new code.
- A visitor reads the fields in the order the table gives. Each field occurs once, and an optional field that holds nothing is `absent` and is never left out.
- A field keeps its kind. The libraries use `unsigned`, `signed`, `code`, `identifier`, `bytes`, `cause`, `record` and `absent`, and a list of values.
  - A `code` is a name that the libraries choose, such as a ceiling, a facet or a kind. The values of each `code` field are fixed and listed in the tables, except two. The `id` of a `descriptor` is the stable identifier of a registered alternative, and `Engine::discover` returns each one. A code in the `path` of a `diagnostic` names a field of the input.
  - An `identifier` is a name that the caller supplied, such as a symbol, a variable or a scope. Inspection neither parses nor normalizes it.
  - A `bytes` field holds the 32 bytes of a content digest.
  - Follow `cause` through the layers of one failure. The codes `rejection`, `unread-faults`, `unprepared-faults` and `unstructured-faults` hold their errors in the list `diagnostics`. Each entry is a `diagnostic` with its own `cause`. A `record` holds a nested value such as a bound or a descriptor.
- A generation number names one arena within one process. A host compares two for equality and never stores one.
- A visit reads the error in place. It leaves the error unchanged, and a host can skip a nested value, stop or fail without a second visit.
- Only `TermError` returns a nested error from `source`, the `HandleError` of `term-handle`. A host that wants the structure reads the `cause` field and does not rely on `source`.
- A host names `thin-rust-error` itself. The libraries re-export nothing of it.
- A test reads the code and the fields of every variant through a visitor, so a change of this schema fails a test.

## Values that nest

| Code | Value | Fields |
|---|---|---|
| `generation` | The identity of one arena | `value` unsigned |
| `handle` | A position in one arena | `index` unsigned, `generation` record `generation` |
| `bound` | A named ceiling and the value that met it | `name` code, one of `steps`, `source_units`, `expanded_occurrences`, `order`, `joins`, `facts`, `term_bytes`, `proof_bytes`, `memory`, `limit` unsigned, `observed` unsigned |
| `descriptor` | The record of one registered alternative | `facet` code, one of `syntax`, `models`, `consequence`, `truth`, `negation`, `equality`, `context`, `evolution`, `grading`, `change`, `structure`, `assurance`, `id` code, `admission` code and `evaluation` code, each one of `available`, `limited`, `planned` |
| `unsupported-operand` | An argument of an atom that is an application or a function | `atom` record `handle`, `position` unsigned |
| `unsupported-variable` | A variable that no body literal binds | `rule` unsigned, `variable` unsigned |
| `unsupported-existential` | A rule with an existential variable | `rule` unsigned |
| `unsupported-uncertified` | A rule for which no implemented criterion proves termination | `rule` unsigned |
| `continuation` | The public identities and work of a continuation | `snapshot` bytes, `question` bytes, `steps` unsigned |

A continuation record identifies the snapshot and question and reports the work spent. Keep the returned Rust value to resume. Its private evaluator state stays in the process.

## Diagnostics and layers

| Code | Error | Fields |
|---|---|---|
| `diagnostic` | `Diagnostic` | `kind` code, one of `invalid-input`, `unsupported`, `refused`, `limit-exceeded`, `path` list, outermost step first, each entry a `code` for a named field or an `unsigned` position in an ordered list, `bound` record `bound` or `absent`, `cause` cause |
| `rejection` | `Rejection` | `diagnostics` list of causes, each a `diagnostic`, in the order the checks found them |
| `unprepared-faults` | `Unprepared::Faults` | `diagnostics` list of causes, each a `diagnostic` with a `theory-*` cause, in admission order |
| `unprepared-stopped` | `Unprepared::Stopped` | `cause` cause supplied by the account, such as `bound` or `stop-*` |
| `cause-theory` | `Cause::Theory` | `cause` cause `theory-*` |
| `cause-contract` | `Cause::Contract` | `cause` cause `contract-*` |
| `cause-request` | `Cause::Request` | `cause` cause `request-*` |
| `cause-graph` | `Cause::Graph` | `cause` cause `graph-fault-*` |
| `denial-stopped` | `Denial::Stopped` | `cause` cause `stop-*` |
| `denial-rejected` | `Denial::Rejected` | `cause` cause `rejection` |
| `refused` | `Refused` | `cause` cause `denial-*`, `continuation` record `continuation` or `absent` |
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
| `handle-foreign-generation` | `HandleError::ForeignGeneration` | `expected` record `generation`, `found` record `generation` |
| `handle-out-of-range` | `HandleError::OutOfRange` | `index` unsigned, `length` unsigned |
| `handle-full` | `HandleError::Full` | none |
| `term-handle` | `TermError::Handle` | `cause` cause `handle-*` |
| `term-order-exceeded` | `TermError::OrderExceeded` | `order` unsigned, `limit` unsigned |
| `term-conflicting-symbol` | `TermError::ConflictingSymbol` | `name` identifier |
| `term-ill-sorted` | `TermError::IllSorted` | `position` unsigned, `expected` record `handle`, `found` record `handle` |
| `term-too-many-arguments` | `TermError::TooManyArguments` | `accepted` unsigned, `given` unsigned |
| `term-open` | `TermError::OpenTerm` | `variable` identifier |
| `term-repeated-binder` | `TermError::RepeatedBinder` | `variable` identifier |
| `theory-handle` | `TheoryError::Handle` | `cause` cause `handle-*` |
| `theory-order-exceeded` | `TheoryError::OrderExceeded` | `order` unsigned, `limit` unsigned |
| `theory-conflicting-symbol` | `TheoryError::ConflictingSymbol` | `name` identifier |
| `theory-ill-sorted` | `TheoryError::IllSorted` | none |
| `theory-wrong-arity` | `TheoryError::WrongArity` | `accepted` unsigned, `given` unsigned |
| `theory-not-proposition` | `TheoryError::NotProposition` | none |
| `theory-free-variable` | `TheoryError::FreeVariable` | `name` identifier |
| `theory-repeated-variable` | `TheoryError::RepeatedVariable` | `name` identifier |
| `theory-negation-not-selected` | `TheoryError::NegationNotSelected` | none |
| `theory-disjunctive-head` | `TheoryError::DisjunctiveHead` | none |
| `theory-empty-head` | `TheoryError::EmptyHead` | none |
| `theory-negation-as-failure` | `TheoryError::NegationAsFailure` | none |
| `theory-unbound-head-variable` | `TheoryError::UnboundHeadVariable` | `name` identifier |
| `theory-existential-in-body` | `TheoryError::ExistentialInBody` | `name` identifier |
| `theory-existential-not-in-head` | `TheoryError::ExistentialNotInHead` | `name` identifier |
| `theory-forbidden-head` | `TheoryError::ForbiddenHead` | `relation` identifier |
| `theory-construction` | `TheoryError::Construction` | `constructor` identifier, `fault` code `constructor`, `place`, `nested`, `part`, `recursive` or `unbounded`, and with the `construction-exercise` feature also `name`, `renamed` or `circular`, `position` unsigned or `absent` |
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
| `request-chased-selection` | `RequestError::ChasedSelection` | none |
| `request-other-profile` | `RequestError::OtherProfile` | none |
| `request-other-graph` | `RequestError::OtherGraph` | none |
| `request-unknown-scope` | `RequestError::UnknownScope` | `scope` identifier |
| `request-scope-not-selected` | `RequestError::ScopeNotSelected` | `scope` identifier |
| `request-contract-mismatch` | `RequestError::ContractMismatch` | `prepared` bytes, `requested` bytes |
| `request-ceiling-reached` | `RequestError::CeilingReached` | none |
| `request-stale-snapshot` | `RequestError::StaleSnapshot` | `expected` bytes, `found` bytes |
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
| `graph-fault-subject` | `GraphFault::Subject` | none |
| `graph-fault-ill-typed` | `GraphFault::IllTyped` | `datatype` identifier, the IRI of the declared datatype |
| `datatype-ill-typed` | `entailkit_theories::Unread::IllTyped` | none |
| `datatype-restricted` | `entailkit_theories::Unread::Restricted` | none |
| `graph-fault-full` | `GraphFault::Full` | `cause` cause `handle-*` |
| `unread-stopped` | `Unread::Stopped` | `cause` cause `stop-*` |
| `unread-faults` | `Unread::Faults` | `diagnostics` list of causes, each a `diagnostic` with a `graph-fault-*` cause, in graph order |
| `finite-fault-repeated` | `FiniteFault::Repeated` | `name` identifier |
| `finite-fault-empty-domain` | `FiniteFault::EmptyDomain` | none |
| `finite-fault-position` | `FiniteFault::Position` | none |
| `finite-fault-uninterpreted` | `FiniteFault::Uninterpreted` | `name` identifier |
| `finite-fault-element` | `FiniteFault::Element` | `size` unsigned, `given` unsigned |
| `finite-fault-wrong-arity` | `FiniteFault::WrongArity` | `accepted` unsigned, `given` unsigned |
| `finite-fault-ill-sorted` | `FiniteFault::IllSorted` | none |
| `finite-fault-free-variable` | `FiniteFault::FreeVariable` | `name` identifier |
| `finite-fault-function` | `FiniteFault::Function` | `name` identifier |
| `finite-fault-definition` | `FiniteFault::Definition` | `name` identifier |
| `finite-fault-ceiling-reached` | `FiniteFault::CeilingReached` | none |
| `unstructured-stopped` | `Unstructured::Stopped` | `cause` cause supplied by the account, such as `stop-*` |
| `unstructured-faults` | `Unstructured::Faults` | `diagnostics` list of causes, each a `diagnostic` with a `finite-fault-*` cause, in the order of the checks |
| `underflow` | `Underflow` | `row` list of records `handle`, the terms of the row in order, `held` unsigned, `weight` signed |

## Checking and stopping

| Code | Variant | Fields |
|---|---|---|
| `stop-budget-exhausted` | `Stop::BudgetExhausted` | `bound` record `bound` |
| `stop-cancelled` | `Stop::Cancelled` | none |
| `unsettled-fault` | `Unsettled::Fault` | `cause` cause `strategy-fault-*` |
| `unsettled-stopped` | `Unsettled::Stopped` | `cause` cause `stop-*` |
| `strategy-fault-law` | `StrategyFault::Law` | `expected` unsigned, `found` unsigned |
| `strategy-fault-structure` | `StrategyFault::Structure` | `expected` bytes, `found` bytes |
| `strategy-fault-sentence` | `StrategyFault::Sentence` | `expected` bytes, `found` bytes |
| `strategy-fault-no-sentence` | `StrategyFault::NoSentence` | `position` unsigned |
| `strategy-fault-unanswered` | `StrategyFault::Unanswered` | `formula` unsigned |
| `strategy-fault-choice` | `StrategyFault::Choice` | `formula` unsigned, `choice` unsigned |
| `strategy-fault-refuted` | `StrategyFault::Refuted` | `formula` unsigned |
| `strategy-fault-unused` | `StrategyFault::Unused` | `choices` unsigned |
| `mismatch-snapshot` | `Mismatch::Snapshot` | `expected` bytes, `found` bytes |
| `mismatch-foreign` | `Mismatch::Foreign` | none |
| `mismatch-length` | `Mismatch::Length` | none |
| `mismatch-question` | `Mismatch::Question` | none |
| `mismatch-unsupported` | `Mismatch::Unsupported` | `part` record `unsupported-*` |
| `mismatch-empty` | `Mismatch::Empty` | none |
| `mismatch-claim` | `Mismatch::Claim` | `step` unsigned |
| `mismatch-quoted` | `Mismatch::Quoted` | `step` unsigned |
| `mismatch-scope` | `Mismatch::Scope` | `step` unsigned |
| `mismatch-rule` | `Mismatch::Rule` | `step` unsigned |
| `mismatch-substitution` | `Mismatch::Substitution` | `step` unsigned, `expected` unsigned, `found` unsigned |
| `mismatch-sort` | `Mismatch::Sort` | `step` unsigned, `variable` unsigned |
| `mismatch-open` | `Mismatch::Open` | `step` unsigned, `variable` unsigned |
| `mismatch-value` | `Mismatch::Value` | `step` unsigned, `variable` unsigned |
| `mismatch-ports` | `Mismatch::Ports` | `step` unsigned, `expected` unsigned, `found` unsigned |
| `mismatch-order` | `Mismatch::Order` | `step` unsigned, `port` unsigned |
| `mismatch-premise` | `Mismatch::Premise` | `step` unsigned, `port` unsigned |
| `mismatch-conclusion` | `Mismatch::Conclusion` | none |
| `mismatch-identity` | `Mismatch::Identity` | `step` unsigned |
| `mismatch-levels` | `Mismatch::Levels` | `expected` unsigned, `found` unsigned |
| `mismatch-base` | `Mismatch::Base` | `claim` unsigned |
| `mismatch-level` | `Mismatch::Level` | `rule` unsigned |
| `mismatch-lower` | `Mismatch::Lower` | `height` unsigned |
| `mismatch-table` | `Mismatch::Table` | `table` unsigned |
| `mismatch-row` | `Mismatch::Row` | `table` unsigned, `row` unsigned, `expected` unsigned, `found` unsigned |
| `mismatch-entry` | `Mismatch::Entry` | `table` unsigned, `row` unsigned, `operand` unsigned |
| `mismatch-asserted` | `Mismatch::Asserted` | `claim` unsigned |
| `mismatch-slice` | `Mismatch::Slice` | `rule` unsigned, `literal` unsigned |
| `mismatch-law` | `Mismatch::Law` | `rule` unsigned |
| `mismatch-holds` | `Mismatch::Holds` | none |
| `mismatch-uncovered` | `Mismatch::Uncovered` | none |
| `mismatch-repeated` | `Mismatch::Repeated` | `table` unsigned, `row` unsigned |
| `mismatch-unfounded` | `Mismatch::Unfounded` | `table` unsigned, `row` unsigned |
| `mismatch-termination` | `Mismatch::Termination` | `cause` cause `uncertain-*` |
| `mismatch-chase` | `Mismatch::Chase` | `cause` cause `chase-*` |

## Checking a termination certificate

| Code | Variant | Fields |
|---|---|---|
| `uncertain-law` | `Uncertain::Law` | `expected` unsigned, `found` unsigned |
| `uncertain-program` | `Uncertain::Program` | `expected` bytes, `found` bytes |
| `uncertain-schedule` | `Uncertain::Schedule` | none |
| `uncertain-source` | `Uncertain::Source` | `expected` bytes, `found` bytes |
| `uncertain-position` | `Uncertain::Position` | `entry` unsigned |
| `uncertain-unranked` | `Uncertain::Unranked` | `rule` unsigned |
| `uncertain-order` | `Uncertain::Order` | `rule` unsigned |
| `uncertain-flow` | `Uncertain::Flow` | `written` unsigned, `read` unsigned |
| `uncertain-unreached` | `Uncertain::Unreached` | `rule` unsigned, `variable` unsigned |
| `uncertain-reach` | `Uncertain::Reach` | `entry` unsigned |
| `uncertain-escape` | `Uncertain::Escape` | `entry` unsigned, `rule` unsigned |
| `uncertain-precedence` | `Uncertain::Precedence` | `entry` unsigned, `rule` unsigned |
| `uncertain-block` | `Uncertain::Block` | `entry` unsigned |
| `uncertain-replay` | `Uncertain::Replay` | `entry` unsigned, `step` unsigned |
| `uncertain-open` | `Uncertain::Open` | `entry` unsigned |
| `uncertain-row` | `Uncertain::Row` | `table` unsigned, `row` unsigned |

## Checking a chase

| Code | Variant | Fields |
|---|---|---|
| `chase-question` | `ChaseFault::Question` | `expected` bytes or `absent`, `found` bytes or `absent` |
| `chase-witness` | `ChaseFault::Witness` | `witness` unsigned |
| `chase-twin` | `ChaseFault::Twin` | `witness` unsigned |
| `chase-orphan` | `ChaseFault::Orphan` | `witness` unsigned |
| `chase-kind` | `ChaseFault::Kind` | `step` unsigned |
| `chase-created` | `ChaseFault::Created` | `step` unsigned |
| `chase-atom` | `ChaseFault::Atom` | `step` unsigned |
| `chase-unlisted` | `ChaseFault::Unlisted` | `step` unsigned |
| `chase-again` | `ChaseFault::Again` | `step` unsigned |
| `chase-pass` | `ChaseFault::Pass` | `step` unsigned |
| `chase-satisfied` | `ChaseFault::Satisfied` | `step` unsigned |
| `chase-active` | `ChaseFault::Active` | `rule` unsigned |
| `chase-part` | `ChaseFault::Part` | `quoted` unsigned |
| `chase-same` | `ChaseFault::Same` | `quoted` unsigned |
| `chase-unbuilt` | `ChaseFault::Unbuilt` | `quoted` unsigned |
| `chase-unnamed` | `ChaseFault::Unnamed` | `step` unsigned |

## Dependency

`thin-rust-error` is a first-party foundation package of `thin-rust`, from crates.io. Every library is `no_std`, so the workspace states it without default features and no library enables a feature of it. The [goals](../../GOALS.md#minimal-third-party-crates-and-dependencies) and the [dependency graph](../dependency-graph.md#foundation-packages) state the rule for such a package.

[Architecture index](../README.md)
