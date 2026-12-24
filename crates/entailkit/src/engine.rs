// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The public entry points.

use alloc::vec;
use alloc::vec::Vec;

use entailkit_contract::{
    Capabilities, Contract, HostGrant, Operation, ResourceEnvelope, Selection, Status, alternatives,
};
use entailkit_core::{Bound, Diagnostic, Kind, SourcePath};
use entailkit_datalog::{Halt, Materialization, evaluate};
use entailkit_evidence::{
    Body, Completeness, Evaluation, Evidence, Information, Meter, Mismatch, Preservation, Work,
};
use entailkit_ir::{PreparedTheory, ScopeId, Sign, TheoryDraft, compile};
use entailkit_kernel::{Finding, Inputs, Judgment, Refusal, check};
use entailkit_session::{Cancellation, Ledger};

use crate::rejection::{Cause, Rejection};
use crate::report::{Attempt, Continuation, Identities, Input, Report, Unverified};
use crate::request::{AdmittedRequest, Request, RequestError};

/// The operations of an engine with the status of each.
///
/// An operation is listed as available only when it can be called and its
/// result does not rest on an unchecked search. `investigate`, `resume`
/// and `verify` are limited to the fragment named by [`FRAGMENT`].
const OPERATIONS: [Operation; 5] = [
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
        id: "verify",
        status: Status::Limited,
    },
];

/// The fragment that `investigate` and `resume` decide and `verify`
/// checks.
const FRAGMENT: &str = "signed rules over constants and rule variables";

/// The procedure that searches for evidence.
const STRATEGY: &str = "bottom-up derivation to a fixpoint by stratum";

/// The name and version of this engine.
const ENGINE: &str = concat!("entailkit ", env!("CARGO_PKG_VERSION"));

/// The faults of one admission.
type Faults = Vec<Diagnostic<Cause>>;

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
        let contract = selection
            .resolve()
            .map_err(|faults| Rejection::lift(faults, Cause::Contract))?;
        compile(draft, &contract, &self.grant.resource)
            .map_err(|faults| Rejection::lift(faults, Cause::Theory))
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
        let mut faults = Faults::new();
        let question = match theory.query(request.question) {
            Ok(query) => Some(*query),
            Err(error) => {
                let path = SourcePath::root().field("question");
                faults.push(invalid(path, RequestError::Question(error)));
                None
            }
        };
        let (scope, premises) = scopes(theory, request, &mut faults);
        let contract = contract(theory, &request.contract, &mut faults);
        let granted = self.grant.check(&request.envelopes);
        faults.extend(
            granted
                .into_iter()
                .map(|fault| fault.map_cause(Cause::Contract)),
        );
        budgets(theory, &request.envelopes.resource, &mut faults);
        match (question, scope, contract) {
            (Some(question), Some(scope), Some(contract)) if faults.is_empty() => {
                Ok(AdmittedRequest {
                    theory: theory.snapshot(),
                    question,
                    scope,
                    premises: premises.into(),
                    contract,
                    resource: request.envelopes.resource,
                })
            }
            _ => Err(Rejection::new(faults)),
        }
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
    /// The attempt stops at the first reservation after `cancellation` is
    /// set, and at the first reservation that would pass the step ceiling.
    /// A stopped attempt reports the work it consumed, no evidence, an
    /// undetermined answer and a continuation.
    #[must_use]
    pub fn investigate(
        &self,
        theory: &PreparedTheory,
        request: &Request,
        cancellation: &Cancellation,
    ) -> Report {
        match self.admit(theory, request) {
            Ok(admitted) => attempt(theory, &admitted, None, cancellation),
            Err(rejection) => Report::invalid(rejection, None),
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
    /// A continuation belongs to the prepared theory whose attempt
    /// returned it, because its facts name the terms of that preparation.
    /// A request that is not admitted, a continuation of another question
    /// and a continuation of another prepared theory give an invalid
    /// report that returns the continuation unchanged. A second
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
        let admitted = match self.admit(theory, request) {
            Ok(admitted) => admitted,
            Err(rejection) => return Report::invalid(rejection, Some(continuation)),
        };
        let question = theory.terms().digest(admitted.question.goal).ok();
        let preparation = admitted.question.goal.generation();
        if continuation.preparation != preparation || Some(continuation.question) != question {
            let path = SourcePath::root().field("continuation");
            let fault = invalid(path, RequestError::Continuation);
            return Report::invalid(Rejection::new(vec![fault]), Some(continuation));
        }
        attempt(theory, &admitted, Some(continuation), cancellation)
    }

    /// Checks one piece of evidence about the question of a request.
    ///
    /// The request is admitted first. The check reconstructs what the
    /// evidence establishes from the theory, the question and the selected
    /// scopes. It runs no search and trusts nothing the evidence states.
    /// Its steps are charged to the step ceiling of the request.
    ///
    /// # Errors
    ///
    /// Returns [`Unverified::Input`] for a request that is not admitted,
    /// [`Unverified::Mismatch`] with the first obligation the evidence
    /// fails, and [`Unverified::Stopped`] when the check passes the step
    /// ceiling.
    pub fn verify(
        &self,
        theory: &PreparedTheory,
        request: &Request,
        evidence: &Evidence,
    ) -> Result<Judgment, Unverified> {
        let admitted = self.admit(theory, request).map_err(Unverified::Input)?;
        let inputs = Inputs {
            theory,
            question: admitted.question,
            premises: &admitted.premises,
        };
        let mut ledger = Ledger::new(admitted.resource.steps, &Cancellation::new());
        Ok(check(&inputs, evidence, &mut ledger)?)
    }
}

/// Runs one attempt on an admitted request, from a continuation or from
/// nothing. The report holds a continuation when the attempt ran to its
/// end and when it stopped.
fn attempt(
    theory: &PreparedTheory,
    admitted: &AdmittedRequest,
    continuation: Option<Continuation>,
    cancellation: &Cancellation,
) -> Report {
    let inputs = Inputs {
        theory,
        question: admitted.question,
        premises: &admitted.premises,
    };
    let (carried, mut state) = match continuation {
        Some(continuation) => (continuation.work, continuation.state),
        None => (Work::default(), Materialization::default()),
    };
    let mut ledger = Ledger::carrying(admitted.resource.steps, carried, cancellation);
    let question = theory.terms().digest(admitted.question.goal).ok();
    let (goal, premises) = (&admitted.question, &admitted.premises);
    let found = match question {
        Some(_) => evaluate(theory, goal, premises, &mut state, &mut ledger)
            .and_then(|proposals| settle(&inputs, proposals, &mut ledger)),
        None => Err(Halt::Failed(Mismatch::Foreign)),
    };
    let work = ledger.work();
    let attempt = question.map(|question| Attempt {
        snapshot: theory.snapshot(),
        contract: admitted.contract.identity(),
        question,
        budget: admitted.resource,
        work,
        carried,
        strategy: STRATEGY,
        engine: ENGINE,
    });
    let kept = matches!(found, Ok(_) | Err(Halt::Stopped(_)));
    let continuation = question.filter(|_| kept).map(|question| Continuation {
        preparation: admitted.question.goal.generation(),
        snapshot: theory.snapshot(),
        question,
        work,
        state,
    });
    let mut report = report(found, attempt);
    report.continuation = continuation;
    report
}

/// The report of an attempt that ended with checked evidence or with a
/// halt, without a continuation. An attempt whose checked evidence leaves
/// a sign of the question undecided is incomplete.
pub(crate) fn report(found: Result<Settled, Halt>, attempt: Option<Attempt>) -> Report {
    let (evaluation, completeness, preservation, settled) = match found {
        Ok(settled) if settled.information == Information::Undetermined => (
            Evaluation::Completed,
            Completeness::Incomplete,
            Preservation::Exact,
            settled,
        ),
        Ok(settled) => (
            Evaluation::Completed,
            Completeness::Complete { fragment: FRAGMENT },
            Preservation::Exact,
            settled,
        ),
        Err(Halt::Stopped(stop)) => (
            Evaluation::Stopped(stop),
            Completeness::Incomplete,
            Preservation::Exact,
            Settled::new(Information::Undetermined),
        ),
        Err(Halt::Unsupported(part)) => (
            Evaluation::Unsupported(part),
            Completeness::Unknown,
            Preservation::Inapplicable,
            Settled::new(Information::NotEvaluated),
        ),
        Err(Halt::Failed(mismatch)) => (
            Evaluation::Failed(mismatch),
            Completeness::Unknown,
            Preservation::Exact,
            Settled::new(Information::Undetermined),
        ),
    };
    Report {
        input: Input::Valid,
        evaluation,
        completeness,
        preservation,
        information: settled.information,
        attempt,
        proof: settled.proof,
        counterproof: settled.counterproof,
        countermodel: settled.countermodel,
        identities: settled.identities,
        continuation: None,
    }
}

/// The checked evidence of an attempt and what it establishes.
#[derive(Debug)]
pub(crate) struct Settled {
    information: Information,
    proof: Option<Evidence>,
    counterproof: Option<Evidence>,
    countermodel: Option<Evidence>,
    identities: Identities,
}

impl Settled {
    /// An answer with no evidence.
    const fn new(information: Information) -> Self {
        Self {
            information,
            proof: None,
            counterproof: None,
            countermodel: None,
            identities: Identities {
                proof: None,
                counterproof: None,
                countermodel: None,
            },
        }
    }
}

/// Checks every proposal and reads the answer from the judgments. Each
/// accepted proposal is reported with its content identity.
///
/// A proposal the checker refuses ends the attempt as a fault of the
/// engine, and no proposal is reported.
pub(crate) fn settle(
    inputs: &Inputs<'_>,
    proposals: Vec<Body>,
    meter: &mut dyn Meter,
) -> Result<Settled, Halt> {
    let mut settled = Settled::new(Information::Undetermined);
    let (mut supported, mut opposed) = (None, None);
    for body in proposals {
        let evidence = Evidence {
            snapshot: inputs.theory.snapshot(),
            body,
        };
        let judgment = check(inputs, &evidence, meter).map_err(|refusal| match refusal {
            Refusal::Stopped(stop) => Halt::Stopped(stop),
            Refusal::Mismatch(mismatch) => Halt::Failed(mismatch),
        })?;
        supported = supported.or(judgment.supported());
        opposed = opposed.or(judgment.opposed());
        let identity = evidence.identity(inputs.theory).map_err(Halt::Failed)?;
        let identities = &mut settled.identities;
        let (slot, mark) = match judgment.finding() {
            Finding::Holds(Sign::Positive) => (&mut settled.proof, &mut identities.proof),
            Finding::Holds(Sign::Negative) => {
                (&mut settled.counterproof, &mut identities.counterproof)
            }
            Finding::Fails { .. } => (&mut settled.countermodel, &mut identities.countermodel),
        };
        *slot = Some(evidence);
        *mark = Some(identity);
    }
    settled.information = match (supported, opposed) {
        (Some(true), Some(true)) => Information::Both,
        (Some(true), Some(false)) => Information::Supported,
        (Some(false), Some(true)) => Information::Opposed,
        (Some(false), Some(false)) => Information::Neither,
        _ => Information::Undetermined,
    };
    Ok(settled)
}

/// The diagnostic of a request that is not well formed.
fn invalid(path: SourcePath, error: RequestError) -> Diagnostic<Cause> {
    Diagnostic::new(Kind::InvalidInput, path, Cause::Request(error))
}

/// Resolves the scope of the question and the scopes the attempt may read.
fn scopes(
    theory: &PreparedTheory,
    request: &Request,
    faults: &mut Faults,
) -> (Option<ScopeId>, Vec<ScopeId>) {
    let selected = &request.envelopes.epistemic.scopes;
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
    let mut premises = Vec::with_capacity(selected.len());
    for (position, name) in (0_u32..).zip(selected) {
        match theory.scope(name) {
            Some(premise) => premises.push(premise),
            None => faults.push(invalid(
                path.clone().index(position),
                RequestError::UnknownScope {
                    scope: name.clone(),
                },
            )),
        }
    }
    (scope, premises)
}

/// Resolves the contract of a request and compares it with the contract of
/// the theory.
fn contract(
    theory: &PreparedTheory,
    selection: &Selection,
    faults: &mut Faults,
) -> Option<Contract> {
    match selection.resolve() {
        Ok(contract) if contract.identity() == theory.contract() => Some(contract),
        Ok(contract) => {
            let error = RequestError::ContractMismatch {
                prepared: theory.contract(),
                requested: contract.identity(),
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

/// Compares the size of the theory with the ceilings of a request.
fn budgets(theory: &PreparedTheory, ceilings: &ResourceEnvelope, faults: &mut Faults) {
    let sizes = [
        ("source_units", ceilings.source_units, theory.source_units()),
        (
            "expanded_occurrences",
            ceilings.expanded_occurrences,
            theory.expanded_occurrences(),
        ),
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
