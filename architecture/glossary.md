# Glossary

| Term | Meaning in this design |
|---|---|
| Admission | Checking whether an input, combination of semantics and operation has a defined interpretation within authorized limits |
| Algebra | Values, operations and laws chosen for truth, evidence annotations or computation. Each use has a separate type |
| Alternative | A candidate account with its own premises, conditions and evidence grade |
| Assumption | A premise admitted for a particular judgment, including closure and equality choices |
| Attempt | One authorized execution of a question under a fixed effective contract |
| Audited primitive | A pure function over slices whose native form may contain unsafe code. It lives in an audited package, a host grants it, and it returns the bytes of its safe definition |
| Block | In a termination certificate, a derivation which shows that a rule never fires with one kind of witness as the value of one of its variables |
| Budget | Aggregate resource ceilings shared by the attempts and branches of one investigation |
| Canon | The selected authored source theory with a disposition for each contributing occurrence |
| Certificate | A portable object from which a checker can reconstruct a stated judgment |
| Certified fragment | An explicitly recognized subset with a justified decision or coverage guarantee |
| Claim | A particular act concerning propositional content, with a source, standpoint, time and force |
| Closure | Either the derived consequences of a rule set or an explicit completeness assumption on a predicate and scope. The two API types differ |
| Complement | Additional information required to reconstruct a source from a projected view under a specified recovery policy |
| Consequence | The relation between premises and conclusion defined by a selected logic |
| Context | The typed coordinates at which a claim is interpreted |
| Continuation | What a later attempt continues from: the facts an attempt derived for one question of one prepared theory and the work consumed so far. For a chase these are its passes over one selection of scopes, with the certificate that it ends. It belongs to that prepared theory, has no stored form and proves nothing |
| Contract | Versioned semantic selections and effective evaluation requirements that define the question and admissible claims |
| Countermodel | An admitted interpretation satisfying the selected premises in which the claimed consequence fails |
| Counterproof | A derivation of opposition under the selected negation and evidence policy |
| Design point | The class of host for which performance and capacity are designed: the native 64-bit host. Every other target returns the same results within its own envelope |
| Envelope | An independently specified set of constraints on resources, epistemic permission or values |
| Entailment regime | A named set of axioms and rule patterns that defines which triples follow from an RDF graph |
| Evidence | Identified source material, observation or checked derivation bearing on a claim |
| Existential rule | A rule whose head has a variable that stands for some individual that exists. The body does not use it |
| Explanation | A derivation of least height with the evidence from which the kernel establishes that none is lower |
| Foundation package | A first-party package of `thin-rust` that a library may take from crates.io. `deny.toml` admits each one by name |
| Frontier | The universal variables of an existential rule that its head uses, or the values a trigger gives them |
| Gap | A permitted change needed to reach a stated relation between two endpoints, measured under an explicit cost model |
| Glut | A valuation with both positive and negative support for the same proposition at one index |
| Head | The conclusion of a rule: atoms that hold together when the body holds. The body is the conjunction of premises |
| Height | The number of rule applications on the longest path of a derivation from a claim or a rule with no body to its conclusion. The least height of a literal is the least among its derivations from the selected premises |
| Henkin model | A typed model whose function domains satisfy the selected interpretation and definability requirements |
| Information | The state of positive and negative support under a contract, qualified by coverage |
| Investigation | A question and the authorized tree of attempts, evidence and decisions about further work |
| Judgment | A scoped assertion about derivability, model satisfaction, a bound, a calculation or a validation finding |
| Kernel | The independent Rust checks required to admit evidence as establishing a judgment |
| Lease | Steps of a budget reserved for one attempt before it runs. What the attempt leaves returns to the budget |
| Level | The literals an explanation places at one height. Closed levels bound from below the height of every literal the question depends on |
| Never-derive declaration | A statement that no rule concludes a literal of a relation |
| Occurrence | A particular use of term content, including its role, position, source and resource identity |
| Materialization | The operation that returns every triple that follows from a graph under a regime, within the boundary its report states |
| Pass | One round of a chase: the heads of the triggers that fired together, closed under the rules with no existential variable. Pass zero closes the claims |
| Position | A slot of a signed relation in the rows that hold some constants at other slots |
| Precision | A stated numerical error or representational bound. Distinguish it from confidence |
| Precisification | One admissible way of making a vague interpretation precise |
| Preservation | Directional judgment about what a transformation retains, under declared comparison domains |
| Profile | An entailment regime with the choice of the rules that run under it |
| Reach | In a termination certificate, the positions at which the witnesses of one existential variable can stand, with the rank of the variable |
| Receipt | The immutable record of one attempt of an investigation: the steps reserved and spent, what was replayed, whether it did new useful work and what it established |
| Replay | Work of an attempt that reaches a point its investigation had already paid to reach under the same selection of scopes, whichever attempt paid. The [step account](contracts/envelopes.md#implemented-step-account) states which repetitions are not recognized |
| Residual | An obligation that remains to be discharged for a proposed answer |
| Retroduction | Comparing possible generating mechanisms by the observations or interventions that could distinguish them |
| Rule contract | The axioms and clauses of a profile and the rules it leaves out, identified by one digest |
| Safe definition | The implementation of a primitive in safe Rust. It decides the result, runs on every target and is the oracle for each native form |
| Snapshot | An immutable selected generation of evidence and dependencies |
| Standard model | A typed model with the full function spaces required by the selected standard semantics |
| Standpoint | A named perspective with an admitted family of interpretations |
| Strategy | The choices that show the truth value of a sentence in a finite structure, from which the kernel answers every choice of the other side |
| Structured error | A failure as a host reads it: a stable code for its variant and its fields as typed values, with a nested error as a cause. Its message is for people and carries no contract |
| Summary | A model of the rules of a theory with one value for all witnesses of an existential variable, into which every chase of them maps. A certificate of model-summarizing acyclicity lists it |
| Super-truth | Truth of the complete formula in every member of a nonempty family of admissible classical precisifications |
| Termination certificate | An argument in the form of one criterion, from which the kernel establishes that a chase of the rules of a theory ends under one schedule. It names the program, the snapshot and the selected scopes it is for |
| Theory | A signature, definitions, axioms and logical principles with an explicit import selection |
| Trace | In a certificate of super-weak acyclicity, the operands of head atoms at which the witnesses of one existential variable are written, with the rank of the variable |
| Trigger | An existential rule with a value for each frontier variable under which its body holds. It is active when no rows satisfy its whole head |
| Truth-value gap | A valuation with neither sign of support, distinct from unfinished evaluation |
| Universal support | Positive support at every admitted reading, possibly accompanied by opposition |
| Withheld conclusion | A row of a closure that RDF syntax cannot state as a triple. The output leaves it out and the report counts it |
| Witness | Material that establishes a particular existential, counterexample, reconstruction or computational claim. In a chase, the individual that a firing creates for one existential variable, which is no term of the theory. A materialization returns it as a blank node |

[Architecture index](README.md)
