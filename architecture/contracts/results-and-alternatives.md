# Reasoning results and alternatives

Keep the five GMEOW fields independent. Add resolution details for host cancellation, suspension and operational failure without silently extending older wire enums.

| Field | Meaning |
|---|---|
| `input` | Valid or invalid, with structured admission diagnostics. Invalid input leaves subsequent judgments inapplicable. |
| `evaluation` | Completed, budget exhausted, unsupported or a typed operational outcome. A completed heuristic search can remain incomplete. |
| `completeness` | Complete for a named certified fragment, incomplete or unknown. State the exact projection and scope. |
| `preservation` | A set of exact, under, over, inconsistency-preserving and inconsistency-reflecting judgments, unsupported constructs and affected questions |
| `information` | Supported, opposed, both, neither, undetermined or not evaluated |

Under an available evidence semantics, positive and negative witnesses produce supported and opposed independently. Both gives `both`. Mark any classification provisional where the evidence inventory is unfinished. Only conclusive absence gives `neither`. Unfinished silence, an unresolved revision tie or a marginal with no threshold gives `undetermined`. Unavailable semantics gives `not-evaluated`. Preserve a well-founded undefined assignment as an explicit payload even where an older projection uses neither.

## Result payloads

Attach request, attempt, snapshot, engine, theory, contract, strategy, budgets and context identities. Carry consumed work, certified fragment, assumptions, rule and evidence identifiers, ordered bindings, aliases, residual constraints, proof and counterproof handles, contradictions, numerical enclosures, loss references, next actions and any continuation.

Maintain separate answers for proof of a claim, proof of negation and failure of entailment by countermodel. A model with the proposition proves possibility in that model class. A checked model on each side can establish contingency under a consistent theory.

## The report of a materialization

A materialization is asked no question, so `information` is `not-evaluated`, and the absence of a triple from its output decides no negation. Beside the five fields its report carries:

- the profile, the identity of its rule contract and the rules of the regime that did not run. The identity is a digest of the specification, every clause, every axiom and the rules left out, and does not depend on the graph
- the count of distinct RDF triples in the graph, of the axioms added, of the conclusions of each rule that ran and of the conclusions withheld from the output. A conclusion counts for the one rule that its derivation in the certificate ends with, so a rule that reaches only rows another step concludes has a count of zero
- the count of the blank nodes that each rule created
- each `rdf:_n` whose axioms were asserted
- for [D and OWL RL](../calculi/datalog-and-chase.md#datatype-materialization), the datatype map with its finite restrictions and, on completion, the counts of distinct literal objects outside the map, restricted or admitted, and of the values admitted
- for [OWL RL](../calculi/datalog-and-chase.md#owl-rl-materialization), the counts of new built-in and domain triples and the number omitted by the selection on a delivered graph
- on a checked OWL RL clash, the violated rule, the step that concludes the violation and the matched triples along its proof in derivation order, including literal subjects. A checked refusal has `evaluation` completed and a certificate. Its RDF output and continuation are absent
- the content identity of the closure or the chase, the snapshot, contract, strategy and engine identities, the ceilings, the work by charge and the [greatest amount](envelopes.md#implemented-ceilings) of each quantity

`completeness` is complete only for the fragment that the profile names, and only after the checker accepts the closure or the chase. The fragment names what it leaves out of the regime: the axioms of every `rdf:_n` the graph does not name, what the rules give the terms inside a triple term, and the consistency of the graph. Under RDF it states that a literal of a recognized datatype that is an object of a triple of the graph has one node. Under RDFS it states the same of such a literal and of a triple term that is an object of a triple of the graph. [The boundary of a closure](../calculi/datalog-and-chase.md#entailment-regimes) states each. A run that reaches a ceiling or is cancelled returns [partial facts](../calculi/datalog-and-chase.md#partial-results) in the vocabulary of the admitted theory. Its triple output and tally are absent. It is incomplete, and its report names the stop and the charge in progress. The rest of that charge and every later one of reading, search, evidence, checking and output remain. A stopped run returns a [continuation](../calculi/datalog-and-chase.md#a-stopped-materialization), and the report of a run that continues others states the steps it carries from them apart from its own. Admission of the theory is bounded by its size and by the step ceiling of the host grant, and its steps are no part of the work of the run. The terms it states count toward the ceiling on term bytes of the run, which stops there as at any other ceiling.

The report under [rules of a caller](../calculi/datalog-and-chase.md#rif-core-rules) has the same five fields, stop, identities and work. It names no profile, no rule that did not run, no `rdf:_n` and no datatype map, because the regime has none. The identity of its rule contract is a digest of the specifications, the fragment and the rules in order. Its tally counts the conclusions of each rule by its position in the rules of the caller. The counts of axioms and of created nodes are zero.

The report on the [sentences of a finite structure](../calculi/classical-and-higher-order.md#sentences-in-a-finite-structure) has the same five fields. Its `information` is not evaluated, because a value in one structure decides nothing about a theory. It lists the sentences with a checked value from the first, each with its valuation and its strategy. Its `completeness` is complete only when every sentence has one. After a stop, the length of the list is the position of the first sentence without a value.

## Alternative sets

Give each candidate a stable ID, target, interpretation choices, shared dependencies, exclusions, assumptions, support, opposition, score origin, cost, residuals and a discriminating test. Tag a candidate as witnessed possible, conditionally derived, proposed, still open or excluded. Do not assign a probability by counting returned candidates. Exhaustiveness requires a checked covering argument over the declared domain. Distinguish enumeration completion from the end of one output page.

Group equivalent accounts only with a justified equivalence under the requested observables. Preserve all underlying occurrences. Where a single result requires a unique selection and the order has incomparable alternatives, keep the single result undetermined and expose the alternatives under the requested enumeration policy.

## Example

Two legal readings yield opposite conclusions. A third depends on a fact absent from the record. Return the two conditional judgments with their separate grounds and the third as an unresolved candidate. Label coverage incomplete if the reading generator stopped. Return which admissible observation would resolve the third. A global answer cannot inherit one branch's confidence or lose the opposing branch.

[Architecture index](../README.md)
