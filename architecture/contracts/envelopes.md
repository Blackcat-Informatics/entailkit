# Governing an investigation

An envelope constrains a single attempt. The investigation also carries an immutable upper permission boundary, an aggregate resource ledger and a finite continuation policy. Resolve effective permissions by intersection with the host grant. Reject a broader request explicitly. Content and generated suggestions cannot grant authority.

## Resource

Support deterministic ceilings on source units, expanded occurrences, steps, joins, facts, generated terms, branches, queue sizes, memory, proof bytes, numeric precision, communication and output. Include time, workers, devices and spill space where available. Account for admission, indexing, proof creation, checking, delivery and speculative work. Reserve before allocating, hold or release leases explicitly, and charge repeated attempts to the shared aggregate. Reserve enough control space to report stops. Measure a source in units that bound every pass over it: its declarations, the entries of the lists they hold and the bytes of its names. Charge each diagnostic to the step ceiling, so that a rejection is bounded like any other result. A deadline uses a host-supplied monotonic stop source. A missing required clock is an unavailable capability.

Distinguish a consumed proof premise from a unit of computing effort. Available capacity for an action is checked separately by its authority. Equal work ceilings are comparable only for the same accounting version. The version of a released engine, which each attempt names in `Attempt::engine`, is its accounting version. Two builds between releases can name one version and count differently, so a comparison of such builds names the build.

### Implemented ceilings

`ResourceEnvelope` states every ceiling that the library enforces. Every other ceiling above is a proposal. `ResourceEnvelope::UNBOUNDED` leaves each of them open, so a host names the ones that are to bind and takes the rest from it. A request that asks for more than its host grants is refused.

| Ceiling | Counts | Kind |
|---|---|---|
| `source_units` | Declarations, list entries and name bytes of a source | The size of one theory |
| `expanded_occurrences` | Term occurrences that the rules, claims and queries of a source expand to | The size of one theory |
| `steps` | Term nodes read or built, and lines of 64 bytes of stored rows read or written | A sum |
| `joins` | Candidate rows compared: each row that a join tests against its pattern or finds by its key, and each row that the checker tries for a literal of a body | A sum |
| `facts` | Rows of the relations that an evaluation holds, and the rows it holds a second time to find heights | A level |
| `term_bytes` | The names, types and terms that an operation states: the bytes of each name, and four bytes for the kind of each sort, symbol, variable, type and term and for each part it names. The label of a created node is a name | A level |
| `proof_bytes` | The evidence that an operation builds: eight bytes for each entry and 32 for each digest. An entry is a step, a row, a table, a level or a value that one of them names | A level |
| `memory` | Bytes requested: the capacity of each list times the size of its entry, with what the entries box. An ordered map counts at a bound for its number of entries. The control space of 4096 bytes is held from the start | A level |

A sum only grows. It counts the attempts that an attempt continues, and an investigation has one sum for all of its attempts. A level falls when the work releases what it holds. An attempt that continues another starts at the level that the continuation holds, and states that level as its peak also when it stops before it does anything. An interrupted join has counted the rows it found before the stop.

The sizes of terms and of evidence are those of their content at fixed widths. They are the same on every target, and they are not the memory that holds the content. `Evidence::bytes` and `TermStore::bytes` give the size of a finished value. An attempt over a prepared theory states no term and holds none: the ceiling on term bytes bounds `prepare` and a materialization. A chain of runs builds its evidence anew in each run, so the ceiling on proof bytes binds each run alone. The ceiling bounds what an operation builds and not what a caller presents: `verify` holds no proof bytes.

An operation reserves an amount before it takes it. A refused reservation changes nothing, and the operation stops there with `Stop::BudgetExhausted`, whose bound names the ceiling, states it and states the amount that would have been reached. `Stop::quantity` gives the quantity as a value. A stop decides nothing: no answer is negative because work ran out, no relation is reported as complete, and a check that stops is not a check that failed. What a stopped evaluation returns continues from its last whole step.

`Attempt::peak` and `Run::peak` state the greatest amount of each quantity that the work held. Under ceilings equal to these amounts and to the steps, the same work ends in the same result, and under any less it stops.

**Memory.** An operator holds the memory of what it returns, and whoever drops the value gives it back. A list that grows holds its new space before it requests it and gives the old space back after the entries have moved, so both count during the move. A merge of runs holds each block of its output while the runs it reads still count, and gives them back when the new run takes their place. The account therefore states the greatest amount held at one time, compaction included. After each whole step the level is that of the facts kept, and an attempt that continues another starts at that level. A continuation keeps its totals as it changes, so a stop and a resumed run state what is held without a pass over the rows.

The ceiling on memory covers every phase:

- **Setup.** The reading of a graph holds the names it copies, its maps and the draft. An admission holds its working lists, the terms, the rules, the claims and the occurrences, and each diagnostic with its path. A materialization drops the draft once the theory is admitted and holds the theory to its end. `Engine::prepare` holds the control space and the admission under the host grant, and refuses a theory that does not fit as any other above a ceiling.
- **Selection.** An attempt and a check hold the list of the selected scopes before they make it.
- **Search.** The runs, the joins, the candidates, the records and the maintenance of a change of scopes.
- **Evidence.** The certificate that a chase ends, each step and each table row while the evidence is built, and the finished evidence to the end of the attempt.
- **Checking.** The tables of the checker, sized from the evidence it is given and from the theory. The checker trusts no size that search states. What it establishes names the selected scopes, and the check holds that copy before it makes it: a judgment to the end of the attempt, the statement of a closure until the output is read. `verify` and `verify_closure` hold the control space from their start and stop on memory like any other operation.
- **Delivery.** The identity of each piece of evidence, the labels of created nodes, the triples and the lists of a report.

An operation whose size only a bound states holds the bound first and gives back what it did not take. A small fixed list, such as the scopes of a graph, is part of the control space. The account leaves out what the allocator itself uses and loses in fragments, the stack, and every value that belongs to the host: the graph, the request, a prepared theory that an attempt reads and evidence that a caller presents. It also leaves out the admission of a request that opens an investigation or that `Engine` answers directly, with its diagnostics, because that admission comes before the account, and the request that `Engine::admit` returns. An admission under a lease copies nothing of a request that it admits. The engine counts its own storage in safe code. A separate [allocation measurement](../../measurements/allocations-of-an-investigation/README.md#allocations-during-rdfs-materialization) compares the account with allocator requests on a small graph.

Memory ends at the address space of the host, also without a ceiling: a request beyond the longest list that the host can hold is refused as one above a ceiling. A size is computed without wrapping before it is held, so a host of 32 bits stops where a host of 64 bits continues, and neither returns a shortened result.

A memory ceiling below the control space stops an attempt before its first step. The space pays for the report of a stop and for the record that a later attempt continues from, so a stop at the ceiling needs none that was not held.

Counting is part of enforcement. Every quantity but memory is counted the same on every target. Memory follows the size of a pointer on the target, and the width of a column of ids follows the order in which a theory names its terms. Counting measures nothing of the host. A measurement of elapsed time or of physical memory is made outside the library and has no account here.

### Implemented step account

`Investigation` in the `entailkit` package owns the account of an investigation, and `Budget` and `Lease` in `entailkit-session` hold it. The rest of this section states what they do.

A step is a unit of computing effort. It is neither the price of an observation nor a premise that a proof consumes, and no field of the account counts either.

| Charge | Pays for | Made by |
|---|---|---|
| Admission | Checking what an attempt asks for: one step for the question, for each selected scope, for each negation operator and for each closure assumption | The investigation, once for itself and once for each attempt |
| Reading | Listing rules by the relation they conclude and claims by their relation, and reading rules, constants and selected scopes. For a chase, also the search for the certificate, and the check of a certificate that a continuation holds. For a materialization, also stating the graph, the axioms and the rules as a theory, the check of the certificate of its chase, and naming the terms of the graph again when it continues an earlier run | Evaluation, and the materialization |
| Maintenance | Moving held facts to another selection of scopes, with the sorted runs it rebuilds | Evaluation |
| Search | Deriving facts, with the sorted runs that index them | Evaluation |
| Evidence | Building derivations and interpretations. For an explanation, also the evaluation by height and its levels | Evaluation |
| Checking | Checking evidence, and the first check of the certificate of a chase | The kernel |
| Output | One step for a delivered report, and one for each entry of the evidence it delivers. For a materialization, one step for each step of the derivation or the chase, one for each created node and each term it was created for, and four for each triple of the closure. Under rules of a caller, also one step for each rule | The investigation, and the materialization |
| Stop | One step for a typed stop at a ceiling or on cancellation | The investigation |

**Join buffers.** A join reserves the entries of its fixed lists before it allocates each group. One entry costs one step on every target. Setup pays for the input runs, pattern positions and variables. Search pays for one seek per matching run, its key, spans and readers, a reader per column including the annotation, and one shared prefix key. The result pays for one column per variable and per matched literal. An empty result that opens only the variable list pays just for those entries. The solutions a body starts from pay for one entry per variable, and a reader of finished solutions pays for one per variable and per matched literal at its first read. A reader that is never read pays nothing. Passes over row data still pay by 64-byte lines. The work belongs to the charge that requests the join.

Indexing has no charge of its own. The lists of rules and claims are part of reading, and the sorted runs of a relation are part of the search or the maintenance that builds them.

`Engine::investigate`, `Engine::resume`, `Engine::explain` and `Engine::verify` make the five middle charges against the ceiling of their own request. They make no other charge and belong to no investigation.

`Engine::materialize`, `Engine::materialize_rif` and the operations that resume them belong to no investigation either. Each charges reading, search, evidence, checking and output, in this order, against its own ceiling. The reading under rules of a caller takes a step for each rule, besides those of its frames and their terms. None makes an admission, maintenance or stop charge. The steps of the runs that a resumed one continues count toward its ceiling. `Engine::verify_closure` charges checking alone, against the ceiling of the host grant.

`Engine::evaluate_sentences` charges search, evidence, checking and output for each sentence in turn, against its own ceiling. Search takes a step for each formula it enters, for each value that a part returns and for each argument. It takes one for each line of 64 bytes of the elements of the variables and of the choices it moves. Checking takes one step to begin and one for each such line of the elements of the variables. It takes a step for each formula it visits, for each argument, for each element a range is played for, for the end of each such range and for the end of each quantifier. It takes one for each element chosen before the decisive formula. Output takes one step for each sentence. Proof bytes hold the strategies, whose entries are their choices. `Engine::read_structure` makes its steps under the admission charge and `Engine::verify_sentence` under checking, each against the ceiling of the host grant.

**Leases.** The step ceiling of the opening request is the aggregate ceiling. An attempt runs only under a lease, which leaves the budget before the attempt starts. Each step below the ceiling is spent, reserved or remaining. Of two branches that ask for the same last steps, one receives them and the other receives a typed stop. What a lease leaves returns to the budget. A branch is speculative work and is charged whether or not its result is used.

**Joins.** The ceiling on joins of the opening request is an aggregate ceiling too. Joins are counted when they are made and no lease holds any, so a lease can stop because its siblings used what was left. `Balance::joins` states the sum. The ceilings on facts, term bytes and proof bytes bind each attempt alone.

**Memory of an investigation.** The ceiling on memory holds for all that the investigation keeps at one time: every attempt and check in progress, every branch, every continuation, the receipts and one control space beside that of each lease. No lease reserves memory. A branch holds its copy of the selection, the list of its scopes and the room for its receipts before it makes them, and gives them back when it is dropped before it runs. The diagnostics of a refused attempt are held in the same way. Where there is no room for them, the attempt is refused with a stop on memory. Each byte counts once: an attempt takes over the memory of the continuation it starts from and hands the memory of the one it leaves to that value. `Continuation::try_clone` reserves the copy on the same budget before copying any facts. If the copy would exceed the memory ceiling, it returns a memory stop and leaves the original and the account unchanged. Dropping a continuation releases its share. The statement gives the greatest memory held at one time as the peak memory, and what the continuations and the records hold now as the retained state. A continuation that `Engine::resume` takes leaves the account.

**Room for a stop.** The budget holds back one step to state that a lease was refused. The first refusal spends it, and a later refusal states the same fact and spends nothing. Each lease holds back one step to state how its attempt ended, which a cancelled attempt can still spend. No attempt can take either.

**Extensions.** A lease states new steps, and the work carried from earlier attempts comes on top. The ceiling on a chain of attempts is therefore never above the aggregate ceiling. Two branches from one continuation carry the same earlier work, and the aggregate counts it once.

**Receipts and the aggregate.** Each attempt that ran has a receipt. The aggregate also holds charges that no receipt states: the admission of the investigation, the checks of presented evidence, what an attempt that was not admitted paid, the admission of a released branch and the stop of the first refused lease. The receipts and these charges sum to the aggregate.

**Replay.** The replayed steps of an attempt are those that reach a point the investigation had already paid to reach under the same selection of scopes, whichever attempt paid: the one it continues, another branch or an earlier first attempt. They are part of the charges above and not a charge of their own.

- The reading of an attempt that continues from facts is replay in full, also where the attempt before it stopped inside its reading. The reading of an attempt that starts from nothing is replay as far as an earlier attempt from nothing under the selection read.
- The reading of an attempt that continues a chase includes a check of the certificate it holds, and is replay in full. A continuation holds a chase only once the theory was read whole, so none of that reading is new. An attempt that stopped before leaves nothing, and the next one starts from nothing.
- Every other step is replay as far as an earlier attempt from the same facts under the selection went.
- Once an attempt has built evidence under a selection, the facts of the selection are complete, and all reading, maintenance and search under it are replay.

An attempt that explains its answer takes the steps of any other attempt until its evidence begins. From there its steps repeat only those of an earlier attempt that explained, and the evidence of any other attempt repeats only that of its kind. The evaluation by height is no part of a continuation, so an attempt that stops inside it leaves nothing of it to a later one.

Where every attempt under one selection asks for the same kind of evidence and starts from nothing or continues another attempt under it, and the first attempt read the theory whole, the replayed steps are exactly what the attempts spend beyond one uninterrupted attempt that ends where the furthest of them ends, besides the admission and the end of each attempt.

Two repetitions are not recognized. Work repeated under another selection is not replay, except the reading of an attempt that continues from facts. Attempts that reach one selection by different routes, from nothing or from the facts of another selection, are not compared before the facts of the selection are complete, and evidence built again on another route is not replay.

**Idle attempts.** An attempt did new useful work when it delivered evidence that the investigation had not delivered under the selection. It also did when it moved the facts or their place in the search beyond where an earlier attempt on its route had moved them, while the facts of the selection were not complete. Any other attempt is idle, a first attempt included. A step that only shows that a stratum adds no fact is useful once. An attempt that reaches a selection by a route of its own is not idle for that reason alone while the facts are incomplete, even where another route holds the same facts.

**What a stop leaves.** Each piece of evidence is paid for right after its check. Evidence checked and paid for before a stop is delivered with its judgment and its contract, and the side it does not settle stays open. Evidence that was not checked in time is not delivered. The report of a stopped attempt is undetermined.

**Independence.** The scopes of the opening request are the permission boundary. An attempt that selects another scope is refused, whatever steps remain and whatever the host grants. An attempt states only its scopes and its steps, so it cannot change the question, the contract or the value envelope. A request with a hard value constraint is refused, because nothing enforces one.

**Not counted.** Preparation of a theory precedes the investigation and is bounded by the host grant. The prepared theory, the requests and the evidence that an attempt delivered belong to the host, and the peak memory and the retained state of a statement leave them out. The engine performs no external acquisition and calls no model, so the account has no field for either. Each gains a charge with the operation that makes it.

## Epistemic

Select sources, roles, dates, context and permitted assumptions. Specify acceptable evidence grades, closure, entailment direction, precision, trust, disclosure and acceptable disagreement. Compute over the authorized view before retrieval, ranking or explanation. Losing access invalidates affected sessions. A change in admissible sources requires new coverage checks even if an existing proof still checks.

## Value

Select the issuer and scope of each hard prohibition or obligation. Require satisfaction of all hard constraints. Keep unknown compliance unresolved. If incompatible, report the conflicting commitments and allowed remedies. Apply a named preference order only to admissible candidates. Use lexicographic order when specified, Pareto dominance for incomparable dimensions and a weighted objective only with explicit units, conversion and weights. Record dominated alternatives and the reason where requested.

## Continuation policies

The three policies are proposals. The library stops an attempt with a continuation, and the caller chooses each extension and each branch.

- `stop` delivers the current result and stops.
- `recommend` is the default. Deliver the best checked material, binding limits and authorized or approval-dependent alternatives with incremental costs. No option runs automatically.
- `follow` accepts an explicitly authorized finite acyclic graph of attempts. Each edge names a typed trigger, permitted delta, maximum additional spend and stopping rule. Apply the first eligible edge in declared priority order. Break stable ordering ties by edge ID. An unavailable or ineligible edge cannot relax policy.

For example, after saturated joins exhaust their allowance, attempt a preauthorized demand plan within the remaining budget. If the question still depends on conflicting authorities, evaluate two expressly permitted readings in separate branches. Stop before consulting another authority or changing a prohibition unless that exact transition is authorized. A cancellation, invalid input or failed certificate ends the affected execution. A strategy failure never turns into silent semantic fallback.

Keep the full original attempt receipt. Resume an identical contract from a compatible continuation. A budget extension creates a newly bound child with explicit carry-forward accounting. Import state only after checking the original scope, algorithm version and prefix invariants. An investigation refuses a continuation of another snapshot, of another preparation or question, and of an attempt that its budget did not pay for. Any semantic change re-admits the inputs and independently checks reusable evidence under the child contract. Return all branch results separately. Test cancellation during authorization, exhaustion during checking, mismatched snapshots and two children competing for the last resource lease.

[Architecture index](../README.md)
