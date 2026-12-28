# API migration guide

The public cutover replaces the transferred APIs. Preserve required artifact formats, caller capabilities, semantic distinctions and structured refusals. Avoid a second long-lived interface or a duplicate solver. The following destinations are proposed operation families.

| Existing call or surface | Destination | Migration rule |
|---|---|---|
| PurRDF `seminaive::EvalOptions` and evaluation | Datalog preparation, envelope and retained session | Map all ceilings, never-derive guards and provenance requirements. Require complete coverage before returning a full closure. |
| `EvaluationSession` and `ChaseSession` | Governed session and typed continuation | Preserve committed positive prefixes, certificate scope, schedule and source identity. |
| `resolve_fol` and derivation checks | Tabled resolution and independent kernel | Declare the answer discipline and retain aliases, fresh scopes and residuals. |
| `materialize_with`, `calculus_program` and DL services | Entailment regime operations | Select regime-specific inputs. Move clash and datatype witnesses with the result. |
| `explain_conclusion` and `ExplanationSession` | Prepared evidence inspection | Bind to snapshot and distinguish a derivation, irreducible justification and smallest justification. |
| SHACL rules, ShEx and validation facades | Schema preparation and validation requests | Preserve focus, target order, recursion policy, severity and failure class. |
| SPARQL regime calls | The planned `sparql` package answers patterns under an entailment regime. | Call it from the [`reasoning` module of PurRDF’s top crate](../extraction/purrdf.md#purrdfs-adapter) for Simple, RDF and RDFS. General parsing and multiset evaluation stay in PurRDF. |
| GMEOW `reason_all`, `reason_all_budgeted` and selected theories | Source selection and investigation | Account for every semantic unit and bind the contract to the result. |
| GMEOW `prove`, `reason-verify`, program execution and reasoning WASM | Shared proof, countermodel, coverage and verification operations | Preserve native evaluation without an external engine. Keep independently verified export as a release concern. |
| GMEOW language, math and correspondence entry points | Typed interpretation, calculation and mapping requests | Retain vocabulary scope, original argument roles, recovery domains and artifacts. |
| Isotrip `correspond` | [Isotrip's adapter](../extraction/isotrip.md) over the correspondence and RDFS libraries | Preserve exact matches, ambiguity refusal and graph selection. |

## Client migration

Replace bare boolean and binding checks with a match on admission, evaluation, completeness, preservation, information and payload. For a complete-only caller, require the exact necessary coverage or return a typed incomplete error. A consumer prepared to use partial results can page checked facts and explicitly resume. Never turn an unfinished result into an empty answer set.

Rust uses retained typed values. C migrates to a new ABI and opaque handles. TypeScript selects the browser or native Node loader. Preserve current Python iteration, cancellation, diagnostics and structured term access through the affected product bindings. Keep CLI file inputs and machine-readable verdict capabilities with a documented replacement command map. Differentiate successful decision, negative decision, valid undecided request, malformed input and execution failure. Reserve machine detail for the structured payload.

Rebuild compiled caches against the new engine. Reopen prior durable formats using their original profiles and verify before importing evidence. If an old continuation cannot carry sufficient identity, return an explicit restart requirement with the necessary source selection.

[Architecture index](../README.md)
