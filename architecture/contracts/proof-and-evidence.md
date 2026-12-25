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
| Alternative family | Choice constraints, member witnesses, conditional judgments, nonemptiness when required and exclusion of any admissible missing case for a coverage claim |
| Cross-logic transfer | Original judgment, its assumptions and context, the interface law, preservation direction and exact target judgment |

Design a certificate so that checking costs less than search. Deliver steps in topological order, each with its rule, the indices of its premises and its substitution, so the kernel checks in one pass and never searches. An exhaustion claim carries a closure certificate: the claimed model, sliced to the relevant predicates, which the kernel checks with one pass over every rule. An elaborator outside the trust boundary may convert search output into this form. Evidence names the primitive set that ran. The [optimization strategy](../execution/optimization-strategy.md) sets the cost measure.

Use a DAG for shared proof content and ordered occurrence edges for its uses. Include schema and calculus editions, source selection, context, snapshot, assumptions, contract, engine and proof root. Retrieve large bodies by verified binary references. Validate counts, acyclicity, lengths, types, reachable premises and authorization before trusting references. Disallow circular justification.

Give each piece of evidence a content identity under its snapshot. The identity of a derivation covers the claims and rule instances it uses, their substitutions and the shape of their premises. It does not cover the numbering of its steps or the steps its conclusion does not use. The identity of an interpretation covers its rows and the relations it closes, and not the order of its tables or rows. Two runs that find the same evidence report the same identity. An identity names evidence and verifies nothing.

## Derivation form comparison

The [derivation form measurement](../../measurements/derivation-forms/README.md) compares three forms of one positive derivation under the same kernel. The ordered form is the one the engine returns: its steps stand in topological order, and a rule step names its rule, its substitution and the positions of its premises. The tree repeats a shared step at each use. The unordered graph holds the steps of the ordered form in another order, so its check is an ordering pass and then the kernel pass. The comparison and its rule were fixed before the forms were measured against each other. The result is **keep the baseline**. The engine ships the ordered form, which stays as shipped and is not promoted.

The rule promotes when, on every input, the check of the ordered form searches no structure whose size grows with the theory, the facts or the derivation, makes no cycle check, takes under 0.2 of the evaluation steps, and has bytes and checking steps that are not above those of a baseline that was built. Three clauses hold on all fourteen inputs and two fail.

- **Search of a growing structure.** Fails on all fourteen inputs. The source of the kernel decides this clause and no count does. For each claim step that is in range and asserted, line 70 of `crates/entailkit-kernel/src/derivation.rs` looks the scope of the claim up in the ordered set of the scopes that the request selects. A request can select every scope that a theory declares, so the set can grow with the theory, and a host grant can bound it. The set holds one entry on every measured input, so no measurement shows the lookup growing. A rule step searches nothing: line 129 of the same file reads each premise by its position among the conclusions of the earlier steps.
- **Cycle check.** Holds. The kernel marks no step.
- **Checking against evaluation.** Holds. The checking steps of the ordered form reach 0.105 of the evaluation steps at most, on the doubling input of 12 levels with 295 steps against 2,808. On the closure inputs the ratio is 0.00002 to 0.029. The facade reports search and logging as one total, so the bound is shown against their sum and not against search alone.
- **Bytes against a built baseline.** Fails on all eight closure inputs against the tree. The bytes of a form are one byte for the kind of a step and four for each number, and the bytes of the tree leave out its premise numbers. A closure derivation uses each fact once, so its tree repeats no step and is smaller by four bytes for each premise: 11,238 bytes against 15,322 on the chain of 512 nodes. The definitions of the forms and of the closure family decide this clause without a run. On the four doubling inputs where the tree is built the ordered form is smaller, with 645 bytes against 94,190 at 12 levels and 865 against 1,507,310 at 16. At 20 and 24 levels the tree has 3,145,726 and 50,331,646 steps and is not built.
- **Checking against a built baseline.** Holds. The tree takes the checking steps of the ordered form on the closure inputs, and 2.6 to 2,655 times as many on the doubling inputs where it is built. The unordered graph takes 1.39 to 1.49 times the checking steps of the ordered form on every input.

The reference check concludes the question in every form of 19 tiny instances and refuses 2 circular derivations in every form. Every one of the 13,185 corrupted certificates is refused, by the kernel or, for the unordered graph, by the ordering pass before it: one cut short, a wrong binding, a premise that names its own step or a later one, a claim step that names another claim, two premises exchanged and a rule step that names the other rule. Every count is equal on the native and the WebAssembly target.

| Input | Evaluation steps | Steps, ordered | Steps, tree | Bytes, ordered | Bytes, tree | Checking steps, ordered | Checking steps, tree | Checking steps, unordered |
|---|---|---|---|---|---|---|---|---|
| deep 64 | 32,732 | 126 | 126 | 1,882 | 1,382 | 944 | 944 | 1,321 |
| deep 128 | 149,256 | 254 | 254 | 3,802 | 2,790 | 1,904 | 1,904 | 2,665 |
| deep 256 | 692,554 | 510 | 510 | 7,642 | 5,606 | 3,824 | 3,824 | 5,353 |
| deep 512 | 3,861,199 | 1,022 | 1,022 | 15,322 | 11,238 | 7,664 | 7,664 | 10,729 |
| bulk 64 | 84,358 | 12 | 12 | 172 | 128 | 89 | 89 | 124 |
| bulk 128 | 356,645 | 14 | 14 | 202 | 150 | 104 | 104 | 145 |
| bulk 256 | 1,428,953 | 18 | 18 | 262 | 194 | 134 | 134 | 187 |
| bulk 512 | 6,631,122 | 18 | 18 | 262 | 194 | 134 | 134 | 187 |
| doubling 4 | 1,017 | 13 | 46 | 205 | 350 | 95 | 244 | 142 |
| doubling 8 | 1,896 | 25 | 766 | 425 | 5,870 | 195 | 4,084 | 290 |
| doubling 12 | 2,808 | 37 | 12,286 | 645 | 94,190 | 295 | 65,524 | 438 |
| doubling 16 | 3,762 | 49 | 196,606 | 865 | 1,507,310 | 395 | 1,048,564 | 586 |
| doubling 20 | 4,768 | 61 | 3,145,726 | 1,085 | not built | 495 | not built | 734 |
| doubling 24 | 5,774 | 73 | 50,331,646 | 1,305 | not built | 595 | not built | 882 |

The unordered graph has the steps and the bytes of the ordered form. A deep input is a chain and a bulk input a random graph of that many nodes, and a doubling input has that many levels.

Elapsed time is no measure of the rule. Each figure is the median of five checks in one invocation on a host that ran other work. A step of a certificate takes 128 to 447 nanoseconds natively, and the WebAssembly build takes 0.63 to 1.45 of the native time, which supports no conclusion.

The result changes no interface. On every doubling input the unordered graph costs more than the ordered form in checking steps, and where the tree is built it costs more in checking steps and in bytes. The tree takes fewer bytes whenever the copies it repeats take fewer bytes than the premise numbers it leaves out, at four bytes for each premise of the ordered form. A derivation that has a premise and shares no step is such a case, whatever the kernel does. A change to the scope lookup of the kernel or to the bytes of a step is judged by the same comparison, under the same rule and on the same fourteen inputs.

The figures are from 2026-12-24 on an AMD Ryzen AI Max+ 395 with 32 hardware threads. One reading four minutes after the runs gave a load average of 36.9 over the five minutes that hold them. The toolchain is `rustc 1.103.0-nightly (47a8f579a 2026-12-20)`. The [measurement](../../measurements/derivation-forms/README.md#run) gives the commands.

## Completeness and reuse

A verified inference can survive a stopped search. A negative answer from table completion needs a separate exhaustion argument. A complete consistency result requires a checked model, decision procedure or harmlessness evidence for every selected omitted unit. Transfer across a weaker lowering only in the established direction. Recheck proofs after any changed assumption. Require proof-independent provenance for observed facts.

Verify certificates in a fresh process without solver state. Perturb each of the snapshot, bound variable, reused permission, graph, equality choice, missing complement and final conclusion. Require a typed mismatch. Imported independent-tool evidence is handled solely by [release verification](../qualification/release-certification.md).

[Architecture index](../README.md)
