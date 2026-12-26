# Datalog and existential rules

Use one arbitrary-arity relational evaluator for rules, RDF regimes, supported validation inference and canonical forward programs. Compile argument types, equality policy, declared modes, indexes, never-derive guards and annotation algebra once. Select positive least-model, stratified negation, closed aggregates or a separate well-founded interpretation.

## Rules and admission

A rule holds for all values of its universal variables. Its body is a conjunction of positive atoms, and a literal over a signed relation is a positive atom. Its head is one atom, a conjunction of atoms, or a conjunction with existentially quantified variables. A conjunction with no existential variable means one rule for each of its atoms, and admission lowers it to those rules. An existential head is one rule, because its atoms hold of the same witnesses.

A never-derive declaration names a relation that no rule may conclude, with either sign. A claim about the relation stays admissible. The declarations are part of the identity of the theory.

Admission refuses each of these by name:

| Refusal | Clause |
|---|---|
| `DisjunctiveHead` | The head is a disjunction |
| `EmptyHead` | The head states no atom, so the clause is a denial or says nothing |
| `NegationAsFailure` | The body negates an atom as failure |
| `UnboundHeadVariable` | A head variable is neither in the body nor existential |
| `ExistentialInBody` | The body uses an existential variable |
| `ExistentialNotInHead` | The head does not use an existential variable |
| `ForbiddenHead` | The head concludes a relation that is declared never derived |

Existential rules are admitted and not evaluated. A question of a theory that holds one is reported as unsupported, and the checker accepts no evidence about such a theory.

## Saturation

Compute strongly connected components. For each stratum, seed base facts, evaluate delta variants, consolidate candidates and commit the deterministic set of new derivations. Charge enumeration and memory independently of committed derivations. Negated reads and complete-group aggregates require completed dependencies. Reject an unstratified request under a stratified contract. Track complete provenance or disclose omitted evidence.

Use the restricted chase with Datalog-first scheduling. Saturate ordinary consequences before testing existential triggers against the closed snapshot. Examine all deltas since the previous witness pass. Mint a stable witness only for a still-unsatisfied obligation. Record source rule, frontier, origin, equality dependencies and blocking reason. Resume before advancing a stratum.

## Entailment regimes

`Engine::materialize` returns the closure of an RDF 1.2 graph under simple entailment, RDF or RDFS. The `entailment` package states the graph, the axioms and the rules as one theory over a ternary relation of subject, predicate and object, because the rules of RDFS quantify over predicates. Each term is one constant named by its content, a blank node, a literal and a triple term included. The theory is saturated by the evaluator that answers every other question.

| Profile | Rules that run | Axioms | Rules of the regime that do not run |
|---|---|---|---|
| Simple | None | None | None |
| RDF | `rdfD2` | RDF | `rdfD1`, `rdfD1a` |
| RDFS | `rdfD2`, `rdfs1` to `rdfs13` | RDF and RDFS | `rdfD1`, `rdfD1a`, `rdfs14`, `rdfs14a` |
| RDFS, six rules | `rdfs2`, `rdfs3`, `rdfs5`, `rdfs7`, `rdfs9`, `rdfs11` | None | Every other rule of RDFS |

The rules carry the names of RDF 1.2 Semantics, sections 8.1.1 and 9.2.1. The two sections state eighteen patterns together. `rdfs4` is one rule that types the subject, the predicate and the object of a triple as resources. `rdfs1` types the recognized datatypes `rdf:langString`, `rdf:dirLangString` and `xsd:string`.

A closure has this boundary. The fragment that the report names states each bound of its regime, the report lists the rules that did not run and each `rdf:_n` whose axioms were asserted, and its tally counts the withheld conclusions:

- **Existential rules.** `rdfD1`, `rdfD1a`, `rdfs14` and `rdfs14a` conclude about a new blank node and need the restricted chase. No profile runs them, and no output holds a new blank node.
- **Container membership.** The regimes have axioms for every `rdf:_n`. The closure holds those of each `rdf:_n` the graph names, as a predicate or inside a triple term included. It leaves out the axioms of every other `rdf:_n` and everything that follows only from them. A triple left out can name no `rdf:_n`: with `rdf:type rdfs:range K`, the triple `rdfs:ContainerMembershipProperty rdf:type K` is in the closure only if the graph names some `rdf:_n`.
- **Withheld conclusions.** The closure is taken over triples with any term in any place, so a conclusion can rest on one that RDF syntax cannot state. A conclusion with a literal or a triple term as its subject, or with a predicate that is no identifier, is left out of the output and counted.
- **Triple terms.** A triple term is one constant. No rule reads the terms inside it, while the regimes apply `rdfD2` and `rdfs4` to them too. The closure of `r p <<( s q o )>>` does not type `q` as a property or `s`, `q` and `o` as resources.
- **Consistency.** No rule reads the value of a literal, and none concludes that a graph is inconsistent. An inconsistent graph entails every triple. Its closure is that of the rules, and the run is complete for its fragment.
- **Stopped runs.** A run that stops returns no part of a closure and has no continuation. A later run starts from the graph.

Terms are compared by their text, as the RDF view compares them, and no reader folds the case of a language tag. RDF 1.2 takes tags that differ only in case as one tag. A closure takes `"x"@en` and `"x"@EN` as two literals: triples that differ only there are listed and counted apart, and no rule joins one with the other, so a conclusion that needs both is missing. A caller that spells each tag in one way has the literals of RDF 1.2. The fragment that a report names does not state this limit.

The datatype regime, OWL RL, OWL Direct and RIF are not provided.

The certificate of a closure is a table of every row and one derivation that concludes every row. The checker reads the admitted theory and the certificate and calls no search. It accepts when the table holds every asserted row and is closed under every rule, which refuses a missing row, when a step concludes each row, which refuses an extra one, and when it lists each row once. Closure under a rule is checked by nested passes over the table: each row that matches the first premise of a rule with two premises costs a pass over every row. The schema premise comes first, so this cost grows with the number of schema triples times the number of rows. The derivation is checked in one pass, and a step that several rows rest on is stated once.

## Certification

Analyze the exact combined program, equality treatment, immutable source and active schedule. Check constant-refined weak acyclicity, joint acyclicity, restricted joint acyclicity, super-weak acyclicity and model-summarizing acyclicity with distinct checkers. The sequence is a search order. A certificate about one module cannot certify a union. Preserve incomparable results. Recheck every writer before specializing to a fixed source. Use complete critical-instance construction for the selected summary test.

An uncertified program can run under explicit bounded exploration when that contract permits. No finite driver alone bounds recursive arithmetic, generated values or fresh terms. Require a certified finite range, a decreasing measure or a ceiling. Separate guarded and sticky query-answering methods from termination tests.

## Acceptance

Compare arbitrary-arity rules with an exhaustive tiny reference. Test inverse roles satisfying an existential without another witness, two programs whose union introduces a cycle, sparse critical instances, changing a read-only predicate, a head forbidden by schema policy, resumed generation and a recursive increment with a single constant driver. A partial model can supply checked positive facts. It cannot supply an absent witness as a final negative.

[Architecture index](../README.md)
