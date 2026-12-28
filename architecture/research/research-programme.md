# Research programme

EntailKit aims to accompany a language model while it reasons. A useful answer
arrives in time to change the next step. The model can challenge a premise,
inspect a proof, try a different reading or ask which observation would settle
the matter. The immediate research concerns the logic that makes such answers
trustworthy.

## What can it tell us?

A claim may be impossible **under named assumptions**, possible with a witness,
supported and contested in the same account, or disputed across accounts.
An answer can rank alternatives, identify a tie and say what would change the
order. Probability requires a model. Silence, exhausted search and unavailable
semantics have [different meanings](../contracts/results-and-alternatives.md).

## What comes first?

1. Give PurRDF competitive Rust entailment. Preserve its [regimes](https://github.com/Blackcat-Informatics/purrdf/blob/main/docs/book/src/entailment.md)
   for Simple, RDF and RDFS. The [planned regimes](../extraction/purrdf.md#regimes-and-query-behavior)
   include bounded D, OWL RL, OWL Direct and RIF Core.
   Use the [SPARQL entailment and OWL consistency and entailment suites](https://github.com/Blackcat-Informatics/purrdf/blob/main/docs/CONFORMANCE.md).
   Compare PurRDF and Nemo on matching fragments. RDFox is a
   [missing comparison](comparators.md).
2. Go beyond Datalog and Prolog for GMEOW. Keep support and opposition by
   world, standpoint, time and path. Start with [truth and its limits](foundations.md),
   especially revision with gaps or contradictions, probability over stable
   models and closure in imagined worlds. Test one core with specialized plain
   and contextual execution against a plain reference.
3. Test how the logics work together. Start with **deception**. Which held
   positions might explain what was projected? Which sources fit that view?
   What holds across all admissible readings? Can one cheapest permitted test
   distinguish every surviving mechanism? Compare abduction, reverse
   correspondence, supervaluation and retroduction separately and together.
   Repeat on ordinary lossy mappings.
4. Test incremental use in an agent's memory, then [live guidance](experiments.md#live-guidance)
   for a fixed model. A hypothetical Ontario court case illustrates the
   destination. Legal warrant and the probability of success are separate
   questions.

## How will we know?

- **Does a richer account of truth unlock better methods across logics?**
  Compare each method with and without it, keeping the question fixed.
  Identify the restriction that changes, the work saved and the new cost.
- **Are the logics stronger together?** At the same total budget, compare the
  best single logic, the best small combination, all eligible logics working
  independently and the same logics sharing checked results. Only the last
  comparison isolates the value of interaction.

Give each investigation [one budget](experimental-admission.md) for every
branch, solver, model call and proof check. Measure useful checked answers
as that budget grows, including the cost of deciding where to spend it.
Challenge a shallow embedding in Isabelle/HOL after LogiKEy for combined reasoning and the strongest
qualifying specialists for each part. Keep simpler methods wherever they win.
The [experiments](experiments.md) and [catalogue tests](logic-families.md)
specify what could disprove each claim.

## Limits

The [current engine](../../README.md) supports a bounded signed rule fragment.
The wider programme specifies research, with [engineering comparisons](engineering-comparisons.md)
in support. It neither trains, fine-tunes nor adapts models. It cannot infer
a person's intent from a message or guarantee that a proof captures the
meaning of the original words.

[Architecture index](../README.md)
