# Governing an investigation

An envelope constrains a single attempt. The investigation also carries an immutable upper permission boundary, an aggregate resource ledger and a finite continuation policy. Resolve effective permissions by intersection with the host grant. Reject a broader request explicitly. Content and generated suggestions cannot grant authority.

## Resource

Support deterministic ceilings on source units, expanded occurrences, steps, joins, facts, generated terms, branches, queue sizes, memory, proof bytes, numeric precision, communication and output. Include time, workers, devices and spill space where available. Account for admission, indexing, proof creation, checking, delivery and speculative work. Reserve before allocating, hold or release leases explicitly, and charge repeated attempts to the shared aggregate. Reserve enough control space to report stops. Measure a source in units that bound every pass over it: its declarations, the entries of the lists they hold and the bytes of its names. Charge each diagnostic to the step ceiling, so that a rejection is bounded like any other result. A deadline uses a host-supplied monotonic stop source. A missing required clock is an unavailable capability.

Distinguish a consumed proof premise from a unit of computing effort. Available capacity for an action is checked separately by its authority. Equal work ceilings are comparable only for the same accounting version.

### Implemented step account

The library counts steps and no other resource across attempts. `Investigation` in the `entailkit` package owns the account, and `Budget` and `Lease` in `entailkit-session` hold it. The rest of this section states what they do. Every other ceiling above is a proposal, except the source and occurrence ceilings, which bound one theory.

A step is a unit of computing effort. It is neither the price of an observation nor a premise that a proof consumes, and no field of the account counts either.

| Charge | Pays for | Made by |
|---|---|---|
| Admission | Checking what an attempt asks for: one step for the question, for each selected scope, for each negation operator and for each closure assumption | The investigation, once for itself and once for each attempt |
| Reading | Listing and reading rules, claims, constants and selected scopes | Evaluation |
| Maintenance | Moving held facts to another selection of scopes | Evaluation |
| Search | Deriving facts | Evaluation |
| Evidence | Building derivations and interpretations | Evaluation |
| Checking | Checking evidence | The kernel |
| Output | One step for a delivered report, and one for each entry of the evidence it delivers | The investigation |
| Stop | One step for a typed stop at a ceiling or on cancellation | The investigation |

`Engine::investigate`, `Engine::resume` and `Engine::verify` make the five middle charges against the ceiling of their own request. They make no other charge and belong to no investigation.

**Leases.** The step ceiling of the opening request is the aggregate ceiling. An attempt runs only under a lease, which leaves the budget before the attempt starts. Each step below the ceiling is spent, reserved or remaining. Of two branches that ask for the same last steps, one receives them and the other receives a typed stop. What a lease leaves returns to the budget. A branch is speculative work and is charged whether or not its result is used.

**Room for a stop.** The budget holds back one step to state that a lease was refused. The first refusal spends it, and a later refusal states the same fact and spends nothing. Each lease holds back one step to state how its attempt ended, which a cancelled attempt can still spend. No attempt can take either.

**Extensions.** A lease states new steps, and the work carried from earlier attempts comes on top. The ceiling on a chain of attempts is therefore never above the aggregate ceiling. Two branches from one continuation carry the same earlier work, and the aggregate counts it once.

**Replay.** The replayed steps of an attempt are those that repeat work already charged: the reading of an attempt that continues from facts, and the steps the earlier attempt spent after the last step it applied. They are part of the charges above and not a charge of their own. Over a chain of extensions under one selection whose first attempt read the theory whole, they are exactly what the chain spends beyond one uninterrupted attempt, besides the admission and the end of each attempt. Work repeated under another selection is not recognized as replay. An attempt that continues another, applies no step to the facts and delivers no new evidence is recorded as having done no new useful work. A step that only shows that a stratum adds no fact is useful, because no later attempt repeats it.

**What a stop leaves.** Each piece of evidence is paid for right after its check. Evidence checked and paid for before a stop is delivered with its judgment and its contract, and the side it does not settle stays open. Evidence that was not checked in time is not delivered. The report of a stopped attempt is undetermined.

**Independence.** The scopes of the opening request are the permission boundary. An attempt that selects another scope is refused, whatever steps remain and whatever the host grants. An attempt states only its scopes and its steps, so it cannot change the question, the contract or the value envelope. A request with a hard value constraint is refused, because nothing enforces one.

**Not counted.** The statement of an investigation marks peak memory and retained state as not counted. Preparation of a theory precedes the investigation and is bounded by the host grant. The engine performs no external acquisition and calls no model, so the account has no field for either. Each gains a charge with the operation that makes it.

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
