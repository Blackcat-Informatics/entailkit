# entailkit-shex

Schema admission for ShEx. A schema is admitted with the work its inclusions
need, and its inclusions are never expanded. An admission carries a key over
the schema's SHA-256 digest, the resolver identity and the step limit, and a
retained plan serves only a request with an equal key.

The package is not published. Its public interface is not
yet stable.
