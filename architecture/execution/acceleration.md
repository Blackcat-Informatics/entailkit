# Accelerator contracts

The CPU implementation defines the reference semantics and provides the checker. Rust controls device admission, kernel selection, transfer, bounded scheduling and evidence verification. Keep drivers and device lifecycle outside portable libraries. A caller can require a device, allow eligible alternatives or select CPU only.

## Work admission

A batch binds operation, implementation edition, input identity, shapes, layout, numeric domain, precision, work and memory limits, cancellation and required witness. Check size calculations before allocating. Account host staging, device buffers, transfer and CPU verification. Device memory limits are separate from host limits.

| Candidate | Acceptance |
|---|---|
| Bitmap filtering, joins and sparse membership | Check selected rows and coverage against admitted partitions. Recompute if no cheaper coverage argument exists. |
| Dense or sparse tensor and Clifford products | Recompute exact blocks or verify sufficient exact certificates. Reject incompatible metrics and incomplete sparse coverage. |
| Numerical search and model discovery | Verify substitutions, model domains and equations independently. Preserve approximate observations as such. |
| Neural ranking | Validate the chosen symbolic action. Keep score and model provenance outside proof validity. |
| Batched proof reduction | Check each resulting interface and reduction witness. |

A sampled spot check cannot establish a universal equality. For floating-point answers require outward error bounds for any decisive inequality. Treat intervals crossing the threshold as unresolved. On device loss, invalidate incomplete batches and record the event. Resume on CPU only when already permitted and affordable. Fail closed on corrupt evidence.

Measure transfers, replay, work, retained bytes and confirmed answers together. Promote a kernel only when the verified workload benefits. Test corrupted output, changed dimensions, deterministic final ordering and a device interruption halfway through a batch.

[Architecture index](../README.md)
