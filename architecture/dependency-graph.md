# Crate layout and allowed dependency directions

Read each row as a proposed package under `crates/`. Prefix short names with `entailkit-` except the public `entailkit` library. [The machine-readable graph](packages.json) names every internal edge, goal, exclusion, first delivery and distinguishing test. Use it for cycle checks and review changes to the intended architecture before introducing a dependency. A stage identifies the first work on a component. The settled facade gains edges as their consumers arrive.

| Crate | Direct internal dependencies | Goal | Exclusion |
|---|---|---|---|
| `core` | None | Typed IDs, errors, provenance references and deterministic framing | No solver state or host services |
| `terms` | core | Interned sorted terms, scoped variables, substitution and sharing | No graph parser or vocabulary policy |
| `contract` | core | Facet selections, envelopes, compatibility and capability registry | No execution chosen by declarations |
| `ir` | core, terms, contract | Typed formula, expression, program and mapping graphs | No physical planning |
| `evidence` | core, terms, ir | Obligations, proof occurrences, witnesses and results | Cannot certify its own output |
| `kernel` | core, terms, ir, evidence | Independent small rule checkers and verified judgment constructors | No search, ranking, models as services or I/O |
| `session` | core, evidence | Immutable generations, governed work, cancellation and replay | No global mutable cache |
| `relations` | core, terms, session | Dense columns, joins, annotations and signed deltas | No inference semantics by default |
| `primitives` | core | Audited native forms of column primitives behind safe entry points | Never linked by the kernel or imported by a reasoning library. No allocation, capability or search |
| `unify` | terms, contract | Trails, scopes, typed matching and substitutions | No hidden term generation |
| `sat` | session, kernel | Incremental clauses, optimization, refutations and witnesses | No unchecked solver verdict |
| `constraints` | unify, session | Attributed variables, wake lists, arithmetic domains and propagation | No automatic closure on unfinished stores |
| `theories` | core, ir, evidence, sat, constraints | Datatype identity and membership, combined equality, arithmetic and finite structure procedures | No unproved assumptions of theory independence |
| `datalog` | core, terms, ir, evidence, relations, constraints, kernel | General Datalog, stratification, aggregates and maintenance | No operational cut or silent truncation |
| `chase` | core, terms, ir, evidence, relations, datalog | Existential triggers, witnesses and termination analysis | No conclusion of divergence from a failed test |
| `resolution` | datalog, unify | Symbolic SLG tables, completion, delays and proof queries | No ground-only projection of a symbolic answer |
| `prolog` | resolution | Ordered control, reader, dynamic predicates, modules and DCGs | No file access without host capabilities |
| `rewrite` | session, kernel | Typed congruence and checked cost extraction | No unchecked equation crosses a context |
| `higher-order` | resolution, theories, rewrite | Typed proof search and model construction | No automatic transfer of general countermodels to full semantics |
| `truth` | session, kernel | Truth matrices, precisifications, evidence orders and fuzzy operations | No conversion from score to truth by default |
| `modal` | truth, relations | Typed frames, standpoint refinement and trace monitoring | No inference across unrelated edge types |
| `nonmonotonic` | truth, sat, resolution | Stable models, belief revision, defaults and circumscription | No global ranking of claims |
| `argumentation` | truth, relations | Typed attacks, standards and extensions | No automatic rejection on disagreement |
| `structural` | session, kernel | Constructive proofs, focused search and resource-sensitive nets | No implicit contraction |
| `probability` | truth, theories | Weighted counts, dependence, conditioning and Bayesian models | No invented independence |
| `inference` | argumentation, nonmonotonic, probability | Explanations, generalizations, analogies, transduction and mechanism tests | No hypothesis promoted by score |
| `action` | modal, structural, nonmonotonic | Goals, transaction paths, scheduling, lifecycle and protocol analysis | No implicit external commit |
| `correspondence` | action, chase, rewrite | Typed bidirectional mappings, witnesses, law checking and merge | No conversion library dependency |
| `language` | modal, inference | Compositional readings, discourse, scope and reference | No unprovided lexical meaning |
| `math` | theories, rewrite | Exact and enclosed evaluation over declared structures | No implicit metric, dimension or rounding |
| `cognition` | inference, modal | Reasoning assessment, justification and necessary-condition arguments | No global factivity from an attribution |
| `planner` | session | Costing, fragment routing and legal action scheduling via descriptors | No solver imports or semantic authority |
| `investigation` | planner, inference, kernel | Branch control, gaps, alternatives and next actions | No silent change of envelope |
| `rdf` | core, ir | Loss-aware RDF 1.2 views and term bindings | No compulsory serialization of native inputs |
| `entailment` | rdf, core, terms, ir, evidence, datalog, chase, theories | Simple, RDF, RDFS, D, OWL RL and RIF Core regimes, with OWL Direct planned | No universal claim from profile coverage |
| `sparql` | entailment | Entailment regimes, SPARQL-DL and SPARQL-RL | No general SPARQL evaluator and no call to one |
| `shacl` | sparql | Constraint evaluation, rule execution and structured findings | No conflation of validation with entailment |
| `shex` | core, ir, evidence, rdf, theories, session, kernel | Schema preparation, neighborhood matching and evidence | No hidden recursion through host stack |
| `distributed` | session, kernel | Work leases, immutable tasks, receipt validation and aggregation | No network or process management in the library |
| `accelerate` | session, kernel | Typed batch interfaces and CPU acceptance of accelerated work | No driver dependency in portable libraries |
| `entailkit` | core, terms, contract, ir, evidence, kernel, session, datalog, chase, entailment, theories, investigation | Public entry points, strategy registration and result views | No divergent host semantics |

## Composition

The public library begins with admission and checking. Register engines through versioned descriptor implementations at the composition root. Put request and response types in the lowest layer that needs them. A planner consumes the declared cost and semantic profiles. Only the composition root connects it to a concrete evaluator. A generic check cannot call the solver that produced its input.

At initial delivery keep the kernel a single package with private rule modules. Separate the arithmetic and structural checking modules only if a measured review or deployment boundary requires it. Never split a package merely to reserve its name. All production libraries inherit workspace lints, compile on `wasm32-unknown-unknown` and avoid direct OS access. Every library except `primitives` forbids unsafe code. No reasoning library depends on `primitives`. The composition root passes a primitive set to the engine as a capability, and the dependency closure of `kernel` never contains it. The [audited primitive contract](execution/audited-primitives.md) governs. Declare third-party versions once. Keep semantic capabilities explicit at runtime.

## Foundation packages

Beside the packages of this workspace, a library may take first-party foundation packages of `thin-rust`, from crates.io, as the [goals](../GOALS.md#minimal-third-party-crates-and-dependencies) state. `[workspace.dependencies]` states the version of each one without default features, and no library enables a feature of it, so it builds without `std`. `deny.toml` admits each one by name beside the workspace packages and refuses every other package and every Git source. The admission covers every package in the graph, so a foundation package brings no third-party package with it.

## External edges

Arrows point from consumer to supplier. The planned `sparql` package answers patterns for the [`reasoning` module of PurRDF’s top crate](extraction/purrdf.md#purrdfs-adapter) under Simple, RDF and RDFS.

```mermaid
flowchart TD
  Product[GMEOW CLI, producer and browser] --> App[GMEOW host composition]
  App --> Adapter[GMEOW adapter]
  Iso[Isotrip API and conversion] --> IsoAdapter[Isotrip adapter]
  Iso --> Codec[Isotrip model, RDF and wire]
  IsoAdapter --> Codec
  Entry[PurRDF entry]
  Query[PurRDF reasoning module]
  Adapter --> Public[EntailKit facade]
  Adapter --> Corr[EntailKit correspondence]
  Adapter --> Shapes[EntailKit SHACL]
  Adapter --> ShEx[EntailKit ShEx]
  Adapter --> Regime[EntailKit regime-aware SPARQL]
  Adapter --> Ent
  Adapter --> Rdf
  IsoAdapter --> Corr
  IsoAdapter --> Ent[EntailKit RDF entailment]
  IsoAdapter --> Rdf[EntailKit RDF views]
  Entry --> Shapes
  Entry --> ShEx
  Entry --> Ent
  Query --> Regime
  Shapes --> Regime
  ShEx --> Rdf
  Regime --> Ent
  Ent --> Rdf
  Public --> Native[EntailKit native layers]
  Corr --> Native
  Ent --> Native
  Rdf --> Native
  Native -- "structured errors and SHA-256" --> Thin[thin-rust foundation packages]
```

No package of this workspace takes a PurRDF, Isotrip or GMEOW crate. [The border](representation/rdf12.md#the-border) governs how a consumer reaches the engine.

The libraries use [foundation packages](#foundation-packages) for [structured errors](contracts/structured-errors.md) and SHA-256. The core owns the framing and the byte order of [content identities](representation/identity-and-occurrences.md). The allocation probe belongs to measurements outside the workspace. Neither shipped packages nor routine tests link it.

Only the RDF integration layer and its consumers require the graph carrier. The facade is one of those consumers: it reaches the RDF views through `entailment`, for the operation that takes a graph. A native solver takes low-level lexical, numeric and hashing primitives from this workspace, or from a `thin-rust` foundation package admitted under the [dependency rule](../GOALS.md#minimal-third-party-crates-and-dependencies), and links no RDF evaluator. Direct native invocation must run with no graph or file parser. Keep the declaration codecs and syntax trees that shape evaluation needs in this workspace, below every consumer. Split shared syntax into a leaf if necessary.

The host build assembles the public facade with selected integration packages. Expose the same profile registry on every host. Separate worker executables, driver integrations, generated ABI packaging, benchmarks and certification from portable libraries. Check the resolved Cargo graph for cycles and forbidden reverse paths including transitive edges at each supplier cut.

[Architecture index](README.md)
