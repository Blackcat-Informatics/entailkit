# entailkit-shex

Schema admission for ShEx. A schema stores each shape expression and triple
expression once. Admission derives the dependencies between shapes, without
expanding an inclusion, and refuses dangling or clashing labels, reference
cycles that cross no triple constraint and negated recursion. Node constraints
check a node's kind, string lengths and pattern; the regular expression engine
for patterns is a capability that the host grants. An admission carries a key over
the schema's SHA-256 digest, the resolver identity and the step limit, and a
retained plan serves only a request with an equal key.

The package is not published. Its public interface is not
yet stable.
