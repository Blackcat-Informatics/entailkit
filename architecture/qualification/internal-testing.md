# Routine engineering verification

Keep routine tests hermetic, bounded and independent of third-party solvers. Run focused native Rust behavioral cases first. Carry forward applicable conformance fixtures with provenance and edition pins. Exercise failure classes through real production entry points. Use Rust-authored small reference enumerators for semantic properties. Do not read an entire production bundle in a routine unit test.

## Layers

| Layer | Exercise |
|---|---|
| Unit | Admission invariants, normalization, primitive checking, typed rejection and an adjacent valid case |
| Property | Alpha renaming, admissible permutation, evidence merge, numerical enclosures and lossless correspondence |
| Metamorphic | Legal graph relabeling, declaration order, equivalent readings, source-comment changes and different worker schedules |
| Integration | Prepared theory to real evaluator, checker, persistence and installed consumer |
| Internal conformance | Pinned normative fixtures, exact expected outcomes, internal regressions and fragment coverage |
| Host | ABI ownership, transfer, cancellation, limits, capability discovery and promised byte identity |

## Required checks

For a new decision procedure, generate small finite inputs including a counterexample that defeats the simplest incorrect implementation. Verify a positive certificate, corrupt it and reject the corruption. Compare resumed and uninterrupted execution. Test unsupported syntax, unavailable permissions and limits on either side of a threshold. Every denominator includes exclusions with a specific cause. A zero-case run does not qualify a feature.

For the engine's proof checker include arbitrary input truncation, incorrect rule tags, cyclic references, scope extrusion, missing occurrence edges, duplicate consumptions and foreign theory identities. Keep a valid control for each family. Compare signed deltas with fresh closure on recursive insertion and deletion.

The [workspace gates](https://github.com/Blackcat-Informatics/entailkit/blob/main/README.md) currently define `make precommit`, `make check`, `make portable` and `make test`. Retain the required hook and hosted workflow. Use narrow affected behavior checks during development. Keep expensive corpora and all external oracle work in [release certification](release-certification.md). Routine tests use committed small fixtures or deterministic local construction. They never regenerate the donor corpus.

The tests of [constructions](../calculi/datalog-and-chase.md#constructions), and those of the [regimes](../calculi/datalog-and-chase.md#entailment-regimes) that put a node inside a triple term, need the `construction-exercise` feature, which is experimental and off by default. `make test` and `make clippy-all` select it. A focused run names it:

```sh
cargo test --locked -p entailkit --features construction-exercise construction
cargo test --locked -p entailkit --features construction-exercise regimes::nested
```

Without the feature these filters select no test, so their success shows nothing about constructions.

[Architecture index](../README.md)
