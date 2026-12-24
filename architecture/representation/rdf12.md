# RDF 1.2 reference representation

[RDF Concepts](https://www.w3.org/TR/2026/CRD-rdf12-concepts-20261116/) · [RDF Semantics](https://www.w3.org/TR/2026/CRD-rdf12-semantics-20261217/) · [Canonicalization profile](https://github.com/Blackcat-Informatics/purrdf/blob/main/docs/RDF12-CANON-PROFILE.md)

Provide a complete, inspectable RDF view of admitted reasoning inputs and outputs. Use PurRDF term and dataset primitives, Isotrip for formats and a versioned semantic binding for each vocabulary. Expose immutable native, borrowed dataset and checked archive views. Read fallible sources lazily, propagating a failed read as an unresolved dependency or operational failure.

## Representation invariants

- Preserve graph and blank-node scope, relative-IRI admission, literal lexical form, datatype, language and base direction. Compare RDF term identity separately from numeric value equality.
- Preserve nested triple terms, reifiers, named annotation layers and source occurrence identities. A reified proposition need not hold. Keep source reifier identity distinct from a claim record that cites it.
- Respect the selected syntax's legal term positions. Preserve a native expression that cannot be represented directly through a declared expression node and checked binding. Report an unsupported projection when no binding exists.
- Use typed argument slots, binder references and occurrence lists. Preserve repeated edges, reading dependencies and ordered premise ports through explicit occurrence resources.
- Carry exact native numbers, array layout, shape, device-independent element type, frames, units, uncertainty and provenance. Large bodies may be referenced as verified assets with a declared decoding profile.

## Profile evolution

Give each experimental concept an explicit local edition and a reversible mapping to the native IR. Use published identifiers only under their actual definitions. Admit a new RDF specification through a versioned binding, distinguishing examples, backward read tests, loss classification and identity migration. Keep stable semantic IDs where the meanings coincide. Never require the execution engine to wait for an external vocabulary release.

Pin canonicalization profile, version, presentation, hash method and corpus. Compare original and reopened data under declared byte, dataset, logical and judgment equality separately. Test unasserted nested content, equal blank labels from different documents, direction-tagged literals and distinct decimal spellings. A round trip must either preserve each promised observable or name the failed obligation.

[Architecture index](../README.md)
