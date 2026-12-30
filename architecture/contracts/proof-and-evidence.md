# Proof and evidence architecture

## Trust boundary

The independent portable Rust kernel consumes admitted input, a selected calculus and proposed evidence. It reconstructs the exact judgment. Search, optimizer, accelerator, remote worker, model and explanation renderer remain outside that trust boundary. A digest identifies content. It cannot prove an inference.

The trusted path includes input decoding, typing, primitive inference validation, arithmetic used by checks and the final scope comparison. Minimize it and publish its version. Expose a checked judgment only through successful verification. A checker budget stop leaves an unverified candidate. The checker reserves its steps and its memory from the evidence and the theory it reads, and a stop on either is no failed obligation. Reject malformed evidence with the first failed obligation and retain its diagnostic.

The kernel covers rules with one head atom and no existential variable in every form of evidence. It covers an [existential rule](../calculi/datalog-and-chase.md#rules-and-admission) in one form, the [chase](#chase). It refuses a derivation, an explanation, an interpretation and a closure of one relation about a theory that holds such a rule, so it accepts no countermodel that violates one.

A [strategy](../calculi/classical-and-higher-order.md#sentences-in-a-finite-structure) is evidence for the truth value of a closed sentence in a supplied finite structure and is about no theory. Its identity covers the version of the criterion, the identities of the structure and of the sentence, the value and the choices.

## Certificate families

| Family | Reconstruct independently |
|---|---|
| Deduction and resolution | Rule instance, substitutions, premise ports, binder freshness, discharged assumptions and exact conclusion |
| Least model and chase | Base facts, committed transitions, trigger eligibility, blocking, witness origins, stratification and any claimed closure |
| Finite interpretation | Domains, total functions, equality, assignments, selected premises and the evaluated sentence |
| SAT and theories | Refutation steps or assignment, theory lemmas and any combined bridge |
| Higher order | Type derivation, conversion, assumptions, selected axioms, quantifier scope and model semantics |
| Structural | Occurrence incidence, reusable boundary, legal structural steps, net correctness and conclusion |
| Numeric | Exact derivation or outward enclosure, units, hypotheses, algorithm and error account |
| Optimization | Feasible witness, cost evaluation and independent exclusion or bound for better solutions |
| Projection | Source and target identities, relevant loss, transfer direction and checked correspondence laws |
| Alternative family | Choice constraints, member witnesses, conditional judgments, nonemptiness when required and exclusion of any admissible missing case for a coverage claim |
| Cross-logic transfer | Original judgment, its assumptions and context, the interface law, preservation direction and exact target judgment |

Design a certificate so that checking costs less than search. Deliver steps in topological order, each with its rule, the indices of its premises and its substitution, so the kernel checks in one pass and never searches. An exhaustion claim carries a closure certificate: the claimed model, sliced to the relevant predicates, which the kernel checks with one pass over every rule. An elaborator outside the trust boundary may convert search output into this form. Evidence names the primitive set that ran. The [optimization strategy](../execution/optimization-strategy.md) sets the cost measure.

Use a DAG for shared proof content and ordered occurrence edges for its uses. Include schema and calculus editions, source selection, context, snapshot, assumptions, contract, engine and proof root. Retrieve large bodies by verified binary references. Validate counts, acyclicity, lengths, types, reachable premises and authorization before trusting references. Disallow circular justification.

Give each piece of evidence a content identity under its snapshot. The identity of a derivation covers the claims and rule instances it uses, their substitutions and the shape of their premises. It does not cover the numbering of its steps or the steps its conclusion does not use. The identity of an explanation covers those of its derivation and the rows of each of its levels. The identity of an interpretation covers its rows and the relations it closes, and not the order of its tables or rows. Two runs that find the same evidence report the same identity. An identity names evidence and verifies nothing.

## Least height

The height of a step that uses a claim is zero. The height of a step that applies a rule is one more than the greatest height among its premises, and one for a rule with no body. The height of a derivation is that of its last step. An explanation is a derivation with evidence that no derivation of the same literal from the selected premises is lower. The kernel establishes the two apart: it checks the derivation first, as it checks one that claims no height, and then the height. A judgment on a derivation alone states no height.

**Steps.** An explanation names for each step the identity of the claim or the rule the step uses, beside its position, its substitution and its premises. A position belongs to one prepared theory. An identity is the same in every preparation. The kernel refuses an identity that is not that of the step.

**Levels.** An explanation of height `n` carries `n - 1` levels, and none when `n` is zero. Level `h` lists the literals whose least height is `h`, for the signed relations the question depends on with the sign of the conclusion. The levels stop two below the height of the question, because a lower derivation applies its last rule to premises of those levels.

**Obligations.** The kernel finds the relations the question depends on from the rules of the theory and not from the evidence. It then checks that:

- the number of levels is that of the height it computed from the steps
- every selected asserted claim about one of those relations is at level zero, and none states the question
- for every way a rule body holds in the levels, with `h` the highest level it reads, the head is not the question, and it is at level `h + 1` or lower when there is such a level.

By induction on the height, a literal with a derivation of height `h` is then at level `h` or lower, so a derivation of the question lower than `n` would end in a claim or a rule body that the check has read. The levels are lower bounds. The kernel accepts a level that is lower than the least height of a literal when the obligations still hold, because the bound on the question stands.

**Refusals.** A stale premise, a premise of the wrong sign and a step under another rule fail the check of the derivation. A missing or raised literal, a missing level and a table under the wrong sign fail an obligation of the levels. A derivation that is valid and not lowest fails too: with the levels of a lower one their number is wrong, and with closed levels for its own height one of them shows the lower derivation.

**Ties.** Where several derivations have the least height, the engine returns one by a fixed rule that holds for every step. A claim comes before a rule, and the least claim by identity is taken. Of several rule applications the one taken is the least by the identity of the rule, then by the place of the last body literal whose premise is of the height below, then by the rows of its premises in body order, compared by the digests of their terms. The explanation follows the theory, the question and the selected scopes, and not the attempts before it. The kernel checks the height and not the tie rule.

**Production.** The engine stores no height and no provenance beside the one derivation it keeps for each fact. When a caller asks, it evaluates the relations the question depends on again, as one stratum from the claims of the selected scopes, and stops at the height of the question. That is one evaluation of those relations beyond the search. A commit joins the body of a rule only for a literal that gained a row in the commit before. It is at most the work of a complete evaluation by height, and it is paid for each question again. Two signs that both follow share one evaluation.

**Cost of checking.** The check needs a pass over the rule instances below the height of the question, because one that it did not read could conclude the question lower. It reads each level row once, each rule and each claim of the theory once, and each way a rule body holds in the levels once. It seeks the rows of a body literal by the operands already known at its start and reads the others in turn. Its work can exceed by far that of checking the derivation. The bytes of the levels grow with the number of literals below that height. A derivation of height one carries no level. Its check finds the relations the question depends on from the rules, reads the claims about them and tries no rule body. At height zero nothing can be lower, so the check of the height ends with the steps. The levels hold every row of a relation the question depends on. They are not cut down to the rows that the constants of the question can reach.

## Termination

A termination certificate proposes that the chase of the rules of a theory ends under one schedule, from one source. It names the criterion, the version of the obligations of that criterion, the identity of the program, the schedule and the identity of the source, which covers the snapshot of the theory and the selected scopes. Its argument has the form of its criterion. The identity of the program covers every rule and every never-derive declaration of the theory. A certificate about some of the rules therefore fails for all of them.

The kernel checks that the version, the program, the schedule and the source are those it expects. The argument reads no claim. The source binds the certificate to the whole snapshot and the whole selection of its run, and not to the single predicates that an analysis read. Any change to a claim in the selection makes the certificate invalid, whatever its argument, and the kernel refuses it. It then reads the positions of every rule from the theory and checks the obligations of the criterion. It runs no analysis. Two positions of one slot are compatible when no slot holds two different constants in them.

**Weak acyclicity.** The argument is a rank for each position. The kernel looks up each rank and compares. It computes no rank and looks for no cycle. It checks that:

- each position of the head that holds a universal variable has at least the rank of each position of the body that holds that variable
- each position of the head that holds an existential variable has a higher rank than each position of the body that holds a variable the head uses
- a position that a head writes has at most the rank of each compatible position that a body reads
- every rank is of a position of some rule, and no position has two.

A value that a rule carries never falls in rank, and a witness has a higher rank than every value it is created for. By induction on the rank, finitely many values reach each position. The number of rows is then finite, and a chase that adds a row in each pass ends.

**Joint acyclicity.** The argument is one reach for each existential variable of the rules: a set of positions and a rank. A reach covers a universal variable of a rule when each position of the body that holds the variable is compatible with a position of the reach. The kernel looks up positions and compares ranks. It extends no reach. It checks that:

- each existential variable of each rule has one reach, and no reach is of anything else
- every position of a reach is written by some head, and none is listed twice
- the reach of a variable holds each position at which the head of its rule holds the variable
- when a reach covers a variable that the head of a rule uses, it holds each position at which the head holds the variable
- when that rule has existential variables, the reach of each has a higher rank than the reach that covers.

By induction on the steps of a chase, a witness stands only at positions of its reach. A witness that is created for another then has a higher rank. By induction on the rank, each existential variable has finitely many witnesses.

**Restricted joint acyclicity.** The argument is the reaches and a list of blocks. A block names a creating rule, one of its existential variables, a blocked rule and one of its universal variables. The last two obligations above do not apply to the blocked rule where the reach of that existential variable covers that universal variable. The block holds a derivation over the variables of the two rules, and the kernel replays it. It reads the presumed rows from the rules: the body and the head of the creating rule, and the body of the blocked rule with the witness as the value of the named variable. It checks that:

- the block names variables of the two kinds, and no two blocks name the same four parts
- each step applies a rule with no existential variable, and each of its body literals is a presumed row or the conclusion of an earlier step
- with the stated values of the existential variables of the blocked rule, each of its head atoms is a presumed row or the conclusion of a step.

[The schedule](../calculi/datalog-and-chase.md#certification) then never fires the blocked rule with that value.

**Super-weak acyclicity.** The argument is one trace for each existential variable of the rules: a set of head places and a rank. A head place is an operand of one atom in the head of a rule, named by the rule, the atom and the operand. The obligations are those of joint acyclicity, with head places for the positions of a reach. A trace covers a universal variable of a rule when each body literal that holds the variable, at each operand where it does, meets an atom of the trace at that operand. Two atoms meet when they have one sign and one relation and some row is an instance of both. The kernel decides this from the two atoms by its own procedure and not by that of the analysis. The variables of the two are apart. An existential variable of the head stands for a term over the variables that its rule shares between body and head.

By induction on the steps of a chase, each row that holds a witness is an instance of a head atom that its trace names. The rest of the argument is that of joint acyclicity.

**Model-summarizing acyclicity.** The argument is one entry with a rank for each existential variable of the rules, and the rows of a model of the rules that hold a witness. A value of a row is a constant, the entry of an existential variable, or one value for every constant where no rule holds one. The kernel makes the rows without a witness itself: every row over the constants of the rules, for each relation that a body reads. It reserves their number before it makes the first. It checks that:

- each existential variable of each rule has one entry, and no entry is of anything else. Rules of one identity are one rule
- each listed row is of a relation that a body reads, holds a witness and is listed once
- for each way the body of a rule holds in the rows, the head holds with the entries of the existential variables. Head atoms of a relation that no body reads are left out
- when the head uses a value of the body that is an entry, each existential variable of the rule has a higher rank than that entry.

Take the map from the values of a chase that sends each constant of the rules to itself, every other constant to one of these and each witness to the entry of its variable. By induction on the steps of the chase, it sends each row to a row of the model. A witness that is created for another then has a higher rank, and each existential variable has finitely many witnesses. A list that leaves out a row fails the check of the rule that gives the row, so a summary of fewer claims is not accepted.

The identity of a certificate covers the criterion, the version, the program, the schedule, the source and the argument. It names a rule by its identity and holds each list as a set, so it does not depend on the order in which the theory was declared.

A [construction](../calculi/datalog-and-chase.md#constructions) counts as an existential variable of its rule under weak acyclicity: each position that holds one has a greater rank than each position at which the body holds a variable of the head, those inside the triple term included. The parts determine the triple term, so finitely many values below a rank give finitely many triple terms at it. This holds whatever rules build a triple term and whether or not a constant names it. Weak acyclicity alone covers a construction. The kernel refuses a certificate of every other criterion for a theory with one, because such a certificate states only what the witnesses of one rule do.

## Chase

The evidence of a chase holds the identity of the question, or none for a materialization, the termination certificate, the witnesses, the steps and the rows of each signed relation with the pass that added each. A witness record names its rule, the ordinal of its variable and its frontier, and it names only earlier witnesses. A step uses a claim, applies a rule with neither an existential variable nor a construction, fires a trigger with its witnesses, or takes one head atom of an earlier firing.

The kernel reads each part once. The pass of a claim is zero, that of a rule step is the latest pass among its premises, and that of a firing is one later. The kernel checks that:

- the evidence names the question that is asked
- the termination certificate holds for the theory and the selected scopes
- each premise is an earlier step that concludes its body literal
- each firing names the witnesses of its own rule, variables and frontier, no two witnesses are one, and each is created once
- each row is concluded by exactly one step, in the pass the row states, and each selected asserted claim is a row of pass zero
- for each way the body of a rule with neither an existential variable nor a construction holds, with `r` the latest pass it reads, the head is a row of pass `r` or before
- for each way the body of a rule with an existential variable or a construction holds, some rows of pass `r + 1` or before satisfy the whole head
- no rows of the passes before a firing satisfy its whole head.

Where a theory has a [construction](../calculi/datalog-and-chase.md#constructions) the evidence also lists the triple terms that rules built, and its identity covers them. A trigger fires each rule with a construction, and it creates no witness for the triple term. The rule `p(s, o, r) → q(⟨s, o, r⟩)` thus gives its head in the pass after the one of its body. The kernel then also checks that:

- each listed triple term is made of earlier values, equals no other and no triple term that a constant names, and is built by a firing
- each firing of a rule with a construction concludes the triple term with the parts its substitution gives.

The rows then satisfy every claim and every rule. Every interpretation that satisfies both holds an image of each row under one map that keeps the constants, because each step maps into it. An atom over constants therefore follows exactly when it is a row, and one judgment settles both signs of the question.

The kernel does not establish that the rows are all those of the schedule. A trigger is satisfied when some rows of the next pass satisfy its head, and the rows of another firing of that pass can do so. Evidence that leaves such a trigger out is accepted. It holds a model of the claims and the rules that sound firings reach, so its answers over constants are the same, and its identity is another. The chase of this engine fires every trigger that is active in the closed instance.

A removed witness, a row that no step concludes, a false statement that a head was satisfied, a firing whose head held before it and a trigger that is still active each fail one of these obligations. The kernel calls neither the chase nor the analysis. It reads the ways a body holds with nested passes over the rows, and seeks the rows of an atom by the operands already known at its start. That part can cost more than the search.

A [materialization](../calculi/datalog-and-chase.md#entailment-regimes) asks nothing, so its chase names no question. The kernel then checks every obligation but that of the question, and states that the rows are closed. It refuses a chase that names a question in that check, and a chase that names none as an answer to a question.

The identity of a chase covers its question, its certificate, its witnesses, its steps and its rows with their passes. It names a witness by its content and not by its place, so it does not depend on the order in which the theory was declared.

## Provenance columns

The engine stores no rule and height for each fact beside its derivation. The [provenance column measurement](../../measurements/provenance-columns/README.md) compares an evaluation that keeps those two integers with one that keeps no provenance and one that records every way a rule body holds. The rule, fixed before the measurement, keeps the representation when every explanation built from it is valid and of least height and when an evaluation and a withdrawal each take at most 1.3 times the steps of those without provenance, on every input. The result is **refuse**. Every explanation is valid, of least height and equal to that of the engine. The work stays at 1.00 times on a transitive closure. Where a recursive stratum reads facts of many heights from a lower one, an evaluation takes 1.38 to 1.51 times the steps and a withdrawal 3.4 to 19 times. Both measured forms add facts in the order of their heights, and the further work is that of the commits by height. A form that adds a fact at once and lowers its height later is not measured. The obligation to explain a derived fact on request does not depend on this result.

## Derivation form comparison

The [derivation form measurement](../../measurements/derivation-forms/README.md) compares three forms of one positive derivation under the same kernel. The ordered form is the one the engine returns: its steps stand in topological order, and a rule step names its rule, its substitution and the positions of its premises. The tree repeats a shared step at each use. The unordered graph holds the steps of the ordered form in another order, so its check is an ordering pass and then the kernel pass. The comparison and its rule were fixed before the forms were measured against each other. The result is **keep the baseline**. The engine ships the ordered form, which stays as shipped and is not promoted.

The rule promotes when, on every input, the check of the ordered form searches no structure whose size grows with the theory, the facts or the derivation, makes no cycle check, takes under 0.2 of the evaluation steps, and has bytes and checking steps that are not above those of a baseline that was built. Three clauses hold on all fourteen inputs and two fail.

- **Search of a growing structure.** Fails on all fourteen inputs. The source of the kernel decides this clause and no count does. For each claim step that is in range and asserted, the function `premise` in `crates/entailkit-kernel/src/derivation.rs` looks the scope of the claim up in the ordered set of the scopes that the request selects. A request can select every scope that a theory declares, so the set can grow with the theory, and a host grant can bound it. The set holds one entry on every measured input, so no measurement shows the lookup growing. A rule step searches nothing: the function `infer` in the same file reads each premise by its position among the conclusions of the earlier steps.
- **Cycle check.** Holds. The kernel marks no step.
- **Checking against evaluation.** Holds. The checking steps of the ordered form reach 0.105 of the evaluation steps at most, on the doubling input of 12 levels with 295 steps against 2,808. On the closure inputs the ratio is 0.00002 to 0.029. The facade reports search and logging as one total, so the bound is shown against their sum and not against search alone.
- **Bytes against a built baseline.** Fails on all eight closure inputs against the tree. The bytes of a form are one byte for the kind of a step and four for each number, and the bytes of the tree leave out its premise numbers. A closure derivation uses each fact once, so its tree repeats no step and is smaller by four bytes for each premise: 11,238 bytes against 15,322 on the chain of 512 nodes. The definitions of the forms and of the closure family decide this clause without a run. On the four doubling inputs where the tree is built the ordered form is smaller, with 645 bytes against 94,190 at 12 levels and 865 against 1,507,310 at 16. At 20 and 24 levels the tree has 3,145,726 and 50,331,646 steps and is not built.
- **Checking against a built baseline.** Holds. The tree takes the checking steps of the ordered form on the closure inputs, and 2.6 to 2,655 times as many on the doubling inputs where it is built. The unordered graph takes 1.39 to 1.49 times the checking steps of the ordered form on every input.

The reference check concludes the question in every form of 19 tiny instances and refuses 2 circular derivations in every form. Every one of the 13,185 corrupted certificates is refused, by the kernel or, for the unordered graph, by the ordering pass before it: one cut short, a wrong binding, a premise that names its own step or a later one, a claim step that names another claim, two premises exchanged and a rule step that names the other rule. Every count is equal on the native and the WebAssembly target.

| Input | Evaluation steps | Steps, ordered | Steps, tree | Bytes, ordered | Bytes, tree | Checking steps, ordered | Checking steps, tree | Checking steps, unordered |
|---|---|---|---|---|---|---|---|---|
| deep 64 | 32,732 | 126 | 126 | 1,882 | 1,382 | 944 | 944 | 1,321 |
| deep 128 | 149,256 | 254 | 254 | 3,802 | 2,790 | 1,904 | 1,904 | 2,665 |
| deep 256 | 692,554 | 510 | 510 | 7,642 | 5,606 | 3,824 | 3,824 | 5,353 |
| deep 512 | 3,861,199 | 1,022 | 1,022 | 15,322 | 11,238 | 7,664 | 7,664 | 10,729 |
| bulk 64 | 84,358 | 12 | 12 | 172 | 128 | 89 | 89 | 124 |
| bulk 128 | 356,645 | 14 | 14 | 202 | 150 | 104 | 104 | 145 |
| bulk 256 | 1,428,953 | 18 | 18 | 262 | 194 | 134 | 134 | 187 |
| bulk 512 | 6,631,122 | 18 | 18 | 262 | 194 | 134 | 134 | 187 |
| doubling 4 | 1,017 | 13 | 46 | 205 | 350 | 95 | 244 | 142 |
| doubling 8 | 1,896 | 25 | 766 | 425 | 5,870 | 195 | 4,084 | 290 |
| doubling 12 | 2,808 | 37 | 12,286 | 645 | 94,190 | 295 | 65,524 | 438 |
| doubling 16 | 3,762 | 49 | 196,606 | 865 | 1,507,310 | 395 | 1,048,564 | 586 |
| doubling 20 | 4,768 | 61 | 3,145,726 | 1,085 | not built | 495 | not built | 734 |
| doubling 24 | 5,774 | 73 | 50,331,646 | 1,305 | not built | 595 | not built | 882 |

The unordered graph has the steps and the bytes of the ordered form. A deep input is a chain and a bulk input a random graph of that many nodes, and a doubling input has that many levels.

Elapsed time is no measure of the rule. Each figure is the median of five checks in one invocation on a host that ran other work. A step of a certificate takes 128 to 447 nanoseconds natively, and the WebAssembly build takes 0.63 to 1.45 of the native time, which supports no conclusion.

The result changes no interface. On every doubling input the unordered graph costs more than the ordered form in checking steps, and where the tree is built it costs more in checking steps and in bytes. The tree takes fewer bytes whenever the copies it repeats take fewer bytes than the premise numbers it leaves out, at four bytes for each premise of the ordered form. A derivation that has a premise and shares no step is such a case, whatever the kernel does. A change to the scope lookup of the kernel or to the bytes of a step is judged by the same comparison, under the same rule and on the same fourteen inputs.

The figures are from 2026-12-24 on an AMD Ryzen AI Max+ 395 with 32 hardware threads. One reading four minutes after the runs gave a load average of 36.9 over the five minutes that hold them. The toolchain is `rustc 1.103.0-nightly (47a8f579a 2026-12-20)`. The [measurement](../../measurements/derivation-forms/README.md#run) gives the commands.

## Completeness and reuse

A verified inference can survive a stopped search. A negative answer from table completion needs a separate exhaustion argument. A complete consistency result requires a checked model, decision procedure or harmlessness evidence for every selected omitted unit. Transfer across a weaker lowering only in the established direction. Recheck proofs after any changed assumption. Require proof-independent provenance for observed facts.

Verify certificates in a fresh process without solver state. Perturb each of the snapshot, bound variable, reused permission, graph, equality choice, missing complement and final conclusion. Require a typed mismatch. Imported independent-tool evidence is handled solely by [release verification](../qualification/release-certification.md).

[Architecture index](../README.md)
