// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The public entry points.

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_contract::{
    Capabilities, ClosureKey, EpistemicEnvelope, HostGrant, Operation, ResourceEnvelope, Selection,
    Status, alternatives,
};
use entailkit_core::{
    Account, Amounts, Bound, Diagnostic, Digest, Kind, Levels, Quantity, Scratch, SourcePath,
    bytes_of, grow, map_bytes,
};
use entailkit_datalog::{Halt, Materialization, Proofs, evaluate};
use entailkit_evidence::{
    Body, Charge, Completeness, Evaluation, Evidence, Information, Meter, Mismatch, Preservation,
    Refusals, Spend, Stop, Work,
};
use entailkit_ir::{PreparedTheory, ScopeId, Sign, TheoryDraft, TheoryError, Unprepared, compile};
use entailkit_kernel::{Finding, Inputs, Judgment, Refusal, check};
use entailkit_session::{CONTROL, Cancellation, Carried, Ledger};

use crate::held::{Held, Open, opened};
use crate::rejection::{Cause, Rejection};
use crate::report::{
    Attempt, Checked, Continuation, Identities, Input, Obligations, Report, Side, Unverified,
};
use crate::request::{AdmittedRequest, Asked, Request, RequestError};

/// The operations of an engine with the status of each.
///
/// An operation is listed as available only when it can be called and its
/// result does not rest on an unchecked search. `investigate`, `resume` and
/// `verify` are limited to the fragments named by [`FRAGMENT`] and
/// [`CHASED`], `explain` to [`FRAGMENT`] alone, `materialize` and
/// `resume_materialization` to the profiles of the entailment package,
/// `materialize_rif` and `resume_rif` to the rules that it admits, and
/// `verify_closure` to the closures of both. `read_structure`,
/// `evaluate_sentences` and `verify_sentence` are limited to
/// [`SENTENCES`](crate::finite::SENTENCES).
const OPERATIONS: [Operation; 14] = [
    Operation {
        id: "prepare",
        status: Status::Available,
    },
    Operation {
        id: "admit",
        status: Status::Available,
    },
    Operation {
        id: "investigate",
        status: Status::Limited,
    },
    Operation {
        id: "resume",
        status: Status::Limited,
    },
    Operation {
        id: "explain",
        status: Status::Limited,
    },
    Operation {
        id: "verify",
        status: Status::Limited,
    },
    Operation {
        id: "materialize",
        status: Status::Limited,
    },
    Operation {
        id: "resume_materialization",
        status: Status::Limited,
    },
    Operation {
        id: "materialize_rif",
        status: Status::Limited,
    },
    Operation {
        id: "resume_rif",
        status: Status::Limited,
    },
    Operation {
        id: "verify_closure",
        status: Status::Limited,
    },
    Operation {
        id: "read_structure",
        status: Status::Limited,
    },
    Operation {
        id: "evaluate_sentences",
        status: Status::Limited,
    },
    Operation {
        id: "verify_sentence",
        status: Status::Limited,
    },
];

/// The fragment that `investigate`, `resume` and `explain` decide and
/// `verify` checks.
const FRAGMENT: &str = "signed rules over constants and rule variables";

/// The fragment that `investigate` and `resume` decide and `verify` checks
/// for a theory with an existential rule, with the bounds of the procedure.
const CHASED: &str = "signed and existential rules over constants and rule variables, \
    whose chase weak, joint, restricted joint, super-weak or model-summarizing acyclicity \
    certifies to end; \
    a chase is resumed over the scopes it began with, and no derivation of it is explained";

/// The procedure that searches for evidence.
pub(crate) const STRATEGY: &str = "bottom-up derivation to a fixpoint by stratum";

/// The procedure that searches for evidence of least height.
const BY_HEIGHT: &str =
    "bottom-up derivation to a fixpoint by stratum, then by height up to the question";

/// The procedure that chases a theory with an existential rule.
pub(crate) const BY_CHASE: &str =
    "restricted chase of the whole theory under a termination certificate, by pass";

/// The name and version of this engine.
pub(crate) const ENGINE: &str = concat!("entailkit ", env!("CARGO_PKG_VERSION"));

/// The faults of one admission.
pub(crate) type Faults = Vec<Diagnostic<Cause>>;

/// The account of a preparation, which is no attempt. A refusal is a fault
/// of the draft under the grant.
struct Preparation(Levels);

impl Account for Preparation {
    type Stop = Bound;

    /// The admission counts its steps against the grant itself.
    fn spend(&mut self, _: u64) -> Result<(), Bound> {
        Ok(())
    }

    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Bound> {
        self.0.hold(quantity, amount)
    }

    fn release(&mut self, quantity: Quantity, amount: u64) {
        self.0.release(quantity, amount);
    }
}

/// An engine bound to the grant of its host.
///
/// An engine holds no theory and no mutable state. It reads nothing but the
/// values passed to its operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Engine {
    grant: HostGrant,
}

impl Engine {
    /// Creates an engine that admits nothing broader than `grant`.
    #[must_use]
    pub const fn new(grant: HostGrant) -> Self {
        Self { grant }
    }

    /// The upper boundary the host set.
    #[must_use]
    pub const fn grant(&self) -> &HostGrant {
        &self.grant
    }

    /// Lists the operations with the status of each, and the semantic
    /// alternatives with the admission status and the evaluation status of
    /// each.
    ///
    /// An alternative whose admission is implemented can be selected. A
    /// result exists only where an operation that produces it is
    /// implemented and the evaluation of the alternative is too.
    #[must_use]
    pub fn discover(&self) -> Capabilities {
        Capabilities {
            operations: OPERATIONS.to_vec(),
            alternatives: alternatives(),
        }
    }

    /// Checks a draft under a selection and returns the theory it states.
    ///
    /// The draft is admitted under the resource ceilings of the host grant.
    ///
    /// # Errors
    ///
    /// Returns a [`Rejection`] with the diagnostics of the selection, or,
    /// for an admissible selection, those of the draft. One fault of a
    /// draft can hide another: a draft above the source ceiling is not
    /// read, an application reports the first of its arguments at fault,
    /// and nothing is reported after the step ceiling is passed.
    pub fn prepare(
        &self,
        draft: &TheoryDraft,
        selection: &Selection,
    ) -> Result<PreparedTheory, Rejection> {
        let resource = &self.grant.resource;
        let mut account = Preparation(Levels::new(resource.quantities()));
        let stopped = |bound| {
            let cause = Cause::Theory(TheoryError::CeilingReached);
            let fault = Diagnostic::new(Kind::LimitExceeded, SourcePath::root(), cause);
            Rejection::new(vec![fault.with_bound(bound)])
        };
        account.hold(Quantity::Memory, CONTROL).map_err(stopped)?;
        // The resolved contract owns the closure keys. The other choices
        // have fixed bounds and fit the control space.
        let nodes = map_bytes::<ClosureKey>(selection.closure.len());
        let copied = selection.closure.iter().fold(nodes, |bytes, key| {
            bytes
                .saturating_add(key.predicate.len() as u64)
                .saturating_add(key.context.len() as u64)
        });
        account.hold(Quantity::Memory, copied).map_err(stopped)?;
        let contract = selection.resolve().map_err(|faults| {
            Rejection::charged(faults, Cause::Contract, &mut account).unwrap_or_else(stopped)
        })?;
        match compile(draft, &contract, resource, &mut account) {
            Ok(theory) => Ok(theory),
            Err(Unprepared::Stopped(bound)) => Err(stopped(bound)),
            Err(Unprepared::Faults(faults)) => {
                Err(Rejection::charged(faults, Cause::Theory, &mut account).unwrap_or_else(stopped))
            }
        }
    }

    /// Checks a request against a prepared theory and the host grant.
    ///
    /// # Errors
    ///
    /// Returns a [`Rejection`] with one diagnostic for each fault: a
    /// question that is not a query of the theory, a scope the theory does
    /// not declare, a question scope the epistemic envelope does not
    /// select, a contract that is inadmissible or is not the contract of
    /// the theory, an envelope broader than the grant, a hard value
    /// constraint, and a theory larger than a ceiling of the request.
    pub fn admit(
        &self,
        theory: &PreparedTheory,
        request: &Request,
    ) -> Result<AdmittedRequest, Rejection> {
        let envelopes = &request.envelopes;
        let parts = (envelopes.resource, &envelopes.epistemic);
        let (mut asked, scope) = self.vet(theory, request, parts)?;
        let contract = request.contract.resolve();
        let contract = contract.map_err(|faults| Rejection::lift(faults, Cause::Contract))?;
        asked.premises = listed(theory, &envelopes.epistemic);
        Ok(AdmittedRequest {
            theory: theory.snapshot(),
            scope,
            contract,
            asked,
        })
    }

    /// Checks a request as [`Engine::admit`] does, with ceilings and scopes
    /// in place of its own. It copies nothing of a request that it admits:
    /// the list of the premises is empty, and the caller fills it once its
    /// memory is held.
    pub(crate) fn vet(
        &self,
        theory: &PreparedTheory,
        request: &Request,
        (resource, epistemic): (ResourceEnvelope, &EpistemicEnvelope),
    ) -> Result<(Asked, ScopeId), Rejection> {
        let mut faults = Faults::new();
        let question = match theory.query(request.question) {
            Ok(query) => Some(*query),
            Err(error) => {
                let path = SourcePath::root().field("question");
                faults.push(invalid(path, RequestError::Question(error)));
                None
            }
        };
        let scope = scopes(theory, request, epistemic, &mut faults);
        let contract = contract(theory, &request.contract, &mut faults);
        let value = &request.envelopes.value;
        let granted = self.grant.check_parts(&resource, epistemic, value);
        faults.extend(
            granted
                .into_iter()
                .map(|fault| fault.map_cause(Cause::Contract)),
        );
        budgets(theory, &resource, &mut faults);
        match (question, scope, contract) {
            (Some(question), Some(scope), Some(contract)) if faults.is_empty() => {
                let asked = Asked {
                    question,
                    premises: Box::default(),
                    contract,
                    resource,
                };
                Ok((asked, scope))
            }
            _ => Err(Rejection::new(faults)),
        }
    }

    /// Checks a request with its own envelopes.
    fn asked(&self, theory: &PreparedTheory, request: &Request) -> Result<Asked, Rejection> {
        let envelopes = &request.envelopes;
        let parts = (envelopes.resource, &envelopes.epistemic);
        self.vet(theory, request, parts).map(|(asked, _)| asked)
    }

    /// Answers the question of a request from the asserted claims of the
    /// scopes its epistemic envelope selects.
    ///
    /// The request is admitted first. The attempt then searches for
    /// evidence and checks every piece of it, and both charge the step
    /// ceiling of the request. The report holds only evidence the checker
    /// accepted, and its `information` is read from the judgments of the
    /// checker: a search that finds nothing decides nothing.
    ///
    /// The attempt covers atoms whose arguments are constants or rule
    /// variables, in rules whose body binds every variable. A rule set can
    /// read its own conclusions: the search derives its least model. A
    /// question that depends on anything else is reported as unsupported
    /// and is not evaluated.
    ///
    /// A theory with an existential rule is chased whole, whatever the
    /// question depends on. The attempt first searches for a
    /// [`TerminationCertificate`](entailkit_evidence::TerminationCertificate)
    /// and checks it. A theory that no implemented criterion certifies is
    /// reported as
    /// [`Unsupported::Uncertified`](entailkit_evidence::Unsupported::Uncertified)
    /// before the first pass, which does not state that a chase of it
    /// diverges. The report of a completed chase holds one piece of
    /// evidence for both sides, its
    /// [`Report::closure`](crate::Report::closure). A question about an atom
    /// it does not hold does not follow, because the checker accepted the
    /// closure and not because the chase found nothing.
    ///
    /// The attempt stops at the first reservation after `cancellation` is
    /// set, and at the first reservation that would pass a ceiling of the
    /// request.
    /// A stopped attempt reports the work it consumed, no evidence, an
    /// undetermined answer and a continuation.
    #[must_use]
    pub fn investigate(
        &self,
        theory: &PreparedTheory,
        request: &Request,
        cancellation: &Cancellation,
    ) -> Report {
        match self.asked(theory, request) {
            Ok(asked) => attempt(theory, request, asked, None, Proofs::Kept, cancellation),
            Err(rejection) => Report::invalid(rejection, None),
        }
    }

    /// Answers the question of a request with derivations of least height.
    ///
    /// The attempt is that of [`Engine::investigate`], or that of
    /// [`Engine::resume`] when a continuation is given, and it gives the
    /// same answer and the same countermodel. A proof and a counterproof
    /// are an
    /// [`Explanation`](entailkit_evidence::Explanation): a derivation in
    /// which each step names the identity of its claim or its rule, with the
    /// levels from which the checker establishes that no derivation of the
    /// question with that sign is lower. A question that does not follow
    /// with a sign has a countermodel for it and no explanation. A question
    /// of a theory with an existential rule is reported as unsupported, and
    /// that report returns no continuation, also when it was given one.
    ///
    /// The explanation follows the theory, the question and the selected
    /// scopes. The attempts a continuation came from do not change it.
    /// Where several derivations have the least height, a claim comes
    /// before a rule and the least claim by identity is taken. Of several
    /// rule applications the one taken is the least by the identity of the
    /// rule, then by the place of the last body literal whose premise is of
    /// the height below, then by the rows of its premises, compared in body
    /// order by the digests of their terms. The rule holds for every step.
    ///
    /// The engine keeps no height. After the search each attempt evaluates
    /// the relations the question depends on once more, from the claims of
    /// the selected scopes up to the height of the question, and charges
    /// that to [`Charge::Evidence`]. A further question, one about another
    /// fact that the same evaluation derived included, takes an attempt of
    /// its own from the start.
    ///
    /// An attempt that stops reports no evidence. Its continuation holds
    /// the facts of the search and nothing of the evaluation by height,
    /// which a later attempt starts again.
    #[must_use]
    pub fn explain(
        &self,
        theory: &PreparedTheory,
        request: &Request,
        continuation: Option<Continuation>,
        cancellation: &Cancellation,
    ) -> Report {
        match self.continued(theory, request, continuation) {
            Ok((asked, held)) => attempt(
                theory,
                request,
                asked,
                held,
                Proofs::LeastHeight,
                cancellation,
            ),
            Err(report) => *report,
        }
    }

    /// Continues an attempt from the continuation of an earlier report.
    ///
    /// The request is admitted first. It asks the question of the
    /// continuation, and `theory` is the prepared theory whose attempt
    /// returned the continuation. The attempt starts from the facts the
    /// continuation holds and from the work it records, so the step
    /// ceiling of the request bounds the work of every attempt in the
    /// chain together, and the report states the total and the part it
    /// carried. A stopped attempt is resumed under a request with a higher
    /// ceiling.
    ///
    /// A resumed attempt ends with the facts an uninterrupted attempt ends
    /// with and reports the same evidence. Every attempt first lists every
    /// rule and every claim of the theory and reads the rules the question
    /// depends on, and it charges that reading. Work the earlier attempt
    /// spent after the last whole step it applied is spent again, and the
    /// attempt that reports evidence builds and checks it in full. A chain
    /// of attempts therefore consumes more than one uninterrupted attempt,
    /// and it advances only when the ceiling exceeds the work the
    /// continuation records by at least that reading and the next whole
    /// step.
    ///
    /// A request that selects other scopes than the request the
    /// continuation came from maintains the facts: the asserted claims of
    /// a scope that left are withdrawn, those of a scope that joined are
    /// added, and every fact that rested only on a withdrawn claim is
    /// removed, a cycle of facts that rested on each other included. The
    /// attempt then answers the question from the new selection.
    ///
    /// The continuation of a theory with an existential rule holds the
    /// certificate the checker accepted and the committed passes of the
    /// chase. It holds the pass in progress up to its last commit, and
    /// either every trigger that fires in a pass or none. The certificate,
    /// the reading of the theory and the start of the first pass are one
    /// whole step, so an attempt that stops before their end leaves a
    /// continuation from which the certification starts again. A resumed
    /// attempt checks the held certificate before any pass, as part of its
    /// reading. A chase is not maintained: a request that selects other
    /// scopes is refused, because a row that left could make a trigger
    /// active that had not fired.
    ///
    /// A continuation belongs to the prepared theory whose attempt
    /// returned it, because its facts name the terms of that preparation.
    /// A request that is not admitted, a continuation of another question,
    /// a continuation of another prepared theory and a chase over other
    /// scopes give an invalid report that returns the continuation
    /// unchanged. A second
    /// preparation of the same theory has the same snapshot and is
    /// another prepared theory.
    #[must_use]
    pub fn resume(
        &self,
        theory: &PreparedTheory,
        request: &Request,
        continuation: Continuation,
        cancellation: &Cancellation,
    ) -> Report {
        match self.continued(theory, request, Some(continuation)) {
            Ok((asked, held)) => attempt(theory, request, asked, held, Proofs::Kept, cancellation),
            Err(report) => *report,
        }
    }

    /// Admits a request with the continuation it comes with. A request that
    /// is refused, or whose continuation is of another preparation or
    /// question or is a chase over other scopes, gives the invalid report
    /// that returns the continuation.
    fn continued(
        &self,
        theory: &PreparedTheory,
        request: &Request,
        continuation: Option<Continuation>,
    ) -> Result<(Asked, Option<Continuation>), Box<Report>> {
        let asked = match self.asked(theory, request) {
            Ok(asked) => asked,
            Err(rejection) => return Err(Box::new(Report::invalid(rejection, continuation))),
        };
        let question = theory.terms().digest(asked.question.goal).ok();
        let preparation = asked.question.goal.generation();
        let foreign = |held: &Continuation| {
            if held.preparation != preparation || Some(held.question) != question {
                Some(RequestError::Continuation)
            } else if held
                .state
                .continues(request.envelopes.epistemic.scopes.iter().map(AsRef::as_ref))
            {
                None
            } else {
                Some(RequestError::ChasedSelection)
            }
        };
        if let Some(error) = continuation.as_ref().and_then(foreign) {
            let fault = invalid(SourcePath::root().field("continuation"), error);
            let rejection = Rejection::new(vec![fault]);
            return Err(Box::new(Report::invalid(rejection, continuation)));
        }
        Ok((asked, continuation))
    }

    /// Checks one piece of evidence about the question of a request.
    ///
    /// The request is admitted first. The check reconstructs what the
    /// evidence establishes from the theory, the question and the selected
    /// scopes. It runs no search and trusts nothing the evidence states.
    /// The resource ceilings of the request apply to the check.
    ///
    /// # Errors
    ///
    /// Returns [`Unverified::Input`] for a request that is not admitted,
    /// [`Unverified::Mismatch`] with the first obligation the evidence
    /// fails, and [`Unverified::Stopped`] when the check exhausts a resource
    /// ceiling. [`Stop::quantity`] identifies a quantity other than steps.
    pub fn verify(
        &self,
        theory: &PreparedTheory,
        request: &Request,
        evidence: &Evidence,
    ) -> Result<Judgment, Unverified> {
        let mut asked = self.asked(theory, request).map_err(Unverified::Input)?;
        let (steps, quantities) = (asked.resource.steps, asked.resource.quantities());
        let mut ledger = Ledger::new(steps, quantities, &Cancellation::new());
        asked.premises = premises(theory, &request.envelopes.epistemic, &mut ledger)
            .map_err(Refusal::Stopped)?;
        Ok(check(&inputs(theory, &asked), evidence, &mut ledger)?)
    }
}

/// What a check of evidence about an admitted request reads.
pub(crate) fn inputs<'a>(theory: &'a PreparedTheory, asked: &'a Asked) -> Inputs<'a> {
    Inputs {
        theory,
        question: asked.question,
        premises: &asked.premises,
    }
}

/// Runs one attempt on an admitted request, from a continuation or from
/// nothing, under the step ceiling of the request.
fn attempt(
    theory: &PreparedTheory,
    request: &Request,
    mut asked: Asked,
    continuation: Option<Continuation>,
    proofs: Proofs,
    cancellation: &Cancellation,
) -> Report {
    let carried = continuation.as_ref().map(Continuation::carried);
    let carried = carried.unwrap_or_default();
    let epistemic = &request.envelopes.epistemic;
    let state = match continuation {
        Some(continuation) => continuation.state,
        None => Held::new(theory, epistemic.scopes.iter().map(AsRef::as_ref)),
    };
    let (steps, quantities) = (asked.resource.steps, asked.resource.quantities());
    let mut ledger = Ledger::carrying(steps, quantities, carried, cancellation);
    let listed = premises(theory, epistemic, &mut ledger).map(|listed| asked.premises = listed);
    let paid = (listed, Delivery::Unpriced);
    let ran = run(theory, &asked, state, proofs, paid, &mut ledger);
    let used = Used {
        carried,
        spend: ledger.spend(),
        peak: ledger.levels().peak(),
    };
    conclude(theory, &asked, &used, ran).0
}

/// What one attempt used.
pub(crate) struct Used {
    pub(crate) carried: Carried,
    pub(crate) spend: Spend,
    pub(crate) peak: Amounts,
}

/// What the search and the checks of one attempt left.
pub(crate) struct Ran {
    /// The content identity of the question, or `None` for a question of
    /// another theory.
    question: Option<Digest>,
    proofs: Proofs,
    /// What a later attempt can continue from.
    pub(crate) state: Held,
    /// The evidence the checker accepted, before a halt when there was one.
    pub(crate) settled: Settled,
    pub(crate) halt: Option<Halt>,
}

/// Searches for evidence, from what an earlier attempt left or from
/// [`Held::new`], and checks what the search proposes. Both charge the meter.
/// An attempt whose premises could not be held stops at once.
pub(crate) fn run(
    theory: &PreparedTheory,
    asked: &Asked,
    mut state: Held,
    proofs: Proofs,
    (listed, delivery): (Result<(), Stop>, Delivery),
    meter: &mut dyn Meter,
) -> Ran {
    let inputs = inputs(theory, asked);
    let question = theory.terms().digest(asked.question.goal).ok();
    let (goal, premises) = (&asked.question, &asked.premises);
    let mut settled = Settled::default();
    // No derivation of least height is defined over the rows of a chase, so a
    // request for one reaches the evaluator, which refuses the theory.
    let mut refused = Materialization::default();
    let opened = listed.and_then(|()| opened(meter));
    let opened = opened.and_then(|()| state.open(meter));
    let opened = opened.map_err(Halt::Stopped);
    let found = opened.and_then(|open| match (open, question) {
        (_, None) => Err(Halt::Failed(Mismatch::Foreign)),
        (Open::Chase(chased, refusals), _) if proofs == Proofs::Kept => {
            chased.answer(&inputs, refusals, meter)
        }
        (Open::Chase(..), _) => evaluate(theory, goal, premises, &mut refused, proofs, meter),
        (Open::Facts(facts), _) => evaluate(theory, goal, premises, facts, proofs, meter),
    });
    let found =
        found.and_then(|proposals| accept(&inputs, proposals, delivery, meter, &mut settled));
    state.discard_unopened();
    Ran {
        question,
        proofs,
        state,
        settled,
        halt: found.err(),
    }
}

/// The halt of an attempt whose own proposal the checker refused, which is a
/// fault of the engine, or whose check stopped.
pub(crate) const fn halt(refusal: Refusal) -> Halt {
    match refusal {
        Refusal::Stopped(stop) => Halt::Stopped(stop),
        Refusal::Mismatch(mismatch) => Halt::Failed(mismatch),
    }
}

/// The report of an attempt, and the evidence the checker accepted before
/// the attempt stopped. The report holds a continuation when the attempt
/// ran to its end and when it stopped.
pub(crate) fn conclude(
    theory: &PreparedTheory,
    asked: &Asked,
    used: &Used,
    ran: Ran,
) -> (Report, Vec<Checked>) {
    let Used {
        carried,
        spend,
        peak,
    } = *used;
    let work = Work {
        steps: carried.work.steps.saturating_add(spend.work().steps),
    };
    let attempt = ran.question.map(|question| Attempt {
        snapshot: theory.snapshot(),
        contract: asked.contract,
        question,
        budget: asked.resource,
        work,
        carried: carried.work,
        spend,
        peak,
        strategy: match (&ran.state, ran.proofs) {
            (Held::Chase { .. }, Proofs::Kept) => BY_CHASE,
            (Held::Facts(_), Proofs::Kept) => STRATEGY,
            (_, Proofs::LeastHeight) => BY_HEIGHT,
        },
        engine: ENGINE,
    });
    let refusals = ran.state.refusals();
    let kept = matches!(ran.halt, None | Some(Halt::Stopped(_)));
    let held = ran.question.filter(|_| kept);
    let continuation = held.map(|question| Continuation {
        preparation: asked.question.goal.generation(),
        snapshot: theory.snapshot(),
        program: theory.program(),
        question,
        work,
        joins: peak.of(Quantity::Joins),
        state: ran.state,
        origin: None,
    });
    let (found, surviving) = match ran.halt {
        None => (Ok(ran.settled), Vec::new()),
        Some(halt @ Halt::Stopped(_)) => (Err(halt), ran.settled.checked),
        Some(halt) => (Err(halt), Vec::new()),
    };
    let mut report = report(found, attempt.as_ref());
    report.continuation = continuation;
    report.refusals = refusals;
    (report, surviving)
}

/// The report of an attempt that ended with checked evidence or with a
/// halt, without a continuation. An attempt whose checked evidence leaves
/// a sign of the question undecided is incomplete.
pub(crate) fn report(found: Result<Settled, Halt>, attempt: Option<&Attempt>) -> Report {
    let (evaluation, completeness, preservation, information) = match &found {
        Ok(settled) => {
            let information = settled.information();
            let completeness = match information {
                Information::Undetermined => Completeness::Incomplete,
                _ => Completeness::Complete {
                    fragment: settled.fragment(),
                },
            };
            let exact = Preservation::Exact;
            (Evaluation::Completed, completeness, exact, information)
        }
        Err(Halt::Stopped(stop)) => (
            Evaluation::Stopped(*stop),
            Completeness::Incomplete,
            Preservation::Exact,
            Information::Undetermined,
        ),
        Err(Halt::Unsupported(part)) => (
            Evaluation::Unsupported(*part),
            Completeness::Unknown,
            Preservation::Inapplicable,
            Information::NotEvaluated,
        ),
        Err(Halt::Failed(mismatch)) => (
            Evaluation::Failed(*mismatch),
            Completeness::Unknown,
            Preservation::Exact,
            Information::Undetermined,
        ),
    };
    let mut report = Report {
        input: Input::Valid,
        evaluation,
        completeness,
        preservation,
        information,
        attempt: attempt.copied(),
        refusals: Refusals::default(),
        proof: None,
        counterproof: None,
        countermodel: None,
        closure: None,
        identities: Identities::default(),
        continuation: None,
    };
    for checked in found.into_iter().flat_map(|settled| settled.checked) {
        let identities = &mut report.identities;
        let (slot, mark) = match checked.judgment.finding() {
            Finding::Holds(Sign::Positive) => (&mut report.proof, &mut identities.proof),
            Finding::Holds(Sign::Negative) => {
                (&mut report.counterproof, &mut identities.counterproof)
            }
            Finding::Fails { .. } => (&mut report.countermodel, &mut identities.countermodel),
            Finding::Decided { .. } => (&mut report.closure, &mut identities.closure),
        };
        *slot = Some(checked.evidence);
        *mark = Some(checked.identity);
    }
    report
}

/// The evidence of an attempt that the checker accepted, in the order it
/// was checked.
#[derive(Debug, Default)]
pub(crate) struct Settled {
    pub(crate) checked: Vec<Checked>,
}

impl Settled {
    /// What the judgments decide about each side of the question.
    pub(crate) fn obligations(&self) -> Obligations {
        Obligations::after(self.checked.iter().map(|checked| &checked.judgment))
    }

    /// The fragment whose every question evidence of these kinds decides.
    fn fragment(&self) -> &'static str {
        let chased = |checked: &Checked| matches!(checked.evidence.body, Body::Chase(_));
        if self.checked.iter().any(chased) {
            CHASED
        } else {
            FRAGMENT
        }
    }

    /// What the judgments establish about the question. A side that no
    /// judgment decides leaves the answer undetermined.
    fn information(&self) -> Information {
        let sides = self.obligations();
        match (sides.support, sides.opposition) {
            (Side::Holds, Side::Holds) => Information::Both,
            (Side::Holds, Side::Fails) => Information::Supported,
            (Side::Fails, Side::Holds) => Information::Opposed,
            (Side::Fails, Side::Fails) => Information::Neither,
            _ => Information::Undetermined,
        }
    }
}

/// Whether an attempt pays for the delivery of the evidence it checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Delivery {
    /// The attempt is no part of an investigation and pays nothing.
    Unpriced,
    /// The attempt reserves the entries of each piece right after its
    /// check, so evidence that was paid for survives a later stop.
    Priced,
}

/// Checks every proposal and adds each accepted one to `settled` with its
/// content identity. A halt leaves there what was accepted before it.
///
/// A proposal the checker refuses ends the attempt as a fault of the
/// engine.
pub(crate) fn accept(
    inputs: &Inputs<'_>,
    proposals: Vec<Body>,
    delivery: Delivery,
    meter: &mut dyn Meter,
    settled: &mut Settled,
) -> Result<(), Halt> {
    let listed = bytes_of::<Body>(proposals.capacity());
    for body in proposals {
        let evidence = Evidence {
            snapshot: inputs.theory.snapshot(),
            body,
        };
        let judgment = check(inputs, &evidence, meter).map_err(halt)?;
        if delivery == Delivery::Priced {
            meter.attribute(Charge::Output);
            meter.reserve(evidence.entries())?;
        }
        let mut scratch = Scratch::default();
        scratch.hold(evidence.naming(), meter)?;
        let identity = evidence.identity(inputs.theory).map_err(Halt::Failed)?;
        scratch.end(meter);
        grow(&mut settled.checked, 1, meter)?;
        settled.checked.push(Checked {
            evidence,
            identity,
            judgment,
            contract: inputs.theory.contract(),
        });
    }
    meter.release(Quantity::Memory, listed);
    Ok(())
}

/// The diagnostic of a request that is not well formed.
pub(crate) fn invalid(path: SourcePath, error: RequestError) -> Diagnostic<Cause> {
    Diagnostic::new(Kind::InvalidInput, path, Cause::Request(error))
}

/// The selected scopes, in name order. A name that the theory does not
/// declare gives none.
fn selected<'a>(
    theory: &'a PreparedTheory,
    epistemic: &'a EpistemicEnvelope,
) -> impl Iterator<Item = ScopeId> + 'a {
    let names = epistemic.scopes.iter();
    names.filter_map(|name| theory.scope(name))
}

/// Lists the selected scopes. The list takes one place for each name.
fn listed(theory: &PreparedTheory, epistemic: &EpistemicEnvelope) -> Box<[ScopeId]> {
    let mut premises = Vec::with_capacity(epistemic.scopes.len());
    premises.extend(selected(theory, epistemic));
    premises.into()
}

/// Lists the selected scopes for an attempt or a check, once their memory is
/// held.
pub(crate) fn premises(
    theory: &PreparedTheory,
    epistemic: &EpistemicEnvelope,
    meter: &mut dyn Meter,
) -> Result<Box<[ScopeId]>, Stop> {
    opened(meter)?;
    let listing = bytes_of::<ScopeId>(epistemic.scopes.len());
    meter.hold(Quantity::Memory, listing)?;
    Ok(listed(theory, epistemic))
}

/// Resolves the scope of the question and checks the scopes the attempt may
/// read.
fn scopes(
    theory: &PreparedTheory,
    request: &Request,
    epistemic: &EpistemicEnvelope,
    faults: &mut Faults,
) -> Option<ScopeId> {
    let selected = &epistemic.scopes;
    let scope = theory.scope(&request.scope);
    let fault = match scope {
        None => Some(RequestError::UnknownScope {
            scope: request.scope.clone(),
        }),
        Some(_) if !selected.contains(&request.scope) => Some(RequestError::ScopeNotSelected {
            scope: request.scope.clone(),
        }),
        Some(_) => None,
    };
    if let Some(error) = fault {
        faults.push(invalid(SourcePath::root().field("scope"), error));
    }
    let path = SourcePath::root()
        .field("envelopes")
        .field("epistemic")
        .field("scopes");
    for (position, name) in (0_u32..).zip(selected) {
        if theory.scope(name).is_none() {
            faults.push(invalid(
                path.clone().index(position),
                RequestError::UnknownScope {
                    scope: name.clone(),
                },
            ));
        }
    }
    scope
}

/// Resolves the contract of a request and compares it with the contract of
/// the theory.
fn contract(theory: &PreparedTheory, selection: &Selection, faults: &mut Faults) -> Option<Digest> {
    match selection.identity() {
        Ok(contract) if contract == theory.contract() => Some(contract),
        Ok(contract) => {
            let error = RequestError::ContractMismatch {
                prepared: theory.contract(),
                requested: contract,
            };
            faults.push(invalid(SourcePath::root().field("contract"), error));
            None
        }
        Err(found) => {
            faults.extend(
                found
                    .into_iter()
                    .map(|fault| fault.map_cause(Cause::Contract)),
            );
            None
        }
    }
}

/// Compares the size of a theory with the ceilings of a request or a regime.
pub(crate) fn budgets(theory: &PreparedTheory, ceilings: &ResourceEnvelope, faults: &mut Faults) {
    let size = (theory.source_units(), theory.expanded_occurrences());
    fits(size, ceilings, faults);
}

/// Checks a size in source units and in expanded occurrences against the
/// ceilings of a request.
pub(crate) fn fits(
    (units, occurrences): (u64, u64),
    ceilings: &ResourceEnvelope,
    faults: &mut Faults,
) {
    let expanded = ceilings.expanded_occurrences;
    let sizes = [
        ("source_units", ceilings.source_units, units),
        ("expanded_occurrences", expanded, occurrences),
    ];
    for (name, limit, observed) in sizes {
        if observed > limit {
            let path = SourcePath::root()
                .field("envelopes")
                .field("resource")
                .field(name);
            let cause = Cause::Request(RequestError::CeilingReached);
            faults.push(
                Diagnostic::new(Kind::LimitExceeded, path, cause).with_bound(Bound {
                    name,
                    limit,
                    observed,
                }),
            );
        }
    }
}
