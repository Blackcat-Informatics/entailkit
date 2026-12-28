# Mathematical evaluation

[Mathematical grounding](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/math/docs.md) · [Runtime](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/math/design/MATHEMATICS-RUNTIME.md)

The mathematical evaluator receives the same proof, envelope, continuation and explanation interfaces as linguistic evaluation. A callable declares input and output domains, binding modes, exactness, required hypotheses, dimensions, effects, computational limits and verification procedure. Validate every supplied argument and residual. Preserve observed outcomes as attributed evaluations.

## Procedure families

| Domain | First procedures and extensions |
|---|---|
| Numbers and sets | Reuse arbitrary integers and exact decimals. Add reduced rationals, isolating intervals for algebraic numbers, finite set operations and checked membership definitions. |
| Algebra | Evaluate finite structures, polynomial normal forms, declared homomorphism laws, group actions, Lie and root-system identities and noncommutative rewrites with side conditions. |
| Linear systems | Dense and sparse matrices, bilinear forms, rank, exact elimination, tensor contraction, decomposition witnesses and residual bounds. Pin basis order, dimensions and pairing. |
| Analysis | Symbolic derivatives, primitives with derivative checks, definite integrals with domain conditions, convergence witnesses and certified enclosures. |
| Geometry and topology | Coordinate charts, metrics, differential forms, chain complexes, homology, cohomology, adjoints and Hodge decompositions. |
| Probability and statistics | Measures, conditioning, independence, estimators and uncertainty. Keep sample, population, fit specification, coefficient target, diagnostic and inference separate. |
| Interpreted artifacts | Evaluate the typed structures that Isotrip lifts from admitted R expressions, ONNX graphs and proof artifacts. Check that each lifted structure has the same meaning as its source, including response roles and residual requests. Evaluation does not execute an arbitrary source program. The [split of exchange and evaluation](../extraction/isotrip.md#structural-exchange-and-evaluation) governs. |

Retain the bounded `math-exact-decimal-v1` contract. Test seven divided by two, a nonterminating decimal, duplicate bindings and an omitted dimension. Never round an exact result implicitly. Widen through distinct versions for units, frames and symbolic constraints. Keep lexical identity separate from numeric equality.

## Clifford and Hodge workloads

Require a declared scalar domain, basis, dimension, quadratic form and convention. With vector square Q(v) and symmetric bilinear form g, check `uv + vu = 2g(u,v)`. Use sparse grade-indexed blades and deterministic accumulation. Orthogonal kernels may use bitsets and parity. A general metric needs contraction terms or a checked change of basis. Never enumerate the full exterior basis just to store sparse input.

Check products, reversal, grade involution, contractions, extension generators, split and join, pseudoscalar square and duality with the correct domain. Reject metric-dependent inverses when degenerate. Verify an off-diagonal Gram entry and compare low dimensions with direct expansion. Keep general Clifford structures separate from a finite signed-basis realization that requires a signature.

For Hodge work name chain or cochain conventions, degree, inner product and boundary conditions. For cochains require consecutive coboundaries to compose to zero. Exact components lie in the image of the preceding coboundary and coexact components in the image of the next adjoint. Check the Laplacian, orthogonality and reconstruction. Report incompatible ontology frames to GMEOW. Do not manufacture missing operators to make a frame fit.

## Hamiltonian workload

Require a state space, closed nondegenerate symplectic form, Hamiltonian, regularity, domain and generated flow. Select the convention `ι_X ω = dH` with `ω = dq ∧ dp`. For `H = (q² + p²)/2` derive `q′ = p` and `p′ = −q`. Check the Poisson bracket and zero derivative of H. Change the sign convention explicitly and test a singular form.

Use symbolic differentiation, sparse block structure, tensor contraction and bounded symplectic integration at scale. Check `Jᵀ Ω J = Ω` for a proposed linear step. Symplecticity alone cannot establish exact conservation of every Hamiltonian. Keep analytic proof, verified numerical enclosure and sampled trajectory in distinct result variants. Preserve the physical interpretation as a separate claim.

[Architecture index](../README.md)
