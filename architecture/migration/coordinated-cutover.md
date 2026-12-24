# Coordinated cutover and rollback

This is a proposed coordinated breaking release. Retain the installed public paths until their replacements qualify. Keep the overlap inside the migration exercise. Remove duplicate production implementations at cutover.

## Prepare

- Refresh the [source inventory](../extraction/capability-traceability.md). For every affected package list its public callers, artifact readers, shipped formats, original conformance cases, licenses and pending obligations. Record imported material, revision and terms in the receiving repository's provenance record. Retain third-party notices.
- Publish the intended source and consumer contracts together. Coordinate the change in the affected trackers and the established supplier pin process. Review the [consumer map](../extraction/consumers.md) against current manifests. Keep tracker state outside maintained documents.
- Freeze candidate and rollback revisions, immutable input snapshots, supported artifact editions, reference outputs and the comparator matrix. Include GTS, RDF, GMN, proof receipts, session checkpoints and loss records.
- Qualify both reader generations against candidate and rollback data before a writer changes. Preserve a verified pre-cutover image. No irreversible rewrite may be required to retry a failed rollout.

## Supplier order

1. Fix the PurRDF foundation and general query versions. Extract independent syntax or view services that would otherwise form a reverse edge. Check published packages without depending on either umbrella.
2. Build the EntailKit native layers and low-level RDF, reasoning and correspondence libraries against those versions.
3. Change Isotrip conversion and the PurRDF product consumers to the lower packages. Qualify Isotrip format and reconstruction behavior.
4. Build the upper Isotrip adapter, public EntailKit products and GMEOW bindings. Move the GMEOW producer, bundle readers and installed tools onto the same supplier set. Adopt the designated pin-group revisions in their coordinated window.
5. Execute installed CLI, Python, C, browser and Node scenarios. Verify GMEOW outside its source checkout and test independently delivered proof bodies. Confirm the production graph contains no external solver or old evaluation package.
6. Publish the coordinated revisions and migration guide. Remove superseded owner paths and stale compatibility entries. Recompute versioned derived products where required without relabeling an older proof.

## Decision and recovery

Stop on a broken pin, record loss, mismatched scope, unchecked result, unexplained conformance change, missing consumer or failed mandatory release check. Restore the complete matching set of readers, products and verified prior artifacts. Never reuse candidate cache state after rollback. Keep the failed evidence for diagnosis.

Monitor reported unsupported fragments, admission failures, coverage, resource stops, stale evidence, memory and resumed sessions by operation and artifact edition. Compare with the qualified baseline and separate new semantic capabilities from regressions. Do not log sensitive premises or document bodies. A completed release requires an independent replay of a persisted judgment and the [release evidence package](../qualification/release-certification.md).

[Architecture index](../README.md)
