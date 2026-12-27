# Isotrip integration

[Rust components](https://github.com/Blackcat-Informatics/isotrip/blob/main/crates/README.md) · [Operation contract](https://github.com/Blackcat-Informatics/isotrip/blob/main/docs/capabilities/README.md) · [Current correspondence consumer](https://github.com/Blackcat-Informatics/isotrip/blob/main/crates/isotrip-convert/src/plan.rs)

## Isotrip's adapter

The adapter lives in Isotrip and reaches EntailKit across [the border](../representation/rdf12.md#the-border). It does the following:

- Adapt logical units, losses and source assets for interchange between Isotrip and EntailKit types, over the RDF views and correspondence libraries.
- Use Isotrip's format readers, writers, wire envelopes, logical units, profiles, conversion and loss reporting. Host capabilities supply files and streams.
- Keep file codecs in Isotrip's format crates and hold no copy of them.
- Give `isotrip-convert` the `entailkit-correspondence` and `entailkit-entailment` libraries.
- Reopen a unit with an independently verified complement. This accepts the adapter.

The current field mapper uses PurRDF Datalog options and RDFS materialization. Port it to the EntailKit API. Retain exact-property precedence, the selected default graph, malformed declaration failures and rejection of missing or ambiguous inferred matches. Test two inferred matches with an exact match present, then remove the exact match. Preserve the caller's limits and cancellation.

## Structural exchange and evaluation

Structural exchange and codecs belong to Isotrip. Evaluation and proof belong to EntailKit. Isotrip's [interchange architecture](https://github.com/Blackcat-Informatics/isotrip/blob/main/docs/architecture/README.md) governs the format boundary. The rows below state the integration behavior that EntailKit requires at that boundary.

| Input | Isotrip | EntailKit |
|---|---|---|
| R expressions, ONNX graphs and proof artifacts | Read them as data, lift their structure into typed values, write them and compare reopened structures. Run no program, evaluate no model and verify no proof. Imported syntax keeps its evidence grade. | Evaluate the lifted structure. Prove or check that it has the same meaning as its source. |
| GMN notation | Read and write it under its pinned dialect, codebook, glyph and vocabulary dependencies, including the structural round trip of a file. | Evaluate what was read. Prove or check that a round-tripped structure has the same meaning. |

## Exchange

1. Open a declared logical unit containing the explicit RDF dataset and ordered assets. Preserve media, source bytes, dependencies, profiles and expansion ownership.
2. Bind scope, direction, selected comparisons, allowable methods, waivers and reference data. Resolve only supplied or authorized dependencies.
3. Execute typed correspondence analysis. Compare potential contractual losses, predicted losses for this instance and observed results separately.
4. Stage converted output, witnesses, occurrence ledger and reasoning receipts. Honor backpressure and invalidate all provisional output on abort.
5. Reopen and recover using only delivered products and authorized context. Compare with the source after reconstruction. Commit once after verification and sink acceptance.

Keep byte equality, unit equality, value equality and satisfaction preservation independent. Test CSV to ordered JSON with missing fields, exact scale and complements. Test a climate quantity with identical decimal digits but different frames, provenance or measurement methods. Check the [GMEOW interchange vocabulary](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/core/interchange/docs.md) against the same observations.

[Architecture index](../README.md)
