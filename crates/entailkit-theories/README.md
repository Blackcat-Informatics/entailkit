<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit datatype theory

This crate supplies value identity and membership for the datatype map
of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme).
It takes a datatype and a lexical form and borrows the original text
when possible. The caller keeps the RDF term. Reserve
`Datatype::value_bytes` before reading it. Release those bytes when the
read fails or the value is dropped.

`Value::read` distinguishes a value, an ill-typed literal and a form
outside the supported fragment. `Value::member` checks a data value
against a type. For example, decimal `1.0` belongs to the integer value
space even though the spelling `1.0` is invalid for an integer.

`representatives` returns the first input index of each value. An error from
the check before a comparison stops the merge and returns no indices. The
storage order respects [OWL 2 value identity](https://www.w3.org/TR/2012/REC-owl2-syntax-20121211/#Datatype_Maps).
Different floating zeros and different time zone offsets remain distinct.
The order has no meaning for facets or comparisons in queries.

The crate uses `no_std` with `alloc` and reports the reason for a failed
read through `StructuredError` from `thin-rust-error`.
The crate computes value decisions alone. It neither materializes a graph
nor decides consistency.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).

The datatype list follows [OWL 2 Profiles](https://www.w3.org/TR/2012/REC-owl2-profiles-20121211/),
© 2012 W3C® (MIT, ERCIM, Keio), All Rights Reserved. The package ships
the W3C Software and Document License as `LICENSE-W3C`.
