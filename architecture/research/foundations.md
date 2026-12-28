# What can the logics share?

## One core, two execution paths

**Test a common semantic contract and independent checker with specialized
plain and contextual operators.** A plain RDF query can fix one context
and one sign at admission when the selected semantics permits it. Compile
those constants out of the hot path. A contextual query keeps identities
for evidence on either side and for the readings in which it applies.
The same rule and certificate must have the same meaning on the overlap.
The [plain cost comparison](experiments.md#plain-entailment) decides whether
this design earns its complexity.

| Representation | Cost to a plain caller to investigate | Risk on richer inputs |
|---|---|---|
| Plain relations and separate runs | No context column. Charge each rebuild and repeat scan | Duplicates common work and makes cross-run coverage explicit |
| Sign in the relation identity, context by partition | One relation when the opposite sign is unused. Measure dispatch and extra indexes | Too many small partitions. Rules need explicit links across them |
| Uniform annotations per tuple | Wider keys, reads, allocations or checks even for default annotations | Merging identical tuples can lose occurrences, dependencies or resource uses |
| Shared rows with optional labels or decision diagrams | Charge construction, indirection and cache pressure even when every label is constant | Correlated alternatives can defeat compression. Deletions invalidate labels |

The [four-valued database](https://arxiv.org/abs/2108.02587),
[assumption maintenance](https://dekleer.org/Publications/An%20Assumption-Based%20TMS.pdf)
and [recursive provenance](https://arxiv.org/abs/2202.10766) results motivate
different rows. None establishes the cost of unused features in this engine.
Keep the plain reference. Prefer the uniform design if it meets the same
limits with less machinery. Reconsider shared execution if specialization
still imposes a material cost. Two implementations of the meaning of a
judgment would require separate assurance.

## What carries over?

| Asset | Decision and reason |
|---|---|
| Typed theory, snapshot, admission and CPU checker | Keep one boundary. Check transferred judgments against their original assumptions and the target contract. |
| Proof, counterproof and countermodel | Keep all three. A model that defeats entailment need not prove the opposite. Add distinct evidence for coverage, loss, exclusion and optimality. |
| Signed recursive rules and continuation | Keep as the executable baseline. Selecting several scopes currently creates one shared evidence scope. Test separate readings and explicit bridges before claiming contextual reasoning. Measure replay on small budget extensions. |
| Borrowed RDF 1.2 graph and native terms | Keep the common theory identity. Exercise quoted triples, reification, scope and mapping losses. A reader alone establishes no entailment regime. |
| Storage, joins and derivations | Keep the [measured decisions](algorithm-comparisons.md#comparisons-run) and tiny references. Reopen layout or plan choices when the cost of signs, context and withdrawal is known. |
| Provenance and allocation proposals | Retain the question of a minimum-height explanation on demand after withdrawal. The comparison of the two-integer hint with full dependencies and rebuild [refuses the hint](../contracts/proof-and-evidence.md#provenance-columns). Count allocations across admission, evaluation, checking, errors and resume. The allocation proposal is not qualified by its design. |
| [Catalogue](logic-families.md) and experiments | Keep distinguishing cases and the comparison machinery. Drop the use of component speed or profile count as evidence for a gain across logics. |

The [library description](../../README.md) bounds executable claims. The
[investigation](../contracts/investigation-api.md) with its wider ledger,
branches and alternative sets is the target for research.

## What changes when truth is indexed?

Follow the [GMEOW contract](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/logic/design/LOGIC-CONTRACT.md),
[semantics](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/logic/design/LOGIC-SEMANTICS.md)
and [query contexts](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/core/query-context/docs.md).
Index each judgment by world, standpoint, time and path. Unspecified
coordinates give no licence to quantify over every possible value. A bridge
must name the endpoints, consequence relation, transferred signs and
preservation conditions. Otherwise reason locally. Filtering one family
by two constraints takes their intersection. Claiming truth throughout
both families requires coverage of their union.

Keep [content, claim, attitude and evidence](../contracts/epistemic-truth.md)
distinct. A refutation can be a standpoint's committed denial. A quotation
can be genuine while the quoted content is opposed. Confidence in a
transcription, credence, evidence strength, probability and search weight
answer different questions. Withdrawing evidence removes a reason. It
creates no denial.

Choose the algebra, admissible valuations and designated values separately.
A gap admits neither sign and a glut admits both. Classical valuations admit
neither condition, K3 admits gaps, LP admits gluts and FDE admits both.
A designation rule tells us which values suffice for a selected consequence.
The [aggregation rules](../calculi/nonclassical.md) keep classical
super-truth and super-falsity and test two generalizations separately.

## Where familiar restrictions matter

The observations below concern the specified texts and fragments. The last
column gives research questions. A restriction in a definition is evidence
about its scope. It supplies no historical claim about why other fields
neglected a method.

| Method and source | What the method fixes | What to try and what can break |
|---|---|---|
| [Four-valued deductive databases](https://arxiv.org/abs/2108.02587) | The rule operator of one fixed database is monotone in the knowledge order. A rule body with both signs gives both to its head. A stored fact disables every rule with that head, so adding a stored fact can remove a conclusion | Split positive and negative relations per context and apply semi-naive joins. To compare the same semantics, carry both signs through a rule and block rules by stored facts. Otherwise name the encoding a different semantics. Measure extra fanout and provenance. Default negation and defeat still need completion. |
| [Assumption labels](https://dekleer.org/Publications/An%20Assumption-Based%20TMS.pdf) | Labels describe minimal consistent environments. A forbidden environment excludes its supersets | Preserve a glut unless integrity forbids it. Prove upward closure before pruning. A proof of local inconsistency may be a useful explanation of conflict. |
| [Paraconsistent abduction](https://arxiv.org/abs/2408.07287), definition 5 | Two expansions of Belnap–Dunn logic allow inconsistent information while still requiring a nontrivial explanatory theory | Test the exact language and minimality relation before adding indexed readings. Classical consistency would discard every extension of an already inconsistent base. |
| [Standpoint EL](https://www.ijcai.org/proceedings/2023/0363.pdf) and [nonclassical supervaluations](https://arxiv.org/abs/2503.15007) | The former quantifies over precisifications with local interpretations. The latter studies a truth construction over intuitionistic logic | Neither aggregation automatically specifies two independent signs per reading. Keep correlation and check designation at the requested level. |
| [Belnapian dynamic logic](https://arxiv.org/abs/1608.06084) | Positive and negative satisfaction at states can coexist or both fail. Opposition to a box has an existential witness | Compare universal opposition with opposition somewhere. They differ even with two successors. |
| [DL-Lite explanations](https://arxiv.org/abs/1402.0575) and [Datalog causality](https://arxiv.org/abs/1611.01711) | The first explains a missing certain answer by consistent additions to the data. The second relates the causes of an answer to abduction and to deletions through a view, for monotone queries. Neither joins all three | Test a common candidate set with explicit opposition, directed mappings and an open complement. Recheck the laws when changing semantics. |
| [LogiKEy](https://arxiv.org/abs/1903.10187) and [reactive multi-context systems](https://arxiv.org/abs/1609.03438) | Shallow embeddings in HOL make the object logic explicit. Contexts keep different local formalisms and bridge rules pass information between them | Encode two satisfaction predicates over indices in HOL. Compare checked composition and the cost of maintaining bridges. Classical reasoning in the host gives no permission to use explosion in the object logic. |

For example, in FDE let P have both signs and Q neither. Then P or Q
and the strong negation of P have positive support, while Q lacks it.
Disjunctive syllogism fails. A classical refutation of the merged facts
cannot establish Q. Use a conflict core to explain failure of a named
integrity constraint. Never discard an entire context on that basis alone.
A checked positive witness can survive an addition in a monotone fragment.
A claim of absence or uncontested support generally cannot.

## What each technique assumes

The table records how the original texts treat truth, a gap, a
contradiction and context, and the stated result that depends on those
choices. A known result is proved for its whole language. A restricted
result holds under the conditions named. A refuted shortcut is a
simplification that the source shows to fail. An open question is stated
as open by the source.

| Technique and source | Truth, gaps and contradictions | Context | Result, and what fails when the assumptions change |
|---|---|---|---|
| Signed evidence in rules. [Four-valued deductive databases](https://arxiv.org/abs/2108.02587) | Four values with true and both designated. An unstored fact is a gap. Both is stored or derived, and does not explode | None | **Known** for its rule language. Monotonicity needs rule bodies without default negation and a fixed set of stored facts. **Refuted shortcut:** one rule with a disjunctive body and two rules with the same head give different values |
| Signed evidence in modality. [Belnapian dynamic logic](https://arxiv.org/abs/1608.06084) | Independent positive and negative satisfaction at each state. Gaps and gluts are both admitted | States and program relations. The relations themselves are two-valued | **Known** for its language: decidability and weak completeness. Compactness fails. Replacement of equivalents fails under strong negation |
| [Paraconsistent abduction](https://arxiv.org/abs/2408.07287) | Propositional four-valued logic with one added operator. A solution must not make the theory trivial. A contradictory theory can still be explained | None. The source excludes sources and agents | **Restricted** to propositional theories and solutions that are terms. **Refuted shortcut:** the plain language without either operator is too weak for abduction. The classical translation for one operator preserves solutions, proper solutions and theory-minimal solutions, and loses entailment-minimal ones. **Open:** the complexity of recognizing theory-minimal solutions |
| Supervaluation. [Standpoint EL](https://www.ijcai.org/proceedings/2023/0363.pdf) | Each precisification is classical. A contradiction inside one is unsatisfiable. Standpoints may disagree | Standpoints as nonempty sets of precisifications over one domain | **Restricted:** polynomial time for this fragment. **Refuted shortcut:** tractability is lost with empty standpoints, rigid roles or nominals |
| Supervaluation. [Supervaluational truth](https://arxiv.org/abs/2503.15007) | Intuitionistic forcing for a truth predicate over arithmetic. Instances of the excluded middle can fail. The compositional scheme admits no contradiction | Worlds ordered by information | **Restricted** to its arithmetic language. It concerns self-applicable truth and no conflicting readings. **Open:** the source states two questions it could not settle |
| View updates. [Tree lenses](https://www.cis.upenn.edu/~bcpierce/papers/lenses-toplas-final.pdf) and [relational lenses](https://www.cis.upenn.edu/~bcpierce/papers/dblenses-pods.pdf) | Functions over classical data. No truth value for a gap or a contradiction. A database must satisfy its schema | None | **Known** laws for a pair of get and put functions. **Restricted** for relations to functional dependencies in tree form. An update picks one source using the prior source. It does not enumerate every source of a view. **Refuted shortcut:** the plain two-way join breaks both laws |
| View updates. [Query causes](https://arxiv.org/abs/1611.01711) | Classical closed database. An absent tuple is false | None | **Restricted** to monotone queries. View updates are deletions. **Refuted shortcut:** causes found from the query alone can change under constraints such as inclusion dependencies. Denial constraints leave them unchanged. **Open:** the abductive treatment of a missing answer |
| Diagnosis. [Assumption labels](https://dekleer.org/Publications/An%20Assumption-Based%20TMS.pdf) | Propositional Horn justifications. A datum with no derivation is absent, which differs from belief in its negation. An environment that derives falsity is removed from every label | Sets of assumptions | **Restricted** to finitely many assumptions. Upward closure of forbidden environments rests on monotone derivation. Retaining a glut or adding default rules breaks the pruning |
| Diagnosis. [Sequential diagnosis](https://arxiv.org/abs/1711.05508) | Any monotone logic with a consistency test. Inconsistency is the fault to repair | None | **Restricted:** guarantees hold for the leading diagnoses computed so far. A query must exclude at least one of them. It need not separate every pair |
| [LogiKEy](https://arxiv.org/abs/1903.10187) | Classical higher-order host under Henkin semantics. The embedded logic sets its own treatment of gaps and conflict | Worlds and relations encoded as terms | **Restricted:** a proof transfers when the embedding has a faithfulness theorem. Model finding covers finite models |

The [historical supervaluation paper](https://doi.org/10.1007/BF00485047)
was not read, so no definition here rests on it. Belnapian dynamic logic keeps
two signs at each state. The standpoint, intuitionistic, assumption and
embedding sources index a judgment by context and keep one sign. No
source in the table indexes a judgment by its source. Two signs indexed
together by world, standpoint, time and path are a proposal that these
sources do not test.

## Assessment of the four proposals

| Proposal | Assessment | Decisive remaining question |
|---|---|---|
| One representation | **Known in parts.** Labels and compiled alternatives share work. The three families can have different domains and dependencies | Can a joint relation beat each specialist after checking coverage, including strongly correlated inputs? |
| Prune by information loss | **Wrong without an additional law.** For a projection of a pair to its first coordinate every hidden second coordinate still fits | Can checked preservation, an integrity rule or a validated complement prune enough to pay for checking? |
| One proof format | **Restricted precedents.** [Certified compilation](https://arxiv.org/abs/2501.12906) can prove propositional equivalence. A common envelope cannot establish the meaning of every step | Can a small checker validate local witnesses, interfaces and exhaustive coverage more cheaply than separate replays? |
| Cheapest separating test | **Related optimization exists.** [Sequential diagnosis](https://arxiv.org/abs/1711.05508) optimizes queries for leading diagnoses | Can one test separate all pairs under all admissible readings and carry a proof of minimum cost or finite impossibility? |

No surveyed source establishes the whole combination on this contract.
This is a boundary of the [survey](bibliography.md), with no claim of priority.

## Three refused combinations

Use the [compatibility rules](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/crates/logic-compile/src/compat.rs)
as negative controls. Each proposed variant needs its own contract.

1. **Gaps or gluts with entrenchment revision.** [Paraconsistent
   entrenchment](https://arxiv.org/abs/2412.06117) and [paraconsistent
   conditionals](https://arxiv.org/abs/2311.02361) give related constructions.
   The first builds contraction from entrenchment in a logic that keeps the
   excluded middle, so it admits gluts and no gaps. The second is a logic
   of conditionals with no revision operator.
   Neither supplies a unique closest four-valued world for this policy.
   Compare finite orders on admissible signed changes, keeping ties. A
   request for a unique revision stays undetermined on a tie. Quantify over
   all or some minimal repairs only when requested.
2. **Probability with stable models.** Stable models alone determine no
   probability distribution. [Credal answer-set semantics](https://arxiv.org/abs/2409.20274)
   offers bounds under extra assumptions. Test against explicit distributions
   where supplied. Uniform mass per answer set would be a new assumption.
3. **Closed world in a generated counterfactual.** Negation by absence is
   unsound in an open generated context. An unseen fact can still be added.
   Test separately a finite predicate with certified local closure. A proof
   of closure in the original world cannot transfer by default.

[Experiments](experiments.md) · [Research programme](research-programme.md)
