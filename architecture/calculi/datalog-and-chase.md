# Datalog and existential rules

Use one arbitrary-arity relational evaluator for rules, RDF regimes, supported validation inference and canonical forward programs. Compile argument types, equality policy, declared modes, indexes, never-derive guards and annotation algebra once. Select positive least-model, stratified negation, closed aggregates or a separate well-founded interpretation.

## Rules and admission

A rule holds for all values of its universal variables. Its body is a conjunction of positive atoms, and a literal over a signed relation is a positive atom. Its head is one atom, a conjunction of atoms, or a conjunction with existentially quantified variables. A conjunction with no existential variable means one rule for each of its atoms, and admission lowers it to those rules. An existential head is one rule, because its atoms hold of the same witnesses.

A never-derive declaration names a relation that no rule may conclude, with either sign. A claim about the relation stays admissible. The declarations are part of the identity of the theory.

Admission refuses each of these by name:

| Refusal | Clause |
|---|---|
| `DisjunctiveHead` | The head is a disjunction |
| `EmptyHead` | The head states no atom, so the clause is a denial or says nothing |
| `NegationAsFailure` | The body negates an atom as failure |
| `UnboundHeadVariable` | A head variable is neither in the body nor existential |
| `ExistentialInBody` | The body uses an existential variable |
| `ExistentialNotInHead` | The head does not use an existential variable |
| `ForbiddenHead` | The head concludes a relation that is declared never derived |
| `Construction` | A [construction](#constructions) is outside its fragment |

A theory with an existential rule is evaluated by [the restricted chase](#the-restricted-chase) and by nothing else. An explanation of least height and a closure of one relation are not defined for it, and the checker refuses every derivation, explanation and interpretation about it.

## Constructions

**Status.** Constructions are a partial outcome and no admitted fragment. No logic of the [logic catalog](../contracts/logic-catalog.json) covers them. Every build admits a construction, runs it through the chase and checks it in the kernel, because the [RDF and RDFS regimes](#entailment-regimes) use one to put a created node inside a triple term. A theory that declares no constructor has the identities and charges of an engine without constructions. The `construction-exercise` feature adds one thing: a theory can state which triple term a constant names. It is off by default, and only the tests of the workspace enable it.

A theory declares at most one constructor of triple terms. The head of a rule can then apply it, as an argument of its atom, to three parts. Each part is a constant, a variable of the body or an existential variable of the rule. A rule `p(s, o, r) → q(⟨s, o, r⟩)` concludes a row that holds the triple term with those parts, and `p(s, o) → ∃r q(⟨s, o, r⟩) ∧ d(r)` one whose object is the witness of the firing.

- **Equality.** Two triple terms with equal parts are one value. With the feature a theory states which triple term a constant names, and a rule that builds that triple term concludes the constant. A constant names one triple term, a triple term has one name, and none is a part of itself.
- **Identity.** The identity of a built triple term is a digest of the identities of its three parts, in a domain of its own. A triple term is no witness.
- **Admission.** Admission refuses a construction in a body, a claim or a question, and one with any other part. It also refuses a construction that stands inside another term, as in `p(f(⟨s, o, r⟩))`, wherever that term stands. It refuses a rule with a construction when its conclusions reach a relation of its own body through any rules. When no rule does, it refuses each rule with a construction that takes a value of its head from a recursion of other rules that can create witnesses without end. With the feature, a name of a triple term must be an item, a constant of the type that the constructor results in. Any other name, the constructor among them, is refused with the fault `name`.
- **Evaluation.** [The restricted chase](#the-restricted-chase), and nothing else, evaluates a rule with a construction. It reads the triple term as an existential variable whose value the parts determine. A firing creates a witness for each existential variable of the rule and none for the triple term, and its head is a row of the next pass, not of the pass that the body reads. A triple term with a part that is an existential variable satisfies the head when the other parts agree, and that part is then the value of the variable in every atom of the head.
- **Termination.** Admission refuses recursion with the fault `recursive`, as stated above, so a rule builds triple terms only from relations that do not depend on it. It refuses a construction with the fault `unbounded` when a cycle that creates a witness, in the position graph of weak acyclicity, reaches a position at which the body holds a variable of the head, the parts of the triple term included. From `p(x) → ∃y r(x, y)` and `r(x, y) → p(y)`, the rule `p(x) → g(⟨x, a, b⟩)` would build triple terms without end, though it is on no cycle. The [termination certificate](#certification) covers what is left by weak acyclicity. A position that holds a triple term has a greater rank than each position at which the body holds a variable of the head, those inside the triple term included. A part that is a witness of the same rule can have the rank of the triple term. The kernel checks these ranks. Every other criterion follows the values that one rule creates. Two rules can build one triple term, so weak acyclicity alone covers a construction. The search tries no other criterion for a theory with one, and the kernel refuses a certificate of any other. Admission reads that recursion by weak acyclicity as well, so it also refuses a construction that only another criterion would show to end. A theory whose recursion reaches no construction is admitted. When it is not weakly acyclic, it is refused before the first pass as `Uncertified`, also when another criterion covers its other rules.

The programs of RDF and RDFS build [triple terms with nodes inside](#entailment-regimes), and those of every other profile build none. Each triple term of the graph is a constant, and no program states its name to admission.

## Saturation

Compute strongly connected components. For each stratum, seed base facts, evaluate delta variants, consolidate candidates and commit the deterministic set of new derivations. Charge enumeration and memory independently of committed derivations. Negated reads and complete-group aggregates require completed dependencies. Reject an unstratified request under a stratified contract. Track complete provenance or disclose omitted evidence.

`Engine::investigate` evaluates positive rules to their least model over the claims of the selected scopes. The kernel replays each derivation, and it accepts an absence only from an interpretation of the relations the question depends on that holds each of their selected claims and is closed under each of their rules. The logic `datalog.positive` is limited in the [logic catalog](../contracts/logic-catalog.json). It has these bounds:

- A question is one atom over constants. No operation returns the bindings of an open question.
- Each operand of a rule atom is a constant or a rule variable, and each operand of a claim is a constant. The body of a rule binds every universal variable of the rule.
- A stopped attempt returns no unchecked fact. `Investigation` delivers the evidence that the kernel checked before the stop, and the other side of the question stays open.

## The restricted chase

`Engine::investigate` answers a question of a theory with an existential rule by a chase of the whole theory from the claims of the selected scopes. The chase runs only with a [termination certificate](#certification) that the kernel accepted. The logic `chase.restricted` is limited in the [logic catalog](../contracts/logic-catalog.json). It has these bounds:

- A theory is refused unless one of [five termination criteria](#certification) covers its rules. The third is the criterion defined here.
- No operation maintains a chase when the selected scopes or the claims change.
- `Engine::explain` reports a theory with an existential rule as unsupported.
- The kernel accepts a model of the claims and the rules that sound firings reach. It does not check that the rows are exactly those of the schedule.
- `Engine::investigate` returns no chase as RDF. A witness is a value with its identity in the evidence. [A materialization](#entailment-regimes) returns the witnesses of its own rules as blank nodes.
- The speed of the chase and of the certification is not measured.

**Schedule.** The schedule is named `datalog-first/snapshot/v1`. Pass zero closes the claims under the rules with no existential variable. The chase then tests every trigger against that closed instance. All active triggers fire together, their head atoms start the next pass, and the pass closes the rows again under the rules with no existential variable. The chase ends with the first pass that leaves no trigger active.

**Triggers.** The frontier of an existential rule is the list of the universal variables that its head uses. A trigger is a rule with a value for each frontier variable under which its body holds. It is active when no values of the existential variables make every head atom a row. A head that is satisfied in part fires whole. Two ways in which a body holds with one frontier are one trigger.

**Witnesses.** A trigger that fires creates one witness for each existential variable. The identity of a witness is a digest of the identity of the rule, the ordinal of the variable and the identities of the frontier values in the order of the variables. A witness is a value of its own kind. It is no term of the theory, so no name of a constant can equal it.

**Order.** The rows and the witnesses do not depend on the order of the rules, the claims or the triggers, and they do not depend on the question. The closure under the rules with no existential variable is a least model, which is one set in every order. Whether a trigger is active is a function of that set, and no trigger of a pass sees a row that another trigger of the pass adds. The rows of a pass are therefore a function of the rows of the pass before it.

**Cost of the snapshot.** Two triggers of one pass can each create a witness where a chase that applies one trigger after another creates one. For `C(x) → ∃y R(x,y)` and `C(x) → ∃y R(x,y) ∧ D(y)`, the snapshot creates two witnesses for each member of `C`. A sequential chase that takes the second rule first creates one. The two results answer every question over constants alike, because each maps into the other with every constant kept.

**Evaluation.** The rounds of the Datalog evaluator close each pass. They read the rows that the last pass gave as the newest facts, so no pass repeats the joins of an earlier one. A trigger is tested only when its body reads a row of the last pass: an earlier trigger was satisfied or has fired, and no row is removed.

**Answers.** An atom of the question that is a row follows. An atom that is no row does not follow once the kernel has accepted the whole chase. A run that stops at a ceiling or on cancellation reports the stop and an undetermined answer. It carries a continuation and a [partial result](#partial-results).

**Never derived.** Admission refuses a rule with a head atom over a relation that the theory declares never derived, inside a conjunction and under an existential included. The rows of such a relation are its claims. No firing adds one.

**Binding and replay.** The certificate names the program, the schedule and the source: the snapshot of the theory with the selected scopes. The evidence also names the question, or none when a materialization runs the chase. The evidence of a chase does not pass to another theory, selection or question. `Engine::verify` and `Investigation::verify` replay evidence that a caller holds from the prepared theory, the question and the selected scopes. The kernel checks the certificate against the rules and then the rows and the firings against the claims, the rules and the certificate. It runs neither the chase nor the certification. The evidence of a resumed chase is that of an uninterrupted one and replays alike. Evidence names the terms and the positions of one prepared theory in one process and has no stored form.

**Stopping and resuming.** `Engine::resume` and `Investigation::extend` continue a chase from the continuation of an earlier attempt. The state of a chase changes only in whole steps whose work is reserved first:

- The opening. The theory is certified, the kernel accepts the certificate, the theory is read and pass zero opens. An attempt that stops before all of this is done keeps none of it.
- An entry of claims. In pass zero the asserted claims of the selected scopes become rows, for the relations of one stratum together, before the first commit of that stratum.
- A commit. One round of the rules with no existential variable adds its rows.
- A firing of a pass. The witnesses and the head atoms of all active triggers open the next pass together. An attempt that stops before all of them are reserved keeps none of them, and the next attempt tests the triggers of the pass again.
- The end. The last pass is found to leave no trigger active.

A resumed chase repeats no whole step. It ends with the rows, the passes, the witnesses, the evidence and the evidence identity of an uninterrupted chase, wherever the attempts before it stopped. The work after the last whole step is taken again. An attempt that stops in the certification is stopped and refuses nothing: the search keeps no part of its result, and the next attempt starts it again.

The continuation holds the accepted certificate and the state of the chase. The kernel checks that certificate again in each resumed attempt, before any pass and as part of the [reading](../contracts/envelopes.md#implemented-step-account) that every attempt pays. A certificate that fails ends the attempt as a failure that names the first obligation at fault. The attempt that completes the chase builds the evidence and has the kernel check all of it.

A continuation is bound to the prepared theory, the question and the scopes its chase began with. A request that names another is refused, and the continuation comes back unchanged. The continuation keeps a digest of the scopes and no copy of them. An attempt that stops before the chase can be held leaves a continuation that holds this digest and no memory, and the next attempt opens the chase under its own ceilings. A chase over other scopes starts from nothing. When a claim leaves, a trigger that it satisfied can become active and a witness can lose its trigger, and no operation here maintains either.

### Partial results

`Report::partial` for a stopped chase and `Materialized::partial` for a stopped materialization return `PartialFacts`. The view borrows the facts of the last whole step from the continuation. Reading it copies no row and runs no search or check. It names every fact by its signed relation and the identities of its arguments. Each stated fact rests on an asserted claim of a selected scope. Each derived fact names the rule, its substitution and the earlier facts the rule read. A fact of a firing also names the head atom and the witnesses the firing created.

The whole chase forms one stratum. A materialization with no existential rule has one output stratum, the positive triple relation. Its opposite has no claims or rules. Each stratum has one status.

- `Withheld` gives no row, including before the first whole step that supports one. A stratum that negates an incomplete stratum must be withheld. Admission refuses negation as failure, so no such dependency runs. Explicit opposition reads a signed fact positively.
- `LowerBound` gives the rows that already follow. Each has support and later steps only add rows. A stop before checking and a stop during delivery both leave the record without a closure certificate. Absence establishes nothing.
- `Complete` requires a checked and delivered model. No stop gives this status, even during delivery.

The identity uses the partial domain. It binds the snapshot and program, the question and selection or the profile, the steps and joins through the stop, and the length of the record. Selection uses scope names in order, independent of declaration order. Until the run admits or recognizes the graph, the view withholds the snapshot, program and rows. The identity then names only the profile and consumption of an empty record. The continuation binds the graph without reading it again.

## Entailment regimes

`Engine::materialize` computes a closure of an RDF 1.2 graph under simple entailment, RDF, RDFS, D or OWL RL. The `entailment` package states the graph, the axioms and the rules as one theory over a ternary relation of subject, predicate and object, because the rules of RDFS quantify over predicates. Each term is one constant named by its content, a blank node, a literal and a triple term included. A theory with no existential rule is saturated by the evaluator that answers every other question. A theory with one is closed by [the restricted chase](#the-restricted-chase), and by nothing else, once the kernel has accepted its termination certificate.

| Profile | Rules that run | Axioms | Rules of the regime that do not run |
|---|---|---|---|
| Simple | None | None | None |
| RDF | `rdfD1`, `rdfD1a`, `rdfD2` | RDF | None |
| RDFS | `rdfD1`, `rdfD1a`, `rdfD2`, `rdfs1` to `rdfs14a` | RDF and RDFS | None |
| RDFS, six rules | `rdfs2`, `rdfs3`, `rdfs5`, `rdfs7`, `rdfs9`, `rdfs11` | None | Every other rule of RDFS |
| D | `dt-type1`, `dt-type2`, `dt-eq`, `dt-diff`, `dt-not-type` | None | None |
| OWL RL, full or domain output | OWL 2 Profiles, Tables 4 to 9, plus `rdfs6`, `rdfs8` and `rdfs10` | Unconditional rules in those tables | None within the stated fragment |

The RDF and RDFS rules carry the names of RDF 1.2 Semantics, sections 8.1.1 and 9.2.1. The two sections state eighteen patterns together. `rdfs4` is one rule that types the subject, the predicate and the object of a triple as resources. `rdfD2` and `rdfs4` also type the terms of each triple term of the graph, at every depth. `rdfs1` types the recognized datatypes `rdf:langString`, `rdf:dirLangString` and `xsd:string`.

**New blank nodes.** Four rules create a node. Relations beside that of the triples name what each node is for, and no output holds a row of them:

| Rule | Clause that creates the node | Clause that uses it |
|---|---|---|
| `rdfD1` | `literal(l,d) → ∃n literal-node(l,n) ∧ t(n, rdf:type, d)` | `t(x,a,l) ∧ literal-node(l,n) → t(x,a,n)` |
| `rdfD1a` | `→ ∃n datatype-node(d,n) ∧ t(n, rdf:type, d)` for each recognized datatype `d` | None |
| `rdfs14` | `triple-term(l) → ∃n triple-term-node(l,n) ∧ t(n, rdf:type, rdfs:Proposition)` | `t(x,a,l) ∧ triple-term-node(l,n) → t(x,a,n)` |
| `rdfs14a` | `→ ∃n proposition-node(n) ∧ t(n, rdf:type, rdfs:Proposition)` | None |

The program states `literal` for each literal of a recognized datatype that appears in the graph, and `triple-term` for each triple term that does. A term inside a triple term appears in the graph, at every depth. Both relations are declared never derived, so [weak acyclicity](#certification) certifies the rules of both regimes for every graph. A term has one node, whatever the number of its triples. A rule with no premise fires once, also over a graph that has a member of the class, because no triple states what a node is for.

**Nodes inside a triple term.** The patterns `rdfD1` and `rdfs14` put a node in place of a term wherever it appears in a triple. These clauses do so inside a triple term. The relation `literal-image` of a rule relates a triple term `w` of the graph to each triple term made from it with one node inside, and `literal-image-k` to the ones whose node lies inside `k` further triple terms:

| Clause | Stated for |
|---|---|
| `triple-term-parts(w,s,p,o) ∧ literal-node(o,n) → literal-image-0(w,⟨s,p,n⟩)` | The first depth |
| `triple-term-parts(w,s,p,o) ∧ literal-image-(k-1)(o,u) → literal-image-k(w,⟨s,p,u⟩)` | Each further depth `k` of the graph |
| `literal-image-k(w,u) → literal-image(w,u)` | Each depth |
| `t(x,a,w) ∧ literal-image(w,u) → t(x,a,u)` | Every graph |

`rdfs14` has the same clauses over `triple-term-node` and `triple-term-image`. The subject of a triple term is an identifier or a blank node, so triple terms nest by the object alone, and one node has one depth in a triple term. Each depth has a relation of its own. No rule therefore reaches its own body through a construction, and admission refuses no graph as `recursive` or `unbounded`. The number of these clauses grows with the depth to which the triple terms of the graph nest. From a triple term that holds `d` terms with a node, the rules build `d` triple terms.

From `a b <<( c d <<( e f g )>> )>>` the RDFS closure holds `a b <<( c d _:1 )>>` and `a b _:2`, and types both nodes as propositions. A built triple term holds a node, so it is equal to no triple term of the graph, and a program names none to admission. The output states it as a triple term of the graph with the node at a depth, so it borrows the text of the graph and nests no value of its own.

A node is returned as a blank node. Its label is derived from the identity of its witness: the rule, the existential variable and the frontier. A label that the graph holds, as a term of a triple or inside a triple term, gets the least number as a suffix with which the graph does not hold it. The label is thus a function of the witness and of the labels of the graph. It is the same for every order of the graph and equal to no label of it. A label is scoped to one output. The report counts the nodes of each rule.

A closure has this boundary. The fragment that the report names states each bound of its regime, the report lists the rules that did not run and each `rdf:_n` whose axioms were asserted, and its tally counts the withheld conclusions:

- **One node for each term.** The patterns of RDF 1.2 Semantics are informative and do not fix whether a literal has one node or one for each of its triples. One node for each literal and each triple term is the choice of this engine. The results for each triple follow from it by simple entailment. A triple term that a rule built has no node of its own: the node of the triple term it is made from stands in each of its triples and has the same type, so a second one would add an equivalent copy.
- **Recognized datatypes.** `rdfD1` applies to a literal of a recognized datatype. A literal of any other datatype has no node, because the regime does not entail its type.
- **Repeated runs.** The nodes of an output are blank nodes like any other when it is read again. A materialization of an output creates further nodes that are equivalent to them.
- **Size.** Each node adds its types and a copy of each triple of its term, and of each triple with its term inside a triple term. A graph with many literals takes more steps than its triples alone.
- **Container membership.** The regimes have axioms for every `rdf:_n`. The closure holds those of each `rdf:_n` the graph names, as a predicate or inside a triple term included. It leaves out the axioms of every other `rdf:_n` and everything that follows only from them. A triple left out can name no `rdf:_n`: with `rdf:type rdfs:range K`, the triple `rdfs:ContainerMembershipProperty rdf:type K` is in the closure only if the graph names some `rdf:_n`.
- **Withheld conclusions.** The closure is taken over triples with any term in any place, so a conclusion can rest on one that RDF syntax cannot state. A conclusion with a literal or a triple term as its subject, or with a predicate that is no identifier, is left out of the output and counted.
- **Triple terms.** A triple term of the graph is one constant and states no triple. The program states it with its subject, predicate and object as a row of the relation `triple-term-parts`, which no rule derives, for each triple term that appears in the graph. `rdfD2` and `rdfs4` read these rows, one clause for each term they type, and so do the clauses that put a node inside a triple term. The closure of `r p <<( s q o )>>` types `q` as a property and `s`, `q` and `o` as resources. It does not hold `s q o`, and a domain of `q` gives `s` no type until the graph states that triple.
- **Consistency.** D and OWL RL read literal values. OWL RL refuses a closure with a checked clash. Absence of such a clash establishes no general consistency verdict.
- **Stopped runs.** A run that stops gives a [partial result](#partial-results) with a continuation, and `Engine::resume_materialization` [continues it](#a-stopped-materialization).

[RDF 1.2 literal equality](https://www.w3.org/TR/2026/CRD-rdf12-concepts-20261116/#dfn-literal-term-equality) ignores ASCII case in language tags alone. The lexical form, datatype and base direction must match exactly. The literals `"x"@en` and `"x"@EN` name one constant, including inside a triple term. Their triples join in rules, and a triple stated in both spellings counts once. The output borrows the lexicographically least tag spelling present for each term so that input order cannot change it.

OWL Direct is outside these profiles.

### Datatype materialization

D runs the finite fragment of [OWL 2 Profiles, Table 8](https://www.w3.org/TR/2012/REC-owl2-profiles-20121211/#dt-type1). The [datatype map](https://www.w3.org/TR/2012/REC-owl2-profiles-20121211/#Entities_3) has 32 entries. Even on the empty graph, `dt-type1` types each as `rdfs:Datatype`. It excludes `owl:real` and `owl:rational`. The rule identity covers the two specification editions, the vocabulary, the value restrictions and the form of the rules.

The reader keeps each RDF term and tests its value separately. Only literal objects directly present in the graph enter the map. It counts terms with language tags or direction and terms of unknown datatypes outside the map. It counts unsupported lexical mappings separately. A known malformed spelling in the admitted fragment gives an input diagnostic at the carrying triple. No value, equality or difference follows from a refusal.

The [value theory](../../crates/entailkit-theories/src/lib.rs) records a restriction for each datatype. XML literals receive a declaration alone. `rdfs:Literal` contains every admitted value and has no lexical mapping here. Plain literals cover untagged strings. The XML name tests cover ASCII. Date and time values use four unsigned year digits. The other types range over admitted literal objects. The report gives the map and counts of terms and distinct values.

The relations below are stated at admission and no rule derives them. The kernel checks the closure against these premises, including rows whose subject is a literal. The materialized RDF output withholds those rows.

- `value-kind(l,k)` gives each literal the kind of its value, and `kind-member(k,d)` gives each kind the datatypes that contain its values. The two supply `dt-type2`. Values of one kind are known to belong to the same datatypes of the map. Under OWL RL they are also known to lie outside the same ones, and D reads no such row. A datatype whose membership is unknown is in neither set. A string that is an `xsd:Name` and one with a space have different kinds, and two strings with a space can share one. A literal needs one row, and the memberships are stated once for each kind in the graph. The name of a kind holds both sets of datatypes, so it does not depend on the order of the input. Decimal `1.0` belongs to the integer value space. Integer `1`, float `1` and double `1` have three different values under [OWL 2 value identity](https://www.w3.org/TR/2012/REC-owl2-syntax-20121211/#Datatype_Maps). Each floating type distinguishes its two zeros. Time values retain their offsets.
- `value-representative(l,r)` supplies `dt-eq` with one edge to the first term of the same value in datatype and lexical order, including the edge from the representative to itself. Sharing a representative expresses the entire equivalence class. A balanced merge groups `n` values in at most `n log₂ n` comparisons. No table of pairs is needed.

A difference under `dt-diff` is stored only for equated terms with distinct values. The clash under `dt-not-type` requires a type triple for a literal outside the asserted type. Neither guard can hold in D. A literal cannot be an RDF subject, and D produces only equalities of identical values and types supported by membership. A functional property or inferred range can supply other premises under OWL RL. D alone neither interprets unions of data ranges nor decides their capacity.

### OWL RL materialization

`OwlRl` evaluates the 78 rules of [OWL 2 Profiles, section 4.3](https://www.w3.org/TR/2012/REC-owl2-profiles-20121211/#Reasoning_in_OWL_2_RL_and_RDF_Graphs_using_Rules) and the three RDFS rules in the table. The finite [datatype map](#datatype-materialization) applies. The rule identity covers the specification editions, admitted value map, clauses and auxiliary relations. It also names the output selection. The two selections check the same theory.

**Lists.** A nonempty list has a path of `rdf:first` and `rdf:rest` cells ending at `rdf:nil`. A cycle alone establishes no list. An all-different or disjointness test takes two different positions along one such path, even if their values coincide. A pair belongs only to a declared list. Its proof follows the prefix from that root to the first position and finds the second in the finite tail. An unrelated list creates no pairs. A property chain links adjacent endpoints. An intersection requires every type along the path. A key holds for two instances of the class when they share a value for each property along one path. The proof retains the cells and the matched rows.

**Equality.** The rules derive reflexivity, symmetry, transitivity and replacement in each of the three positions. RDF term identity stays unchanged. The rules and their evidence belong to the graph of this request. For `dt-diff`, the reader numbers the distinct values. `value-digits(l,h,w)` gives each admitted literal the high and the low digit of the number of its value. A digit has half the bits of the greatest number, rounded up, so it has at most 16. `digit-zero(g,b)` and `digit-one(g,b)` state each bit `b` of each digit `g` once. Two numbers differ exactly when one of their digits differs, and two digits differ exactly when a bit does. The rule reads the digits only after `owl:sameAs` binds the two terms. A graph with `n` distinct values states one row of digits per literal and on the order of `√n log n` rows of bits. Different spellings of one value share one number. The [literal comparison](../../measurements/literal-comparison/README.md#owl-rl) distinguishes the cost of grouping from that of deriving every ordered equality within a class. A large class can exhaust the join grant.

**Cardinality.** The maximum cardinality rules match zero and one by integer value. The reader states the matching premise for each admitted term. For example, `00` and `0` of type `xsd:nonNegativeInteger` both match zero. The graph retains its spellings. The constants of the rules contribute no terms to the input counts.

**Clashes.** Each false head concludes a row naming the rule in a separate relation. This relation is the root of the closure check. Its table is required even when empty. `kind-outside(k,d)` states each datatype that the values of a kind are known to lie outside. An inferred literal type can meet such a row through the kind of the literal and prove `dt-not-type`. An unknown membership cannot. A functional property can equate distinct values and prove `eq-diff1` via `dt-diff`. When several heads hold, report `eq-diff1` first, then use the order of `Rule`. The checker verifies the full derivation and table before the engine returns the [refusal](../contracts/results-and-alternatives.md#the-report-of-a-materialization). Exhaustion before delivery still gives a stop.

**Projection.** Keep explicit input triples in both selections. Count a new RDF triple as built-in when it states reflexive `owl:sameAs` or all three terms are IRIs in the RDF, RDFS, OWL or XML Schema namespaces. The remaining new RDF triples count as domain consequences. `OwlRlDomain` omits just the built-in consequences from the delivered graph. The [enterprise measurement](../../measurements/peaks-of-a-materialization/README.md#owl-rl-on-an-enterprise-graph) exercises the full selection and its ceilings.

### RIF Core rules

`Engine::materialize_rif` returns the closure of a graph under rules that the caller states as typed input. The rules are definite rules of [RIF Core](https://www.w3.org/TR/2013/REC-rif-core-20130205/) over frames. Under the [combination with RDF](https://www.w3.org/TR/2013/REC-rif-rdf-owl-20130205/), a frame `o[p -> v]` holds exactly when the triple `o p v` does. A frame is therefore an atom of the ternary relation that every regime uses, and the evaluator and the checker are those of a profile that creates no node.

A rule concludes a conjunction of frames from a conjunction of frames. Each place holds a variable, an identifier or a literal. A variable can stand in the place of the attribute. An empty body states facts, and an empty head concludes nothing. `RifRules::new` checks the rules once and reports every fault with its place:

- **Blank nodes.** A blank node is no constant of a rule. A label in a rule would not be that of the graph. The caller states a local constant of RIF as an identifier.
- **Triple terms.** RIF Core has no triple term, so none is a constant of a rule. A variable can take one of the graph as its value.
- **Safety.** A frame of the body binds each variable of the head.

The identity of the rules covers the two specifications, the fragment and each rule in order. It does not depend on the names of the variables or on the case of a language tag. The report names it, and it counts the conclusions of each rule by its position.

The closure has this boundary. The fragment of the report names the first three parts, and its tally counts the last:

- **Values.** RIF interprets a literal by its value, so `1` and `01` of the type `xsd:integer` are one individual. The closure compares constants as RDF terms and joins neither with the other.
- **Constructs.** Positional atoms, lists, built-ins, membership, equality, disjunction and existential conditions have no form in the input.
- **Regime.** The graph is read under simple entailment. No rule or axiom of RDF or RDFS runs beside those of the caller.
- **Withheld conclusions.** A frame with a literal or a triple term as its object, or with an attribute that is no identifier, takes part in the closure. It is left out of the output and counted.

A term of the graph and an equal term of a rule are one constant. The output borrows the lexicographically least tag spelling among the graph and the rules with a head, so such a rule that states `"x"@EN` can change the spelling of `"x"@en` in the output, also when it never fires. The terms of a rule with an empty head are not read.

A stopped run continues through `Engine::resume_rif`. The continuation holds the graph and the rules of its run, so no other pair can be given with it. EntailKit reads no RIF document.

### Checking the closure

The certificate of a materialization with no existential rule is a table of every row and one derivation that concludes every row. The checker reads the admitted theory and the certificate and calls no search. It accepts when the table holds every asserted row and is closed under every rule, which refuses a missing row, when a step concludes each row, which refuses an extra one, and when it lists each row once. The checker enumerates each premise in its own sorted table. Above sixteen rows, it seeks the prefix fixed by constants and earlier bindings and stops at its boundary. A free first position or a short table still costs a full scan. The boundary costs the same even at the end of the table. The derivation is checked in one pass, and a step that several rows rest on is stated once. The certificate of a materialization with an existential rule is [the evidence of a chase](../contracts/proof-and-evidence.md#chase) about no question.

### A stopped materialization

A stopped materialization is resumed with the graph and the profile of the run that stopped. The output, the counts, the members, the snapshot, the closure identity and the completeness are those of a run that was never interrupted, wherever the runs before it stopped. The steps differ: each run states its own and those it carries.

- **Before admission.** A run that stops while it reads the graph leaves its profile, its steps, its joins and a borrow of its graph. A stop reads no triple. It holds no fact, so the next run reads the graph again from the start.
- **After admission.** The continuation owns the admitted theory, because the derived facts name the terms of that preparation, and the facts up to the last whole step. A theory with no existential rule continues in the rounds. A theory with one continues in the chase, under the [rules of a stopped chase](#the-restricted-chase): the certificate is held from the opening of the first pass, and each run checks it again.
- **Rebuilt.** The evidence, its check and the output are built whole by the run that ends. A run that stops in them leaves the facts.
- **Binding.** The continuation borrows the triples of its graph for as long as it lives. A resumed run first checks that what it takes over is within its ceilings. The same slice is then recognized by its place and its length and costs no step. Any other slice is compared with it triple by triple, as part of the reading and under the ceilings of the resumed run, and a run that stops in the comparison returns the continuation. A graph that differs only where the first run had not read is another graph too. A graph that differs only in the ASCII case of its language tags is the same graph. The output takes its spelling from the graph of the first run, so it is that of an uninterrupted run over that graph, byte for byte. Another graph, the same triples in another order and another profile are refused, and so is a size ceiling below the admitted theory. A refusal returns the continuation unchanged. A run that stops before it recognizes its graph lists no member in its report.
- **Ceilings.** The steps and the joins of every run of a chain count toward the ceilings of the next. A chain advances only when the ceiling exceeds them by the reading and the next whole step.

## Certification

Five criteria are implemented. The analysis tries them in one order and states the certificate under the first that covers the rules. Each of the first three covers every theory that the one before it covers. The fourth covers every jointly acyclic theory, and the fifth covers every theory that the fourth covers. The third covers theories that neither of these does.

1. **Weak acyclicity.** The analysis ranks the positions of the rules and looks for a cycle through the creation of a witness.
2. **Joint acyclicity.** The analysis follows the witnesses of each existential variable. Its reach is the set of positions at which a head can write one of them. A rule carries a witness from its body to its head only when every body literal that holds the variable can read the witness. One existential variable needs another when its rule has a shared variable that can hold a witness of the other. The analysis looks for a cycle of need. It compares a position of a head with one of a body once for all existential variables, and each reach then follows the pairs that agree.
3. **Restricted joint acyclicity.** Where the reach meets a shared variable of an existential rule, the analysis first looks for a block, which shows that the rule never fires with the witness as the value of that variable. The rule is then not followed for that variable. Before every other search, the analysis tries the rules that create a witness for a witness of their own, where it is reached without another existential rule. The first of them without a block refuses the theory and is the rule that the refusal names, and no further block is searched. This is the criterion defined here. Sharing its name with a published criterion implies no equivalence with that one.
4. **Super-weak acyclicity.** The analysis follows the witnesses of each existential variable as joint acyclicity does, over the atoms of the rules in place of positions. A witness goes from a head atom to a body literal only when the two atoms have a common instance.
5. **Model-summarizing acyclicity.** The analysis evaluates the rules with one constant in place of all witnesses of an existential variable. It starts from every row over the constants of the rules. One existential variable needs another when its rule fires over the constant of the other. The analysis looks for a cycle of need.

The first three read positions refined by constants. A position is a signed relation, a slot, and the constant that the atom has at each other slot. A value written beside one constant is not read beside another. The analysis reads every rule of the theory, never the rules of one question, and it reads no claim. The certificate is bound to the whole snapshot and the whole selection of its run. Any change to a claim in the selection makes it invalid, whatever the relation of the claim. It is not bound to the single predicates that an analysis read. When no criterion covers the rules, the theory is refused before the first pass as `Uncertified`. The refusal states that termination is not certified and names the first rule whose witness lies on a cycle of the last criterion. It does not state that a chase diverges. A low step ceiling can stop the analysis before it certifies or refuses the rules. The attempt is then stopped and not refused. The report of an investigation names each criterion that refused the rules in the last analysis, with the rule it was found to fail at, whether the attempt was certified, refused or stopped. It leaves out the criterion in progress at a stop, because that one did not refuse the rules. An attempt that resumes a stopped analysis begins it again and can stop earlier, so its report can name fewer criteria. For a theory that builds a triple term, only weak acyclicity applies and only it can be named. [The certificate](../contracts/proof-and-evidence.md#termination) states what the kernel checks.

**Atoms.** Super-weak acyclicity unifies a head atom with a body literal. Their variables are apart, and an existential variable stands for a term over the variables that its rule shares between body and head. A witness is therefore no constant, no witness of another variable and none of the values it was created for. For `p(x) → ∃y r(x,y) ∧ r(y,x) ∧ s(x,y)` and `r(x,x) → p(x)`, a witness stands at both slots of `r`, so joint acyclicity refuses the rules. No row with a witness has the same value twice, so the second rule never reads one.

The analysis keeps the head atoms that write a witness. It does not keep the way the witness came to them. A rule that copies a row writes an atom over its own variables, and what the first atom stated about equal operands is lost behind it. With `r(x,y) → e(x,y)` and `e(x,x) → p(x)` in place of the second rule, this criterion does not cover the rules although their chase ends. Rules between a literal that no witness meets and the existential rule lose nothing. The analysis looks for no block, so a theory that needs both a block and the comparison of atoms is refused.

**Summaries.** The critical instance holds every row over the constants of the rules, for each relation that a body reads. An atom that reads a constant that no rule holds reads every constant, so any constant of the rules stands for it. Rules without a constant get one value. Every set of claims maps into this instance, and every chase from it maps into the closure of the instance under the rules, each witness to the constant of its variable. The closure is evaluated by the rounds of the Datalog evaluator. The rules `r(x,y) → e(x,y)` and `e(x,x) → p(x)` above pass, because no row of `e` has the constant twice.

A relation of arity `k` has `c^k` critical rows for `c` constants. The analysis reserves this number before it makes the first row, so a ceiling stops it at once where the rows would exceed it. The stop does not refuse the rules. It names the bound that was reached, which is that of the steps, the memory, the facts or the joins, and a cancellation is another stop. The rows of the critical instance are no evidence and count toward no ceiling on it. A cycle of need is the only cause for the refusal `Uncertified`. The refusal says nothing about whether the chase ends.

**Blocks.** A block rests on the schedule and on nothing about the claims. When a witness is the value of a variable in a trigger, the firing that created it belongs to an earlier pass. The body and the head of that firing are then rows, and so is the body of the trigger. The closed instance holds every row that the rules with no existential variable derive from these. A block is one derivation of rows that satisfy the whole head of the trigger, with the variables of the two rules as values. A derivation holds under every choice of values for its variables, so the trigger is satisfied in every closed instance and never fires. For `p(x) → ∃y r(x,y) ∧ p(y)` and `r(x,y) → r(y,x)`, a witness has the member it was created for as its neighbour, so no witness gets a witness of its own. A schedule that tested a trigger before the closure would create one, so a certificate names its schedule.

The search for a block gives the variables of the two rules values of their own and closes the presumed rows by the rounds of the Datalog evaluator. It takes no row beyond those of the two rules. Each search opens and closes the rules anew, so a theory pays for one evaluation for each pair of an existential variable and a shared variable that its reach meets. A rule that is satisfied only because of the ancestors of the creating firing has no block, and a theory that needs one is refused.

**Triples.** The rules `rdfD1` and `rdfs14` create a node for a literal and for a triple term. Weak acyclicity covers them, with the rules of RDFS over one ternary relation, when each literal has one witness:

- `literal(l,d) → ∃n literal-node(l,n) ∧ t(n, rdf:type, d)`
- `t(x,a,l) ∧ literal-node(l,n) → t(x,a,n)`

No rule over the triples writes `literal` or `literal-node`, so no witness is taken for a literal. `rdfs14` has the same form over triple terms. The clauses that put a node inside a triple term read only stated rows, those nodes and the clauses of a lesser depth, so weak acyclicity covers them too. `rdfD1a` and `rdfs14a` have no frontier and fire at most once. The form that creates a witness for each triple with a literal is refused by all five criteria, and its chase does not end over a graph in which a literal is a superclass of the datatype. [The regimes](#entailment-regimes) run the form with one witness.

The following directions are the design for further analysis. None of them is implemented.

Analyze the exact combined program, equality treatment, immutable source and active schedule. The sequence of the criteria is a search order. A certificate about one module cannot certify a union. Preserve incomparable results. Recheck every writer before specializing to a fixed source.

An uncertified program can run under explicit bounded exploration when that contract permits. No finite driver alone bounds recursive arithmetic, generated values or fresh terms. Require a certified finite range, a decreasing measure or a ceiling. Separate guarded and sticky query-answering methods from termination tests.

## Acceptance

Compare arbitrary-arity rules with an exhaustive tiny reference. Test inverse roles satisfying an existential without another witness, two programs whose union introduces a cycle, sparse critical instances, changing a read-only predicate, a head forbidden by schema policy, resumed generation and a recursive increment with a single constant driver. A partial model can supply checked positive facts. It cannot supply an absent witness as a final negative.

[Architecture index](../README.md)
