# RDF 1.2 reference representation

[RDF Concepts](https://www.w3.org/TR/2026/CRD-rdf12-concepts-20261116/) · [RDF Semantics](https://www.w3.org/TR/2026/CRD-rdf12-semantics-20261217/) · [Canonicalization profile](https://github.com/Blackcat-Informatics/purrdf/blob/main/docs/RDF12-CANON-PROFILE.md)

Provide a complete, inspectable RDF view of admitted reasoning inputs and outputs. Take terms across [the border](#the-border) and read each vocabulary through a versioned semantic binding. Parsing and file formats stay with the caller. Expose immutable native, borrowed dataset and checked archive views. Read fallible sources lazily, propagating a failed read as an unresolved dependency or operational failure.

## The border

EntailKit takes no PurRDF, Isotrip or GMEOW crate. It stands below every consumer and publishes first. The top crate of each consumer calls EntailKit, and the adapter that translates for it lives with the consumer.

Terms cross the border as EntailKit's own types or as a borrowed view that the caller fills. A native caller states a typed draft. A graph caller fills `Triple` values over `Term`, which is an identifier, a blank node, a `Literal` of lexical form, datatype, language and base direction, or a reference to a triple term. A `Binding` with its `Relation` entries gives the identifiers their meaning in a draft that declares the relations, types and scopes. The view borrows the text of the caller and copies none of it.

`Engine::materialize` takes the same `Triple` values with no binding, because an [entailment regime](../calculi/datalog-and-chase.md#entailment-regimes) reads every predicate. Its output is a `Triples` value. It owns the labels of the blank nodes that are subjects or objects, those of the graph and those that a rule created, and it yields `Triple` values that borrow from it, from the graph and from the vocabulary. With the `construction-exercise` feature a term can also be a `Built` value: a triple term of the graph with a created blank node in place of the object at a depth. It is equal to the triple term that it states, and a caller can pass it as input. A build without the feature has no such term. A created blank node has a label that the graph does not hold, also not inside a triple term. The label is scoped to that output. Reading names each distinct term once by a copy of its content, and no output is parsed from text.

The caller builds one `Triple` for each triple it passes and holds each triple term it refers to. Reading then does this work:

- For each triple, search the predicate bindings by text: once when its subject is a literal or a triple term and twice otherwise, and once more for a reifying triple, for the predicate of its triple term. For a scope annotation, search the scope bindings by text twice. Record the reifiers and their scope annotations in ordered sets.
- For each triple that states a relation, and each reifying triple, search for both individuals by identifier and type, add an application term to the draft and add a claim that holds its own copy of the source name. A reifying triple adds one claim for each scope that annotates its reifier, or one quoted claim.
- For each distinct identifier at each type it is read at, copy its text into the draft once as a symbol name and add one constant.

Limits cross the border as a `ResourceEnvelope` under a host grant, and the stop signal as a `Cancellation`. An adapter maps the controls of its consumer onto them. A size limit at admission rejects input that exceeds it. A refused step reservation reports the exhausted bound. Cancellation reports a typed stop. A stopped result is incomplete. [The envelope contract](../contracts/envelopes.md) states which quantities the envelope limits. No operation runs work in parallel, and a result depends on no worker count.

Evidence crosses the border as a typed value with content identities of this workspace. It has no serialized form. The engine reads no proof or certificate in the stored format of a consumer. A consumer that keeps records in its earlier format keeps its own checker for them, and a translation of new evidence into another format belongs to the adapter and is qualified by the consumer.

Both ways keep the rule above. Two of these copies are avoidable and leave before the interface is fixed: the reader then interns the source name once for all claims and the text of an identifier once for all the types it is read at. A measurement then compares the borrowed view with direct interned input at one million and at ten million triples, in time and in peak memory, and chooses between them.

Each side keeps its own identity digests. EntailKit's are SHA-256. The entry of a consumer can compute its own digest over an EntailKit proof.

## Representation invariants

- Preserve graph and blank-node scope, relative-IRI admission, literal lexical form, datatype, language and base direction. Compare RDF term identity separately from numeric value equality.
- Preserve nested triple terms, reifiers, named annotation layers and source occurrence identities. A reified proposition need not hold. Keep source reifier identity distinct from a claim record that cites it.
- Respect the selected syntax's legal term positions. Preserve a native expression that cannot be represented directly through a declared expression node and checked binding. Report an unsupported projection when no binding exists.
- Use typed argument slots, binder references and occurrence lists. Preserve repeated edges, reading dependencies and ordered premise ports through explicit occurrence resources.
- Carry exact native numbers, array layout, shape, device-independent element type, frames, units, uncertainty and provenance. Large bodies may be referenced as verified assets with a declared decoding profile.

## Reading a graph

Read a graph through a binding that the caller supplies. The binding names the relation each predicate states, the predicate that links a reifier to its triple term, the predicate that annotates a reifier with a scope, the scope each annotation names, the scope of the graph and the source its claims cite. Hold no built-in vocabulary. Borrow the terms of the caller.

- A triple of the graph whose predicate states a relation is a claim asserted in the scope of the graph.
- A triple term asserts nothing by being a term. A reifier with no scope annotation leaves its triple term quoted in the scope of the graph, and a quoted claim is never a premise.
- A reifier annotated with scopes asserts its triple term in those scopes and in no other. The order of the annotation and the reifying triple does not matter.
- A predicate with no binding and a predicate with more than one binding are each rejected with a diagnostic that names the triple. An operand that the reading does not cover, a reifying triple with no triple term, an annotation that names no bound scope and an annotation of a subject that reifies nothing are rejected the same way. Never drop a triple in silence.

The reading produces the typed theory a native caller states. The order of the triples does not change that theory.

## Profile evolution

Give each experimental concept an explicit local edition and a reversible mapping to the native IR. Use published identifiers only under their actual definitions. Admit a new RDF specification through a versioned binding, distinguishing examples, backward read tests, loss classification and identity migration. Keep stable semantic IDs where the meanings coincide. Never require the execution engine to wait for an external vocabulary release.

Pin canonicalization profile, version, presentation, hash method and corpus. Compare original and reopened data under declared byte, dataset, logical and judgment equality separately. Test unasserted nested content, equal blank labels from different documents, direction-tagged literals and distinct decimal spellings. A round trip must either preserve each promised observable or name the failed obligation.

[Architecture index](../README.md)
