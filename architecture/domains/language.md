# Linguistic interpretation

[Meaning](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/lang/design/LANG-MEANING.md) · [Runtime](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/lang/design/LANG-RUNTIME.md)

Consume a sign system, anchored material, analysis profile, supplied lexical senses, composition rules, discourse state and admissible contexts. Produce a packed forest of readings, typed semantic expressions, unresolved references, preservation judgments and evidence. Retain a raw form with unknown meaning. Never assign a default denotation to an undefined word.

## Composition

Keep surfaces, forms, senses, denotations, referents, propositions and assertions addressable independently. Preserve script, modality, orthography, direction, segmentation, literal metadata, source positions and analyzer version. A multiword predicate can occupy one argument slot. Preserve lexical ambiguity and cross-sentence coindexing.

Use typed lambda composition, generalized quantifiers and scoped discourse referents. Represent anaphora, deixis, ellipsis, tense, aspect, modality, quotation, reported attitudes, presuppositions and implicatures explicitly. A quoted statement has its own attribution. Defeasible pragmatic enrichment enters as a separate inference. Test inaccessible discourse referents and distinguish a projected presupposition from an assertion.

Store shared alternatives as choice nodes with dependencies. Evaluate common subexpressions once per compatible assignment. Prune a reading only with an exclusion reason. Expose consequences common to every covered reading and the smallest distinguishing context. Label unexpanded branches when a limit binds.

## Language exchange

Support declared prose, treebank, lexical, grammar and model-notation inputs. The caller reads their formats, through Isotrip's format surface, and fills EntailKit types. GMEOW retains vocabularies, glyph registries and dictionaries. The planned Isotrip binding handles the structural round trip of a GMN file, including GMN-0 full identity, GMN-1 compact spelling, base direction and self-description. EntailKit evaluates what was read, checks that a round-tripped structure has the same meaning, and checks operator disambiguation and repair against the selected semantic structure, under the [split of exchange and evaluation](../extraction/isotrip.md#structural-exchange-and-evaluation). Grade GMN-2 compression as a claim with explicit witness or loss. Preserve rendering, transliteration, translation and paraphrase as separate correspondences. Controlled-language verbalization needs an independent parse and comparison against the selected semantic structure. Read under a pinned notation edition, and report a reproducible reading apart from any assessment of language quality.

## Distinguishing case

“Every judge reviewed a case” admits a shared case and a case per judge. Construct two judges reviewing distinct cases. The narrow-scope existential succeeds and the wide-scope existential fails in that model. Add the shared-case evidence and re-evaluate both. Preserve disagreements between equally authoritative language versions without choosing a winner by token count or model score.

[Architecture index](../README.md)
