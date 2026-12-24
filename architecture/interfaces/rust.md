# Rust library contract

The `entailkit` facade provides typed construction and discovery. Compose native evaluators through registered, versioned implementations. Direct Rust users can link only the needed layers. Expose a common request and evidence type across these compositions.

## Interface

```rust
Engine::discover(&self) -> Capabilities
Engine::prepare(&self, draft: &TheoryDraft, selection: &Selection) -> Result<PreparedTheory, Rejection>
Engine::admit(&self, theory: &PreparedTheory, request: &Request) -> Result<AdmittedRequest, Rejection>
Engine::investigate(&self, theory: &PreparedTheory, request: &Request, cancellation: &Cancellation) -> Report
Engine::verify(&self, theory: &PreparedTheory, request: &Request, evidence: &Evidence) -> Result<Judgment, Unverified>
Engine::resume(&self, theory: &PreparedTheory, request: &Request, continuation: Continuation, cancellation: &Cancellation) -> Report
Session::advance(&mut self, grant: WorkGrant) -> Result<Progress, Diagnostic>
Session::branch(&self, change: AuthorizedChange) -> Result<Session, Diagnostic>
Session::checkpoint(&self) -> Result<Checkpoint, Diagnostic>
rdf::elaborate(draft: &mut TheoryDraft, binding: &Binding, triples: &[Triple]) -> Result<(), Vec<Diagnostic<GraphError>>>
rdf::question(draft: &mut TheoryDraft, binding: &Binding, triple: &Triple) -> Result<QueryRef, Diagnostic<GraphError>>
```

`prepare` checks a native typed draft against a contract selection within the host's grant. `admit` binds a request to one prepared theory and refuses a request broader than the grant. Each returns a `Rejection` that carries the diagnostics of its input. One fault of a draft can hide another: a draft above the source ceiling is not read, and nothing is reported after the step ceiling is passed. `discover` reports for each alternative whether a selection that names it is admitted and whether an operation evaluates it.

`investigate` admits the request and runs one attempt on its question within the step ceiling of the request. It returns a `Report` in every case and never an error: the report states the input, evaluation, completeness, preservation and information axes apart. A proof, a counterproof or a countermodel appears in a report only after the kernel has accepted it. An attempt that reaches its ceiling or reads a cancelled token stops at that step, reports the work it consumed and carries no evidence. A report of an attempt carries the identities of the snapshot, the contract and the question, the budget, the work, the strategy and the engine. A report carries the content identity of each piece of evidence it holds. A search follows the content of the theory and never the order of its declarations. The same declarations stated in two orders give a completed attempt the same axes, the same work and the same evidence identities. An attempt that stops decides nothing in either order, and the work it reports and the bound it observed can differ, because the check of an interpretation reads the declarations in their order. A position or a handle in a report is one of its own theory.

The report of an attempt that ran to its end or stopped carries a `Continuation`: the facts the attempt derived for its question and the work consumed so far. `resume` admits a request and continues from a continuation of the same prepared theory and the same question. A resumed attempt ends with the facts, the answer and the evidence of an attempt that was never interrupted. The work of the attempts it continues counts toward its step ceiling. Each attempt lists every rule and every claim of the theory and reads the rules its question depends on before it continues, and charges that reading. The work an attempt spent after the last whole step it applied is spent again, and the attempt that reports evidence builds and checks it in full. A chain of attempts advances only when the ceiling exceeds the work the continuation records by at least that reading and the next whole step. A request that selects other scopes than the continued attempt maintains the facts. The asserted claims of a scope that left are withdrawn and those of a scope that joined are added. A fact that rested only on a withdrawn claim is removed, and so is a group of facts that rested on each other. The maintained attempt reports the answer and the interpretation of a fresh attempt under the new selection. A proof it kept can differ from the proof a fresh attempt finds, and the kernel checks it against the new selection. A continuation belongs to the prepared theory whose attempt returned it, because its facts name the terms of that preparation. A second preparation of the same theory has the same snapshot and is another prepared theory. A continuation presented with another prepared theory or with another question is invalid input at `continuation`: no attempt runs and the report returns the continuation unchanged. A continuation is a value of one process with no stored form. Holding one proves nothing: a resumed attempt checks every piece of evidence it reports.

`verify` admits the request, then checks the presented evidence against the prepared theory, the question and the selected scopes. It calls no evaluator. It returns a `Judgment` only from the kernel, or an `Unverified` value that holds the diagnostics of the request, the first obligation the evidence fails, or the stop of the check. A check spends steps from the same ceiling as an attempt.

The `rdf` package reads a borrowed RDF 1.2 graph into a draft under the [reading rules](../representation/rdf12.md#reading-a-graph). `elaborate` adds the constants and claims of a graph to a draft that already declares the relations, types, scopes and rules its binding names, and `question` states the query for one triple. Each returns diagnostics that name the triple and the part at fault. The draft is the one a native caller builds, so a theory read from a graph and a native statement of the same declarations have one snapshot identity, and a completed attempt on a question returns the same axes, the same work and the same evidence identities in both. A failed reading of a triple or of a question adds nothing to the draft unless the draft is full. The facade does not depend on the `rdf` package, and a native caller links no RDF code.

The signatures from `advance` to `checkpoint` are for design review. Resolve concrete lifetimes by borrowing source views only for synchronous preparation or tying prepared views to an explicit lifetime. Suspended or distributed work requires retained immutable inputs or a revalidated store reference. Clone cheap snapshot handles. Share immutable compiled plans. Advance a session with one writer.

Use `Progress` variants for a page, an evidence event, suspension, completion and cancellation. An unsupported contract is a typed non-evaluation. Keep transport, integrity and engine faults separate from ordinary unresolved answers. Every diagnostic identifies its kind, source path, relevant bound and cause. No host parses text to infer semantics.

Provide explicitly granted source, clock, spill, entropy, transport and transaction capabilities. A library never opens a path, fetches a dependency, creates a process or performs a live action by ambient permission. Supply an independently shareable cancellation token. Release uncommitted leases when a session drops.

Check a direct typed query against its RDF equivalent, concurrent reads of one prepared theory, stale continuation rejection, a cancelled session with retained proof pages and a read failure before finalization. Preserve the workspace's typed errors, Rust documentation, inherited lints and portability gates.

[Architecture index](../README.md)
