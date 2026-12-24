# Proof and evidence architecture

## Trust boundary

The independent portable Rust kernel consumes admitted input, a selected calculus and proposed evidence. It reconstructs the exact judgment. Search, optimizer, accelerator, remote worker, model and explanation renderer remain outside that trust boundary. A digest identifies content. It cannot prove an inference.

The trusted path includes input decoding, typing, primitive inference validation, arithmetic used by checks and the final scope comparison. Minimize it and publish its version. Expose a checked judgment only through successful verification. A checker budget stop leaves an unverified candidate. Reject malformed evidence with the first failed obligation and retain its diagnostic.

## Certificate families

| Family | Reconstruct independently |
|---|---|
| Deduction and resolution | Rule instance, substitutions, premise ports, binder freshness, discharged assumptions and exact conclusion |
| Least model and chase | Base facts, committed transitions, trigger eligibility, blocking, witness origins, stratification and any claimed closure |
| Finite interpretation | Domains, total functions, equality, assignments, selected premises and the evaluated sentence |
| SAT and theories | Refutation steps or assignment, theory lemmas and any combined bridge |
| Higher order | Type derivation, conversion, assumptions, selected axioms, quantifier scope and model semantics |
| Structural | Occurrence incidence, reusable boundary, legal structural steps, net correctness and conclusion |
| Numeric | Exact derivation or outward enclosure, units, hypotheses, algorithm and error account |
| Optimization | Feasible witness, cost evaluation and independent exclusion or bound for better solutions |
| Projection | Source and target identities, relevant loss, transfer direction and checked correspondence laws |

Design a certificate so that checking costs less than search. Deliver steps in topological order, each with its rule, the indices of its premises and its substitution, so the kernel checks in one pass and never searches. An exhaustion claim carries a closure certificate: the claimed model, sliced to the relevant predicates, which the kernel checks with one pass over every rule. An elaborator outside the trust boundary may convert search output into this form. Evidence names the primitive set that ran. The [optimization strategy](../execution/optimization-strategy.md) sets the cost measure.

Use a DAG for shared proof content and ordered occurrence edges for its uses. Include schema and calculus editions, source selection, context, snapshot, assumptions, contract, engine and proof root. Retrieve large bodies by verified binary references. Validate counts, acyclicity, lengths, types, reachable premises and authorization before trusting references. Disallow circular justification.

Give each piece of evidence a content identity under its snapshot. The identity of a derivation covers the claims and rule instances it uses, their substitutions and the shape of their premises. It does not cover the numbering of its steps or the steps its conclusion does not use. The identity of an interpretation covers its rows and the relations it closes, and not the order of its tables or rows. Two runs that find the same evidence report the same identity. An identity names evidence and verifies nothing.

## Completeness and reuse

A verified inference can survive a stopped search. A negative answer from table completion needs a separate exhaustion argument. A complete consistency result requires a checked model, decision procedure or harmlessness evidence for every selected omitted unit. Transfer across a weaker lowering only in the established direction. Recheck proofs after any changed assumption. Require proof-independent provenance for observed facts.

Verify certificates in a fresh process without solver state. Perturb each of the snapshot, bound variable, reused permission, graph, equality choice, missing complement and final conclusion. Require a typed mismatch. Imported independent-tool evidence is handled solely by [release verification](../qualification/release-certification.md).

[Architecture index](../README.md)
