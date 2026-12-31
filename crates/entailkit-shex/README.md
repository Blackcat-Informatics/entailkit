# entailkit-shex

Preparation of ShEx schemas and validation of RDF 1.2 graphs.

A `Schema` stores each shape expression and each triple expression once.
`Request::admit` takes in its imports and external declarations and returns a
`Plan`, which any number of validations share. `Plan::validate` checks the nodes
of a map against their shapes in a `Graph` and returns a `Report`.

- **Admission** reads each expression once for each context in which a shape
  reaches it. It refuses dangling or clashing labels, an inclusion of itself,
  reference cycles that cross no triple constraint, negated recursion, and a
  negated or `EXTRA`-forced constraint on a cycle of nested shapes that crosses
  an inclusion. The occurrences that a shape expands to are counted, and paid
  for, before any is made.
- **Matching** finds how often each occurrence can be used as an interval over
  its parts. Only a triple that two constraints could take leads to a search. The
  request limits the states of that search at each node.
- **Evaluation** keeps its own list of frames, so the depth of a schema or a
  graph takes no host stack. A cycle of shapes, declared or nested through an
  inclusion, is not walked once for each path through it.
- **Reports** give a reason for each node that does not conform. No kernel
  checks a report, and the package produces no evidence.

The host supplies imports and external declarations through `Resolver`, regular
expressions through `Patterns` and semantic actions through `Actions`. It passes
an account for steps, memory and cancellation to each call. A stop, an
interrupted action or a limit is an error and never a verdict, also below a
negation.

`Plan::serves` tells whether a plan is the one that a request gives for a schema.
Its key binds the digest of the schema, the identities of the resolver and of the
pattern engine, and the limit on states. The package keeps no state of its own.

## Where it follows the specification

A triple that enters a node may be left, even when a constraint matches it, and
`EXTRA` and `CLOSED` speak of the triples that leave the node alone. This is the
text of [ShEx](https://shex.io/shex-semantics/). PurRDF asks that each incoming
triple with a named predicate matches. The
[comparison](../../measurements/shex-matching/README.md) finds no test of
shexTest that tells the two apart. Two more differences concern outgoing
triples. PurRDF counts a loop once in each direction, where this crate
takes it as one triple. In an open shape, PurRDF ignores an outgoing predicate
that only an inverse constraint names. This crate fails the node unless `EXTRA`
names the predicate, as section 5.5.2 requires. An adapter reports all three to its callers.

In one point the crate departs from the text, as PurRDF does. The actions of a
group do not run when the group matches no triple, where section 5.5.2 evaluates
them for the empty set too.

A missing import, a missing external definition and a pattern that the engine
cannot prepare refuse the schema. A literal in a value set matches by its
identity as an RDF 1.2 term.

No parser for ShExC or ShExJ exists. The package is not published, and its public
interface is not yet stable.
