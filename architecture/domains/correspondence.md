# Correspondence, preservation and recovery

[Source calculus](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/logic/design/LOGIC-CORRESPONDENCE.md) · [Exchange consumer](../extraction/isotrip.md)

Compile typed source and view theories, environments, admissible instances, a forward leg, an optional update leg, initial-state policy, complement schema, comparison, effects, caveats and standpoint. Keep mapping declarations and law metadata outside object closure.

Support isomorphism, section or retraction, well-behaved lens, lossy lens, prism, affine correspondence and commitment-shifting bridge. Treat these as declared claim classes. A link between names cannot justify satisfaction preservation. A prism covers a selected sum variant. An affine correspondence covers a shared component. Neither guarantees total reconstruction.

## Separate law domains

| Law | Check | Exercise |
|---|---|---|
| GetPut | `put(get(s), s) = s` | An admitted nonempty prior |
| PutGet | `get(put(v,s)) = v` | An independently edited admitted view |
| PutPut | `put(v₂,put(v₁,s)) = put(v₂,s)` | Two successive independent edits |
| SectionLaw | `put(get⁺(s),s₀) = s` | Augmented output, delivered complement and declared initial state |

A mnemomorphic mapping retains enough witness information to distinguish sources in the same fiber. For `get(x,y) = x` and `put(v,(x,y)) = (v,y)`, successful updates do not recover y from x alone. Test missing, stale and corrupt complements and two sources with the same visible view. A reverse search yields candidate preimages with their own evidence.

## Reverse search

Fix the admissible source family, the selected forward relation and the
observable comparison. A candidate source needs a checked forward witness
that matches the view. To exclude a candidate, establish that no admitted
forward result matches. A record that a field was dropped supplies no
constraint on its value. A validated complement, a source invariant or a
directional preservation law can supply one. Bind each to the applicable
source, mapping edition and context.

Test a view that reports a positive sign whenever support exists and omits
opposition. Both supported-only and contested sources can produce the same
view. Require a distinct law for preservation and reflection of either
sign. A completed reverse search must cover the permitted sources even
when several share one view. Keep the evidence for this claim separate
from update and recovery laws.

## Composition

Check endpoint signatures, compatibility, occurrence identity, dependencies, legal effects and the law premises of both legs. Propagate determinacy, confidence, evidence strength, weight, probability and preservation separately. A refutation defeats a composite claim that requires that law. An unresolved required law leaves it open. Preserve all source loss references. Require independent proof for any stronger composite property.

For finite standpoint-indexed theory presentations, check common apex, embeddings, commuting square, injections and factorization within the selected category. Keep a general theory pushout outside that result. Support GLAV-style data exchange and certain answers only for an explicitly certified mapping fragment.

## Consumers

Generate SSSOM, EDOAL, FnO, SPARQL, OAEI, OWL, validation and mathematical views from the same declarations. Include Common Logic, BFO, gUFO and LOZE with declared commitments. For LOZE retain a contradictory social-membership attribution alongside a scoped operational reading. For BFO distinguish term coverage, model satisfaction, query preservation and reflection over the selected signature.

Exercise the openEHR blood-pressure profile with a real prior, two editable magnitudes and preserved labels, order, frame and provenance. Exercise the bounded `rchops21` fixture with six cycles and thirty positions, guards, freshness, alternatives, compensation and skeleton recovery. A recovered prescription supplies no evidence an action occurred.

[Architecture index](../README.md)
