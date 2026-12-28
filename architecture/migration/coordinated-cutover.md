# Coordinated cutover and rollback

This is a proposed coordinated breaking release. Each consumer's main gives up a reasoning part, part by part, once EntailKit's main holds the part with its checker and the consumer can take it. Only the coordinated breaking release of a consumer waits until every part it needs is covered. Retain its released public paths until their replacements qualify.

## Removal test

A consumer removes its implementation of a part only when, for each operation through its installed caller, the output of the adapter gives the same answers, independently checked proofs, and the conformance result of each case with the counts. Equal totals alone do not pass. PurRDF's [conformance record](https://github.com/Blackcat-Informatics/purrdf/blob/main/docs/CONFORMANCE.md) shows why: its 23 negative OWL RL cases all agree, and they consist of three decided refutations and twenty named admissions.

Compare each result after translation by the adapter. For example, [EntailKit returns generated blank nodes](../calculi/datalog-and-chase.md#entailment-regimes) while PurRDF [withholds conclusions that mention them](https://github.com/Blackcat-Informatics/purrdf/blob/main/docs/book/src/entailment.md). The adapter must preserve the answers of the installed caller. Record each intended difference in the contract of the part and in the comparison. A difference that changes an answer at the caller blocks removal.

## Prepare

- Refresh the [source inventory](../extraction/capability-traceability.md). For every affected package list its public callers, artifact readers, shipped formats, original conformance cases, licenses and pending obligations. Record imported material, revision and terms in the receiving repository's provenance record. Retain third-party notices.
- Publish the intended source and consumer contracts together. Coordinate the change in the affected trackers and the established supplier pin process. Review the [consumer map](../extraction/consumers.md) against current manifests. Keep tracker state outside maintained documents.
- Freeze candidate and rollback revisions, immutable input snapshots, supported artifact editions, reference outputs and the comparator matrix. Include GTS, RDF, GMN, proof receipts, session checkpoints and loss records.
- Qualify both reader generations against candidate and rollback data before a writer changes. Preserve a verified pre-cutover image. No irreversible rewrite may be required to retry a failed rollout.

## Supplier order

A part moves in this order, and the order repeats for each part:

1. Put independent syntax or view services that would otherwise form a reverse edge into this workspace or a `thin-rust` foundation package. No package of this workspace takes a `thin-rust` package on `main`. Where a part adds one under the [dependency rule](../dependency-graph.md#external-edges), publish it first. Check the published packages with no consumer crate in their graph.
2. Land the part on EntailKit's main with its checker and qualify it.
3. Publish the library crates of the workspace as one version when a consumer is ready to switch a part. One version carries every part that is ready, and a part that no consumer is ready to take waits for the next version.
4. Switch that part in the top crate of each consumer that holds it, through [its adapter](../extraction/consumers.md), and remove the consumer's own implementation of the part from its main when it passes the [removal test](#removal-test). PurRDF and Isotrip publish their own crates, and the registry takes no crate that depends on a Git revision, so a release of either depends on a published version. Between two of its releases PurRDF may pin EntailKit's main, and GMEOW may pin it until a version exists. A development pin names an exact revision of EntailKit’s `main`. Adopt the designated pin-group revisions in their coordinated window.

The coordinated release of a consumer follows when every part it needs has moved:

1. Qualify Isotrip format and reconstruction behavior. Move the GMEOW producer, bundle readers and installed tools onto the same published version.
2. Execute installed CLI, Python, C, browser and Node scenarios. Verify GMEOW outside its source checkout and test independently delivered proof bodies. Confirm the production graph contains no external solver or old evaluation package.
3. Publish the coordinated releases and migration guide. Remove superseded owner paths and stale compatibility entries. Recompute versioned derived products where required without relabeling an older proof.

## Decision and recovery

Stop on a broken pin, record loss, mismatched scope, unchecked result, unexplained conformance change, missing consumer or failed mandatory release check. Restore the complete matching set of readers, products and verified prior artifacts. Never reuse candidate cache state after rollback. Keep the failed evidence for diagnosis.

Monitor reported unsupported fragments, admission failures, coverage, resource stops, stale evidence, memory and resumed sessions by operation and artifact edition. Compare with the qualified baseline and separate new semantic capabilities from regressions. Do not log sensitive premises or document bodies. A completed release requires an independent replay of a persisted judgment and the [release evidence package](../qualification/release-certification.md).

[Architecture index](../README.md)
