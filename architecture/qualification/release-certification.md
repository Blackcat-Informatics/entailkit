# Independent release certification

Build a separate release-only verification harness outside every shipping dependency path. It takes a frozen candidate, resolved dependency graph, admitted standards editions, corpus and expected evidence manifest. Run the normal internal checks first. External solvers, benchmark peers and independent proof tools are permitted only here for verification.

## Candidate comparators

| Domain | Independent evidence candidates |
|---|---|
| Prolog and Datalog | SWI-Prolog, Scryer Prolog, GNU Prolog, Soufflé and Nemo on declared intersections |
| RDF, shapes and OWL | Apache Jena, RDF4J, an independent OWL reasoner and SHACL or ShEx implementations matching the pinned editions |
| First- and higher-order | Vampire, E, finite model finders, Isabelle/HOL, Leo-III and Zipperposition |
| SAT, SMT and model semantics | CaDiCaL, cvc5, Z3, certificate checkers and clingo |
| Temporal and probabilistic | PRISM, Storm and independent exact finite references |
| Mathematical | Lean with Mathlib, SageMath, SymPy and validated numerical libraries |
| Language and specialized mappings | Independently supplied gold readings, controlled reversals, dialect validators and pinned openEHR examples |

Pin versions, licenses, supported fragments, input transformations, expected dispositions and resource budgets before the run. The list identifies candidates for evaluation. Require each claimed comparison to have a real executable and compatible semantics. When a specialized semantics has no comparator, publish a separate independent formal check or finite exhaustive scope and limit the claim accordingly.

## Protocol

1. Build and identify the exact release binaries and artifacts. Check that routine and production graphs have no path to the verification harness.
2. Materialize the selected benchmark once. Send the same admitted problem to each comparator. Preserve source maps, equality, closure, world, precision and resource assumptions.
3. Collect results, full coverage, measurable work, failures and independent witnesses. Import external evidence only inside qualification. Recheck any imported proof or model through its exact verified translation. A text verdict establishes no internal theorem.
4. Classify disagreement as semantic difference, encoding loss, resource exhaustion, unsupported fragment, invalid evidence, engine defect or unresolved. Preserve minimal replay inputs. Agreement by majority cannot settle a logical dispute.
5. Run cold producer and installed consumer checks, portability-specific evidence and scale workloads. Reopen emitted artifacts in a clean invocation. Verify candidate and rollback readers.
6. Package an immutable release manifest binding build, tools, corpora, grades, resource measurements, checked artifacts, differences and limitations. Block claims with missing mandatory evidence, unaccounted skips, unexpected outcomes, unsound certificates or unresolved disagreement inside the claimed scope.

Publish coverage per operation, fragment, host and edition. Separate tested instances, exhaustive finite checks and general proof. A new positive result against a known failing case triggers review and a reduction of the exclusion ledger. Never silently accept a changed denominator.

[Architecture index](../README.md)
