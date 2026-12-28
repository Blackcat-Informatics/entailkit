# Research by logic family

The [catalogue](../contracts/logic-catalog.json) includes operations,
fragments, semantics and proof disciplines. Several profiles share an
engine. A profile is eligible only for a question with admitted
semantics and a checkable result. Each row below
adds a way the combined system could fail. Preserve the individual
verification obligations and distinguishing cases in the catalogue.

| Family | Profiles | Interaction to test and reason to reject it |
|---|---|---|
| Deduction | `classical.propositional`, `classical.first-order`, `classical.finite-interpretation`, `inference.deduction` | Reuse a checked lemma across goals under shared assumptions. Reject a witness escaping its scope or a single satisfying model offered as entailment. |
| Higher order | `higher-order.program`, `higher-order.pattern`, `fourth-order.standard`, `fourth-order.henkin` | Route a typed subgoal to a cheaper fragment. Reject variable capture and any transfer missing a domain or axiom check. |
| Recursive rules | `datalog.positive`, `datalog.stratified`, `chase.restricted` | Maintain common consequences as facts change. Reject stale absence and a generated witness reused across unrelated branches. |
| Entailment | `entailment.d`, `entailment.owl-rl` | Keep RDF terms distinct while reasoning about value identity. Reject a clash with no checked difference or nonmembership when its proof needs one. |
| Goal-directed rules | `resolution.slg`, `prolog.ordered`, `constraints.reversible` | Share completed tables with deduction. Reject an escaping binding, reordered effect or cut used to exclude a logical answer. |
| Readings | `valuation.super`, `valuation.sub`, `valuation.plural.local`, `valuation.plural.global` | Share correlated choices while preserving local and aggregate judgments. Reject independent choices for the same occurrence or universal claims from one page. |
| Gaps and gluts | `kleene.strong`, `kleene.weak`, `paraconsistent.fde`, `paraconsistent.lp` | Reuse indexed signs. Reject a gap in a gap-free valuation, explosion or the wrong propagation of an undefined operand. |
| Graded truth | `fuzzy.lukasiewicz`, `fuzzy.godel`, `fuzzy.product` | Share certified arithmetic across algebras. Reject the wrong conjunction, a probability substituted for a degree or a decision inside an unresolved interval. |
| Alternatives | `well-founded`, `stable-model`, `default`, `circumscription`, `autoepistemic` | Use shared candidate constraints for skeptical questions. Reject the collapse of undefined to false, minimization by the wrong order and vacuous certainty over no extensions. |
| Change and defeat | `revision.agm`, `revision.base`, `argumentation` | Recheck repairs and attacks after a disclosure. Reject a chosen winner among incomparable repairs or a surviving proof with a defeated warrant. |
| Context and norms | `modal.alethic`, `modal.epistemic`, `modal.doxastic`, `modal.deontic`, `modal.temporal` | Reuse finite successor sets with their relation types. Reject a belief treated as knowledge, an empty inventory used to establish a duty or a pending future settled early. |
| Uncertainty and action | `modal.probability`, `probability.bayesian`, `probability.imprecise`, `causal.intervention` | Share a decomposition across readings. Reject a missing dependence assumption, reordered operators, zero conditioning mass or conditioning substituted for intervention. |
| Constructive and linear | `intuitionistic`, `linear.multiplicative`, `linear.extended` | Share proof content with explicit ports. Reject an unjustified classical step, disconnected switching or duplication across a box boundary. |
| Structural rules | `substructural.affine`, `substructural.relevant`, `substructural.ordered` | Recheck occurrence use under each discipline. Reject reuse of a consumable, omission of a required premise or unauthorized exchange. |
| Explanation and testing | `inference.abduction`, `inference.retroduction` | Use possible sources to constrain explanations and tests. Reject a forbidden cheap premise, a missed rival or a test whose outcome sets overlap. |
| Generalization | `inference.induction`, `inference.mathematical-induction` | Reuse checked example evaluations while keeping empirical and mathematical warrants separate. Reject a universal theorem from sample coverage. |
| Transfer | `inference.analogy`, `inference.transduction.case`, `inference.transduction.statistical` | Check preserved factors and target-specific predictions. Reject a missing distinguishing fact or an inference outside the target batch. |
| Necessary conditions | `transcendental.conditions`, `transcendental.kant` | Combine a realizability witness with exclusion of countermodels. Reject necessity based on an impossible experience or extended beyond its theory. |

## Comparisons beyond the first study

Apply the [budget and admission rules](experimental-admission.md) and
[proposed margins](experiments.md#common-design) to these comparisons.
The primary measure is checked judgments at budget unless the question
specifies cost. Run the relevant [specialists](../qualification/release-certification.md)
at full strength on their admitted intersection. Compare on the original
field tasks and on a matching subproblem from the first study. Keep the
reduction and its validity obligations visible.

- **Deduction and fourth order.** Does fragment selection with checked
  translations beat fixed search? Use TPTP FOF and THF problems, explicit
  fourth-order binders and tiny full function spaces. Compare Leo-III,
  Zipperposition, Vampire and Isabelle/HOL. Test the
  [higher-order Horn reduction](https://arxiv.org/abs/1902.10396)
  only after checking membership. Disable routing and lemma exchange
  separately. Split full-domain and Henkin results. Replay an adversarial
  Henkin countermodel under a demand for full domains.
- **Rules and updates.** Do shared completed tables and signed deltas cut
  time to checked answers after withdrawal? Compare rebuild, tabled
  resolution, Soufflé and Nemo on recursive reachability, a rule with a
  negative stratum and the [public suite families](../qualification/benchmarks.md).
  Disable table reuse and incremental propagation separately. Preserve
  ordered Prolog effects. Exercise the last remaining support in a cycle.
- **Induction.** Can failure constraints from [Popper](https://arxiv.org/abs/2005.02259)
  tasks help search a declared symbolic rule grammar over disputed
  examples? Popper has no class for a disputed example, so state its
  encoding. [ILASP](https://arxiv.org/abs/2005.00904) is a
  [missing comparison](comparators.md#comparisons-that-cannot-be-matched-as-written).
  Compare Popper on its own supported tasks and exhaustive enumeration
  on tiny grammars. Withhold selected histories. Check covered, missed, disputed
  and unseen examples separately. Remove the shared counterexamples.
  Require an inductive proof for mathematical generality. No model
  parameters change.
- **Structural proof.** Can one occurrence-aware evidence format reduce
  checked cost across proof disciplines? Compare separate sequent replay,
  a [focused proof](https://www.lix.polytechnique.fr/~dale/papers/tcs09fixed.pdf)
  and the [multiplicative net checker](../calculi/structural-and-linear.md)
  on their common fragment. Use tiny switchings, resource-sensitive
  variants of evidence disclosure and the [LLTP problems](https://github.com/meta-logic/lltp)
  admitted by each discipline. The library is under GPL-3.0, so read its
  problems in certification and copy none into this repository. Use the Maude linear logic prover on
  matching inputs. Remove proof sharing. Include contractions and permutations
  that change validity. Tolerating contradictions alone supplies no
  justification for unrestricted self-reference or comprehension.
- **Revision and argumentation.** Can shared conflict and support graphs
  reduce the cost of reevaluating extensions? Compare clingo, qualifying
  [ICCMA](https://argumentationcompetition.org/) solvers and explicit selection
  on finite defaults, amendments and linked reports. Vary attacks on
  premises, warrants and conclusions. Remove the attack-to-revision
  bridge. Test the [three refused combinations](foundations.md#three-refused-combinations)
  under separate proposed semantics. Charge all repairs and record ties.
- **Modality and strategy.** Does sharing a typed frame improve checked
  predictions of a selective disclosure? Use finite lying actions,
  withheld facts and competing duties. Compare a shallow embedding in
  Isabelle/HOL after LogiKEy and explicit successor evaluation. EFP is a
  [missing comparison](comparators.md#comparisons-that-cannot-be-matched-as-written). Vary the audience's knowledge, the discloser's
  access and the order of events. Disable cross-context imports. Evaluate
  which permitted disclosure changes an audience's conclusion under each
  declared opponent model. Avoid inferring a strategy from silence.
- **Probability and degrees.** Can one certified decomposition pay for
  repeated exact queries? Compare [ProbLog](https://arxiv.org/abs/1304.6810),
  Ganak and D4 on applicable model-counting problems, with certified
  compilation and explicit finite distributions as controls. Measure
  total cost at equal checked coverage and the ratio of checking to
  counting separately. Disable decomposition reuse. Recompute numerator,
  denominator and dependence checks per reading. Compare extrema over
  readings with [credal bounds](https://arxiv.org/abs/2409.20274) only
  where the same measures are admitted. Exercise a common source behind
  two reports. Compare fuzzy products against exact rational evaluation
  under each selected algebra independently.
- **Analogy and enabling conditions.** Does a checked correspondence
  reduce the work to distinguish a proposed precedent or find a necessary
  condition? Use the paired lossy mappings and rival accounts. Compare
  independent exhaustive alignment and finite countermodel search with
  the same search using preserved factors. Remove the complement.
  Include a case in which one dropped distinction reverses the conclusion.
  A proposed analogy, empirical prediction and proof of necessity each
  need their own warrant.

[Research programme](research-programme.md) · [Experiments across logics](experiments.md)
