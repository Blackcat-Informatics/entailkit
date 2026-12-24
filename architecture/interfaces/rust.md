# Rust library contract

The `entailkit` facade provides typed construction and discovery. Compose native evaluators through registered, versioned implementations. Direct Rust users can link only the needed layers. Expose a common request and evidence type across these compositions.

## Interface

```rust
Engine::discover(&self) -> Capabilities
Engine::prepare(&self, draft: &TheoryDraft, selection: &Selection) -> Result<PreparedTheory, Rejection>
Engine::admit(&self, theory: &PreparedTheory, request: &Request) -> Result<AdmittedRequest, Rejection>
PreparedTheory::investigate(&self, request: Investigation) -> Result<Session, Diagnostic>
Session::advance(&mut self, grant: WorkGrant) -> Result<Progress, Diagnostic>
Session::branch(&self, change: AuthorizedChange) -> Result<Session, Diagnostic>
Session::checkpoint(&self) -> Result<Checkpoint, Diagnostic>
Engine::resume(&self, theory: &PreparedTheory, token: Continuation) -> Result<Session, Diagnostic>
Engine::verify(&self, inputs: AdmittedInputs, proof: EvidenceRef) -> Result<Judgment, Diagnostic>
```

`prepare` checks a native typed draft against a contract selection within the host's grant. `admit` binds a request to one prepared theory and refuses a request broader than the grant. Each returns a `Rejection` that carries the diagnostics of its input. One fault of a draft can hide another: a draft above the source ceiling is not read, and nothing is reported after the step ceiling is passed. `discover` reports for each alternative whether a selection that names it is admitted and whether an operation evaluates it.

The signatures from `investigate` on are for design review. Resolve concrete lifetimes by borrowing source views only for synchronous preparation or tying prepared views to an explicit lifetime. Suspended or distributed work requires retained immutable inputs or a revalidated store reference. Clone cheap snapshot handles. Share immutable compiled plans. Advance a session with one writer.

Use `Progress` variants for a page, an evidence event, suspension, completion and cancellation. An unsupported contract is a typed non-evaluation. Keep transport, integrity and engine faults separate from ordinary unresolved answers. Every diagnostic identifies its kind, source path, relevant bound and cause. No host parses text to infer semantics.

Provide explicitly granted source, clock, spill, entropy, transport and transaction capabilities. A library never opens a path, fetches a dependency, creates a process or performs a live action by ambient permission. Supply an independently shareable cancellation token. Release uncommitted leases when a session drops.

Check a direct typed query against its RDF equivalent, concurrent reads of one prepared theory, stale continuation rejection, a cancelled session with retained proof pages and a read failure before finalization. Preserve the workspace's typed errors, Rust documentation, inherited lints and portability gates.

[Architecture index](../README.md)
