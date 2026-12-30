<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Provenance

## Brand artwork

The [logo and sharing card](docs/BRAND.md) adapt the cat and layout from the
[isotrip logo](https://github.com/Blackcat-Informatics/isotrip/blob/ed3504c5fec53d6925d798449a763dfb4c53cb76/docs/isotrip-logo.svg)
and [sharing card](https://github.com/Blackcat-Informatics/isotrip/blob/ed3504c5fec53d6925d798449a763dfb4c53cb76/docs/social-preview.svg).
The SVGs and rendered PNG retain the source terms, © 2026 Blackcat Informatics® Inc.,
`MIT OR Apache-2.0 OR MulanPSL-2.0`. See the [licensing guide](LICENSING.md#code)
for the license texts.

## Imported data

| Material | Origin and revision | Terms |
| --- | --- | --- |
| [`subtree-Q34379.txt`](measurements/withdrawal-regimes/subtree-Q34379.txt), a slice of the classes below musical instrument with their subclass and instance statements | [Wikidata](https://www.wikidata.org/wiki/Wikidata:Licensing), read from the mirror at `https://qlever.dev/api/wikidata` on 2026-12-25 by the queries that the file states | CC0-1.0 |
| The entailment patterns and axiomatic triples of RDF and RDFS, stated as tables in [`rules.rs`](crates/entailkit-entailment/src/rules.rs) | [RDF 1.2 Semantics](https://www.w3.org/TR/2026/CRD-rdf12-semantics-20261217/), W3C Candidate Recommendation Draft of 17 December 2026, sections 8, 8.1.1, 9 and 9.2.1, © 2004-2026 World Wide Web Consortium | [W3C Software and Document License, 2023 version](LICENSES/W3C-20230101.txt), published at `https://www.w3.org/copyright/software-license-2023/`. The `entailkit-entailment` package ships the text as `LICENSE-W3C`. |
| The list of supported datatypes, adapted as a Rust enumeration in [the datatype theory](crates/entailkit-theories/src/lib.rs) | [PurRDF datatype table](https://github.com/Blackcat-Informatics/purrdf/blob/438a0bf07b62b082e4623c0e851272e95d39afa8/crates/entail/src/calculus/dt.rs#L94-L127), © 2026 Blackcat Informatics® Inc. | `MIT OR Apache-2.0 OR MulanPSL-2.0`. The value procedures are local to EntailKit. |
| The [datatype vocabulary](crates/entailkit-theories/src/lib.rs), [rules of D](crates/entailkit-entailment/src/rules.rs) and [OWL RL rules](crates/entailkit-entailment/src/rules/rl.rs) | [OWL 2 Profiles](https://www.w3.org/TR/2012/REC-owl2-profiles-20121211/), sections 4.2.1 and 4.3, Tables 4 to 9, © 2012 W3C® (MIT, ERCIM, Keio), All Rights Reserved | [W3C Software and Document License](LICENSES/W3C-20230101.txt). Both packages ship this text as `LICENSE-W3C`. |

## Other material

All other material in this repository is first-party and follows the
[licensing guide](LICENSING.md). The license texts are unmodified copies
from their publishers.

When importing code, data or a test fixture from another source, add a
row to a table in this document. State the material, its origin and
revision, and its terms. Keep the original notices with the imported
files.
