# Audited primitives

Unsafe code enters the workspace only under this contract. An audited primitive is a pure function over slices whose native form may use run-time CPU dispatch and explicit vector instructions. Its safe definition decides the result. The thresholds below are proposals that the [research programme](../research/research-programme.md) confirms by experiment. The [algorithm comparisons](../research/algorithm-comparisons.md) hold the published measurements.

## Shape

Write the safe definition first, in the package that consumes it. That package forbids unsafe code and is a complete engine without the primitive. The safe definition is the path on WebAssembly and on any host that grants nothing, and it is the oracle for every native form.

Put native forms in an audited package. No reasoning library depends on it. The host passes a primitive set to the engine as it passes any other capability, and the default set is the safe one. Select a form once per batch. Name the primitive set that ran in the evidence of a result. Withdrawing the grant leaves a complete engine with the same results.

Keep the audited package out of the kernel. The dependency closure of `kernel` must contain no audited package. The first audited package adds that check to the policy tool. A host that needs isolation from a fault in a primitive runs the check in a separate process or instance.

## Unsafe surface

Keep the unsafe surface minimal and local.

- A safe function that carries a target feature is callable without unsafe only from a caller that enables the same features. Run-time dispatch therefore needs one unsafe call after feature detection. Generate the detection and the callee's feature attribute from one feature list, so the two cannot diverge.
- Value operations on vectors are safe inside such a function. Operations that take pointers are not: loads, stores, gathers and prefetch. Where a vector built from array elements compiles to one load, write the form with value operations alone, so the dispatch call is its only unsafe operation. Otherwise use one shared pair of array load and store wrappers.
- Keep any table of unsafe function pointers inside the audited package, behind safe entry points that the engine calls.
- Expose no unsafe signature and no raw pointer in the public interface. Allocate nothing and hold no capability.
- Unchecked indexing, uninitialised output buffers and prefetch each need their own admission.

Pointer-tagged cells, intrusive structures and custom global allocation have no leaf form with a safe definition. They stay out. Memory mapping and the global allocator belong to the host.

## Admission

A native form alters no work count. Judge it in retired instructions and cycles under the controlled conditions of the [measurement protocol](../qualification/benchmarks.md).

1. Name one consumer and its calling operator.
2. Measure link-time, profile-guided and post-link optimization of the host binary first. They need no unsafe code.
3. Measure the safe definition shaped to vectorize, and confirm from the emitted instructions that it does.
4. Admit the native form when it cuts the cycles of the calling operator by at least 1.2 times against the safe definition at identical bytes and work counts. Record the end-to-end change beside it. Refuse a form that does not reach the threshold.
5. Admit a vector width per microarchitecture by measurement. A wider form can lose to a narrower one on hardware that lacks the instructions or lowers its clock to run them.

Try candidates in the order of their reported gain: block unpacking and decoding, sorted-set intersection, then filtering. Try prefetched probing only after sorted probe batches are measured in safe code. Admit unchecked indexing only where the inner loop of the safe definition keeps a bounds check after reslicing, and by the same threshold. The surveyed sources report no gain for uninitialised buffers or raw arenas, so neither is a candidate.

## Assurance

Admit no form before all of these hold.

- Its results are byte-identical to the safe definition, exhaustively at small sizes and by generated cases across every length from zero to two blocks, every alignment and every microarchitecture level. Differential testing against the safe definition is the primary assurance.
- It runs clean under an undefined-behaviour interpreter. A form the interpreter cannot execute is admitted only when its sole unsafe operation is the dispatch call.
- It runs clean under the memory sanitizers. The interpreter and the sanitizers are qualification tools. The source builds on stable Rust without them.
- Every unsafe block has a stated invariant, a safety comment and a ledger entry that names the test defending it.
- A seeded fault in length, tail handling, alignment, overlap or dispatched feature is caught by the differential corpus or the interpreter.

## Enforcement

The workspace lint table and the policy tool forbid unsafe code in every package until the first audited primitive lands with its caller. That change adds an allowlist of audited packages to the policy tool, a lint table equal to the workspace table except that unsafe code is denied by default and allowed per block with a reason, the closure check for `kernel` and a tool test for each rule.

A native form written with explicit vector instructions is a seam. When portable vector types reach stable Rust, rewrite the form with them and shrink its unsafe surface to the dispatch call.

[Architecture index](../README.md)
