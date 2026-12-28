# EntailKit architecture

**Design target.** Evaluate what follows, what is possible, what would change the outcome and which further investigation is warranted. Return each judgment within a named theory, context, interpretation and budget. Scale useful information with resources. An incomplete answer can be useful without being decisive.

The existing [workspace](https://github.com/Blackcat-Informatics/entailkit/tree/main/crates) contains the `core`, `terms`, `contract`, `ir`, `evidence`, `kernel`, `session`, `relations`, `datalog`, `chase`, `rdf`, `theories` and `entailment` packages, a library that admits a native typed theory and a request and answers a question about one atom over constants with checked evidence, a reader that states a borrowed RDF 1.2 graph as the same typed theory, an operation that returns the checked closure of a graph under simple entailment, RDF, RDFS or D within a stated boundary, a command that reports its version, build policy and verification tooling. The other packages and interfaces in this book are proposals. Bring them into service through the [delivery sequence](migration/delivery-sequence.md). Register all planned semantic distinctions at the outset, and expose an operation as executable only after a real caller and checker qualify it.

## A complete investigation

1. Admit a selected snapshot and its authorized dependencies. Record every source unit, including rejected and nonlogical units. Bind the query, interpretation and permission set.
2. Elaborate RDF 1.2 or native typed input into a shared term graph. Preserve occurrences, order, roles, ambiguity, provenance and references back to original material. Pin every lowering and its loss judgment.
3. Check the requested semantics and three [envelopes](contracts/envelopes.md). Partition only along boundaries that preserve the question. Emit a plan with expected costs, projected completeness and unresolved obligations.
4. Execute under shared accounting. Route tractable work to specialized kernels. Share results only through typed judgments with checked transfer conditions. Retain alternatives, conflicts and residuals.
5. Check decisive results on CPU using the admitted inputs. A separate checker reconstructs their meaning. Publish checked results and label provisional, heuristic and observational payloads individually.
6. Present a compact answer and allow progressive retrieval of witnesses, alternatives and next actions. Continue only within an authorized policy. Keep a replayable record of the resulting investigation tree.

## Ownership

| Owner | Owns | Excludes |
|---|---|---|
| EntailKit | Logical compilation, calculi, inference, validation evaluation, proof checking, correspondence, interpretation, mathematics and investigation | Publishing domain policy, hosting data stores or executing external effects on its own authority |
| PurRDF | RDF services, term and datatype primitives, storage, general SPARQL parsing and evaluation | The transferred Datalog, entailment and validation evaluators |
| Isotrip | I/O, codecs, physical formats, conversion, recovery and interchange operations | Choosing logical truth, authorizing evidence or implementing a second correspondence calculus |
| GMEOW | Vocabulary, grounding manifests, authored theories, product policy, governance, content and packaging | Maintaining private engines for those theories |

Ownership is no dependency. EntailKit takes no crate of PurRDF, Isotrip or GMEOW, and [the border](representation/rdf12.md#the-border) governs how each of them reaches the engine.

Generic operators belong to the engine. A jurisdiction's definitions, an algebra's axioms, a particular lexicon and a permitted disclosure policy are inputs. A component crosses a repository boundary only with a concrete consumer, a single execution owner and a fidelity test.

## Design limits

- Fourth-order expressiveness includes both standard and Henkin interpretations. General standard validity has no complete effective proof procedure. Publish search limits, fragment certificates and countermodel semantics.
- A proof depends on the exact premises and rules it used. A failed search cannot decide a negation. Occurrence identity survives structural sharing.
- RDF 1.2 is the reference inspectable representation. Direct native construction must preserve the same semantics without a graph round trip. Keep unpublished representations explicitly experimental.
- Computation, admissible evidence and values are independent bounds. Cost optimization cannot remove a hard constraint. A proposal from a person, an AI or another worker enters the same checking pipeline.
- Production evaluation is portable Rust. Release verification can consult independent tools. No shipping strategy invokes a reference solver.
- Optimize verified work per resource through [measured experiments](research/experimental-admission.md). The [optimization strategy](execution/optimization-strategy.md) governs. No speedup, completeness or conformance follows from selecting an algorithm.

## First end-to-end case

One rule requires a permit and evidence of eligibility. Two admissible readings disagree about an exception. Under a fixed snapshot, evaluate both, explain the difference, compute the missing evidence, and prove a plan using one occurrence of the permit. Replay its proof in another process. A changed permit must fail checking. A competing proof can also be valid, while exactly one live reservation may succeed at the storage authority. This case exercises epistemology, ambiguity, resource accounting, proof identity, investigation and the limits of execution authority.

[Architecture index](README.md)
