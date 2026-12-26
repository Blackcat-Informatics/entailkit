# Inference modes and warrants

Every inference commitment names its mode, premises, warrant, target claim, assumptions and standard of evaluation. Preserve recommendations and rejected candidates separately. A conditional derivation remains conditional after ranking.

| Mode | Method | Evidence and limits |
|---|---|---|
| Deduction | Apply checked rules under selected assumptions | Proof of exactly the derived judgment |
| Abduction | Generate abducible sets, check integrity, entailment of observations and costs | Named hypotheses, alternative explanations, counterevidence and optional minimality certificate |
| Empirical induction | Generalize over examples under a selected hypothesis class | Sample, selection method, representativeness, exceptions, uncertainty and validation domain |
| Mathematical induction | Establish base, preservation and the induction principle | Proof with explicit well-founded relation and domain |
| Analogy | Align relational structure and check preserved predicates | Candidate transfer, disanalogies and required assumptions |
| Case-to-case transduction | Use a supplied case relation to infer a judgment about a specific new case | Applicable precedents, similarities, distinguishing features and scope |
| Statistical transduction | Infer labels over the declared target batch with an admitted similarity or statistical model | Target set, training evidence, assumptions and per-instance uncertainty. No unrestricted generalization. |
| Retroduction | Propose generating mechanisms, derive predicted signatures and compare interventions or observations | Mechanism commitments, competing causal accounts, falsifiers and discriminating tests |

Generate candidate hypotheses from caller declarations, controlled grammar, symbolic search or recorded model proposals. Assign a stable conjecture identity and move through proposed, conditionally evaluated, supported, contested, refuted or established states with evidence. Competing accounts can remain live. Track circular explanations and causal identifiability.

## A single discriminating test

For the minimum-cost form of retroduction, fix the candidate mechanisms,
their admissible readings, the observable outcome vocabulary, a domain of
permitted tests and a nonnegative cost for each test. An intervention also
needs a causal model. Rank mechanisms separately from excluding them.
Keep every rival that fits the observations under the chosen policy.

For each mechanism and test, collect all observable outcomes possible over
that mechanism's surviving readings. A single test separates all rivals
when each set is nonempty and every pair of sets is disjoint. Check the
predictions and their coverage. Comparing outcomes only at equal reading
indices can miss an overlap when the reading itself is unobservable.

Prove feasibility and exclude every cheaper permitted test, or supply
matching certified bounds. Keep tied minima and state whether all ties
are known. Certify that no single test exists only with coverage of the
permitted domain and a checked reason each test fails. An unknown outcome
range leaves an obligation open. Distinguish an empty candidate set from
a unique survivor, which needs no test. An incomplete rival inventory
limits any conclusion to the named subset. Use the [investigation
policy](../contracts/investigation-api.md#deciding-what-to-do-next) for
other objectives and for permission to act.

Check that adding a robust counterexample revises an induction without
retracting a valid mathematical proof.

[Architecture index](../README.md)
