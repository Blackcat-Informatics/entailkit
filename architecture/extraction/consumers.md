# Consumer impact

Qualify the path a real consumer uses. Keep data publication, hosting, product content and unrelated tracker work with their current owners. The top crate of each consumer calls EntailKit through an adapter that lives with the consumer: [PurRDF's](purrdf.md), [Isotrip's](isotrip.md) and [GMEOW's](gmeow.md).

A consumer removes its implementation of a part only under the [removal test](../migration/coordinated-cutover.md#removal-test): for each operation through its installed caller, the output of the adapter gives the same answers, independently checked proofs, and the conformance result of each case with the counts. Equal totals alone do not pass.

The document of the part names each intended difference of semantics, and the comparison states it as such. Under the [RDF and RDFS regimes](../calculi/datalog-and-chase.md#entailment-regimes), EntailKit returns the blank nodes that `rdfD1`, `rdfD1a`, `rdfs14` and `rdfs14a` create, and a literal or triple term that stands only inside a triple term gets no node unless the build has the `construction-exercise` feature.

| Consumer | Switch | Required evidence |
|---|---|---|
| PurRDF CLI, validation facade, Python, C and browser bindings | Route each reasoning and validation operation that PurRDF keeps through [its entry](purrdf.md) | The [removal test](../migration/coordinated-cutover.md#removal-test), structured stops and retained ownership |
| PurRDF SPARQL and SHACL conformance runners | Split general-query behavior from regime and rule checks | Separate denominators by edition, positive and negative fixtures |
| GMEOW pipeline and bundle assembly | Prepare one canon, reuse shared state and carry binary proof receipts | Cold and warm build evidence, coverage inventory, actual memory use and authenticated readback |
| GMEOW CLI and development CLI | Replace private compiler and reasoner calls | Installed run with no checkout, distinct refusal and execution-failure outputs |
| GMEOW browser, MCP, LSP and validation | Consume shared typed requests, interpreted expressions and diagnoses | Full-bundle import, scoped findings and paged explanations |
| GMEOW mapping, math, language, generation and competency tooling | Invoke registered engines and compare original roles and views | Three-slice tests, restored data selection and exact projection accounting |
| Isotrip conversion and exchange | Consume correspondence and RDFS reasoning through [Isotrip's adapter](isotrip.md) | Independent recovery, declared loss and missing witness rejection |
| Downstream bundle readers | Adopt coordinated revisions and artifact identities | Verify candidate and rollback images against installed readers |

GMEOW's evidence also covers these checks. After a cold production build, verify binary receipt identity and retrieval through installed bundle reads, and compare peak memory and the largest literal. Run full-bundle admission, WebAssembly validation and the installed machine consumer against the same snapshot. Keep the product's schema output and its grading of results over prepared SELECT results, and verify that prepared execution boundary.

Census official consumers using Cargo declarations, import paths, published entry points and installed artifacts. Include indirect users of PurRDF's facade. The existing [GMEOW pipeline](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/docs/GATE-AND-PIPELINE.md) owns its build sequence. No plans here transfer the producer, GTS specification, general storage operations, authentication, wallet infrastructure, unrelated geographic processing or hosting.

Validate a dependency transition by the [cutover procedure](../migration/coordinated-cutover.md). Work in the evaluation group can require coordinated changes in several consuming products. Integration entries specify behavior to preserve without relocating unrelated source.

[Architecture index](../README.md)
