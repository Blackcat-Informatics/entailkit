# Isotrip integration

[Rust components](https://github.com/Blackcat-Informatics/isotrip/blob/main/crates/README.md) · [Operation contract](https://github.com/Blackcat-Informatics/isotrip/blob/main/docs/capabilities/README.md) · [Current correspondence consumer](https://github.com/Blackcat-Informatics/isotrip/blob/main/crates/isotrip-convert/src/plan.rs)

## Two dependency directions

Consume Isotrip format readers, writers, wire envelopes, logical units, profiles, conversion and loss reporting through the upper `entailkit-isotrip` adapter. Host capabilities supply files and streams. Provide the lower `entailkit-correspondence` and `entailkit-entailment` libraries to `isotrip-convert`. No lower package can import Isotrip conversion, either facade or a product that imports them.

The current field mapper uses PurRDF Datalog options and RDFS materialization. Port it to the lower API. Retain exact-property precedence, the selected default graph, malformed declaration failures and rejection of missing or ambiguous inferred matches. Test two inferred matches with an exact match present, then remove the exact match. Preserve the caller's limits and cancellation.

## Exchange

1. Open a declared logical unit containing the explicit RDF dataset and ordered assets. Preserve media, source bytes, dependencies, profiles and expansion ownership.
2. Bind scope, direction, selected comparisons, allowable methods, waivers and reference data. Resolve only supplied or authorized dependencies.
3. Execute typed correspondence analysis. Compare potential contractual losses, predicted losses for this instance and observed results separately.
4. Stage converted output, witnesses, occurrence ledger and reasoning receipts. Honor backpressure and invalidate all provisional output on abort.
5. Reopen and recover using only delivered products and authorized context. Compare with the source after reconstruction. Commit once after verification and sink acceptance.

Keep byte equality, unit equality, value equality and satisfaction preservation independent. Test CSV to ordered JSON with missing fields, exact scale and complements. Test a climate quantity with identical decimal digits but different frames, provenance or measurement methods. Check the [GMEOW interchange vocabulary](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/core/interchange/docs.md) against the same observations.

[Architecture index](../README.md)
