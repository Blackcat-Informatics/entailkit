<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit goals

Every design decision, dependency and line of code in this repository
serves these goals. When two goals pull apart, the
[architecture book](architecture/README.md) records the decision and its
reason.

## Purpose

Build toward a neurosymbolic engine that can check, challenge and guide a
language model's reasoning as it happens. Serve existing models without
training, fine-tuning or adapting them. Preserve the ordinary entailment
workload of PurRDF and the distinct accounts of truth required by GMEOW.

Test whether those accounts open up better methods across logics, and
whether exchanging checked results beats using fewer logics at the same
total budget. The [research programme](architecture/research/research-programme.md)
defines the comparisons. A wider choice of logics alone establishes neither
claim.

## The project is

### Greenfield first

Build the best engine that current research and engineering allow. Study
the limits of earlier Datalog, Prolog, description logic and higher-order
systems, and of the evaluators this project replaces. Learn from those
limits and do not inherit them. No design is chosen because an earlier
system did it that way.

- Choose each algorithm by [measurement against the alternatives](architecture/research/experimental-admission.md).
- Design for fourth-order logic under both standard and Henkin semantics
  from the first data structure. Datalog and Prolog are fragments of the
  engine and never a separate engine beside it.
- Do not weaken a contract to match what a donor implementation could do.

### Rust first, host surfaces

All engine behavior is high-quality Rust. People work in Rust here. The
outside world reaches the engine through thin surfaces for JavaScript and
WebAssembly, Python and C, and through the agent tools.

- A host surface calls the Rust engine. It never reimplements semantics,
  and every host exposes the same capabilities and results.
- Production reasoning runs no external solver and no code in another
  language. Independent tools appear only in release certification.

### Subsume, extend, enhance

When a component in use is substandard or holds the engine back, take
over its function, extend it without restraint and then improve it well
beyond the original.

- EntailKit subsumes Datalog, existential rules, Prolog resolution, RDF
  entailment, and SHACL and ShEx evaluation as fragments of one engine.
- It takes over the Datalog, entailment, rule and validation evaluators of
  PurRDF and the reasoning runtime of GMEOW, and leaves one execution
  owner for each capability.
- A subsumed capability keeps every obligation its consumers relied on and
  then exceeds it with checked proofs, alternatives and bounded partial
  results.

### Minimal third-party crates and dependencies

Keep the dependency profile as close to zero as the goals allow. Every
third-party crate is code this project does not control, must audit and
must compile on every target.

- Every outside crate needs approval by name, including transitive
  dependencies of shipped packages, tests, benchmarks and tools. An
  outside crate belongs to none of EntailKit, thin-rust, PurRDF, GMEOW
  Ontology or Isotrip. Request approval in the pull request by stating
  the need and the alternatives. The [dependency check](tools/check.py)
  lists approved names.
- The `entailkit` library takes no third-party package. Beside the
  packages of this workspace it may take first-party foundation packages
  of `thin-rust`, from crates.io. The build admits each one by name and
  refuses every other package and every Git source. A package gains a
  dependency only when the pull request states the need, the
  alternatives and the cost of writing the function here.
- Prefer, in order, the Rust core and allocation libraries and code in
  this workspace. Reach for an ecosystem crate last.
- The engine stands below PurRDF, Isotrip and GMEOW and takes no crate of
  theirs. A function it needs from them is written here.
- Subsume a small or substandard dependency instead of keeping it.
- A dependency must compile for `wasm32-unknown-unknown` and bring no
  second version of any crate. The build denies duplicate versions and
  unknown sources.
- State each version once, in `[workspace.dependencies]`.
- Tools that only check the repository are not dependencies of any
  shipped package.

### Low optionality and hard failures in the build

The build fails fast and early. This goal governs the build, packaging
and required tooling. It does not govern the logic a caller selects at
run time.

- No optional component, conditional import or optional package decides
  whether a capability exists. Assume and enforce maximum utility
  everywhere.
- A missing requirement or a broken invariant stops the build or the
  operation with an actionable message. No error is swallowed and no
  fallback hides a failure.
- Semantic choices such as the logic, the envelopes and the granted host
  capabilities are explicit run-time selections. An unsupported selection
  is a typed refusal and never a silent substitute.

### RDF 1.2 only

Wherever the engine reads, writes or reasons over RDF, it uses RDF 1.2
and nothing earlier.

- Triple terms, reifiers and annotations are first-class in every layer
  that touches RDF. There is no RDF 1.1 mode and no quad shortcut.
- RDF 1.2 is the reference inspectable representation of a theory and its
  results. Native typed input carries the same semantics without a graph
  round trip.

## The three maximums

### Maximal utility

Always err on the side of the more useful result. An investigation
returns what it could establish within its bounds: checked consequences,
competing interpretations, the gap that remains and the next permitted
action. An incomplete answer is labelled and still delivered. Every
result carries the evidence needed to challenge it.

### Maximal performance

Find the optimal Rust solution to each problem and use the advanced
features of the language to reach it. Measure every claim of speed.
Optimize verified work per unit of resource. No optimization changes the
meaning of a result or removes a check.

### Maximal portability

The same engine and the same results are available on every target:
natively, in the browser and behind every host surface. Native 64-bit
hosts set the design point for performance and capacity, and no target's
limits bound another. Every library compiles for
`wasm32-unknown-unknown` and takes files, clocks, entropy and transport
only as capabilities the host grants.

Unsafe code is confined to audited primitive packages. Every other
package forbids it. An audited primitive has a safe definition of the
same function, which decides the result, is the WebAssembly path and is
the oracle the primitive is tested against. A host grants audited
primitives as it grants any capability, and proof checking never links
one. The
[audited primitive contract](architecture/execution/audited-primitives.md)
governs.
