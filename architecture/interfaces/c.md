# C interface

Publish a versioned C header and native library over a narrow safe Rust interface. Keep generated boundary machinery isolated in host packaging and audit it separately. Require every portable Rust crate outside the [audited primitive](../execution/audited-primitives.md) packages to forbid unsafe code. Do not expose Rust layouts, references, exceptions or allocator ownership to C.

## Ownership

Use opaque context-scoped generation-checked handles for the engine, prepared theory, request, session, page, continuation, diagnostic, certificate and verification result. Constructors and successful retain operations return one owned reference. A release consumes one reference. A stale generation fails without resolving a different object. A borrowed span lasts only as long as its owning handle and its documented borrow.

Use length-delimited byte spans with explicit encodings. Check sizes and narrowing before access. Provide caller-buffer sizing and copying for persistent bytes. Model an empty span separately from an absent option. Return a status code and an owned structured diagnostic on failure. Preserve stable enum numbers and versioned structure sizes. No panic may unwind across the ABI.

## Operations

Expose `ek_abi_version`, `ek_discover`, `ek_prepare`, `ek_investigate`, `ek_advance`, `ek_cancel`, `ek_resume`, `ek_verify`, typed result and evidence accessors, `ek_retain` and `ek_release`. Query the ABI and required capabilities before allocating sessions. Make immutable data handles shareable, session advancement single-writer and cancellation independently callable. Avoid callbacks into a borrowed engine while locks are held.

Compile an installed C client against the shipped header. Advance two answers, retain the first, release its session and retrieve the retained bytes. Exercise zero-length input, changed handle generation, cancellation, an undersized output buffer and a rejected certificate. Verify the same evidence through Rust. This cutover publishes a new ABI with explicit migration guidance.

[Architecture index](../README.md)
