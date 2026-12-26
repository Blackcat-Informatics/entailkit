# Native and neurosymbolic inputs

The [goal](../../GOALS.md#purpose) is live assistance for a fixed model.
Treat its output as an attributed proposal with a source, input span,
generation identity, dependencies and time. Preserve the original wording
and each proposed formalization. A proof checks the admitted formula.
Require a separate [correspondence](../domains/correspondence.md) warrant
for what follows about the text. Record unknown loss explicitly.

Return a short judgment with its premises, scope, unresolved alternatives
and evidence handles. Permit a challenge to the translation in an isolated
branch. Charge suggestions, rejected proposals and checking to the same
[investigation budget](../contracts/envelopes.md). A sample of translations
can support a claim about that sample. It cannot certify all admissible
readings without a covering argument.

A caller may supply sorted term graphs, typed observations, tensors, learned features, proposed substitutions, scores, readings and conjectures directly. Use the same admitted IR, context and evidence checks as [RDF input](rdf12.md). Provide an inspectable RDF projection for every registered profile. Return a structured limitation if the selected edition cannot carry a value.

A provider descriptor fixes signature, binding modes, read dependencies, implementation and data identity, purity, determinism, maximum output, evidence kind, termination policy and cost. Validate tensor type, axes, units, finite-value policy and accessible extent before reading it. Borrow immutable data for the duration of an invocation or retain an owned snapshot before suspension.

## Three controlled paths

1. **Guidance.** The symbolic engine presents legal choices. Scores rank them. Recheck eligibility at selection and retain a fair symbolic path. A low score alone cannot refute a premise or certify completeness.
2. **Observation.** A model output can enter as an attributed datum. Record source, model edition, input, calibration domain and uncertainty. A learned probability needs an explicit dependency model before probabilistic propagation.
3. **Conjecture.** A proposed lemma creates an obligation. Keep the conditional result separate until the admitted premises establish the lemma. Support opposition and refutation with the same lifecycle.

Provide indexed evidence retrieval, topology-derived candidates, union, class weights, reciprocal rank fusion, reranking and explicit choices among reasons. Bind complete embedding selection and provider identity into query and cache identities. Analyze provider recursion and refuse an unbounded value-generating cycle outside an admitted budget.

Test a deliberately wrong highest-scoring proposal, a missing premise supplied only as conjecture, repeated correlated observations and a changed model pin. Compare the checked result to the symbolic baseline. Production uses portable Rust computation or supplied observations. External reasoning tools belong exclusively in certification.

[Architecture index](../README.md)
