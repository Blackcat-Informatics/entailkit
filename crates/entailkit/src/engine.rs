// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The public entry points.

use alloc::vec::Vec;

use entailkit_contract::{
    Capabilities, Contract, HostGrant, Operation, ResourceEnvelope, Selection, Status, alternatives,
};
use entailkit_core::{Bound, Diagnostic, Kind, SourcePath};
use entailkit_evidence::{
    Body, Completeness, Evaluation, Evidence, Information, Meter, Mismatch, Preservation,
};
use entailkit_ir::{PreparedTheory, ScopeId, Sign, TheoryDraft, compile};
use entailkit_kernel::{Finding, Inputs, Judgment, Refusal, check};
use entailkit_session::{Cancellation, Ledger};

use crate::evaluate::{Halt, evaluate};
use crate::rejection::{Cause, Rejection};
use crate::report::{Attempt, Identities, Input, Report, Unverified};
use crate::request::{AdmittedRequest, Request, RequestError};

/// The operations of an engine with the status of each.
///
/// An operation is listed as available only when it can be called and its
/// result does not rest on an unchecked search. `investigate` and `verify`
/// are limited to the fragment named by [`FRAGMENT`].
const OPERATIONS: [Operation; 4] = [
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
        id: "verify",
        status: Status::Limited,
    },
];

/// The fragment that `investigate` decides and `verify` checks.
const FRAGMENT: &str = "signed rules without recursion over constants and rule variables";

/// The procedure that searches for evidence.
const STRATEGY: &str = "bottom-up derivation in dependency order";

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
    /// recursion is checked only in a draft with no other fault, and
    /// nothing is reported after the step ceiling is passed.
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
    /// variables, in rules whose body binds every variable. A question
    /// that depends on anything else is reported as unsupported and is not
    /// evaluated.
    ///
    /// The attempt stops at the first reservation after `cancellation` is
    /// set, and at the first reservation that would pass the step ceiling.
    /// A stopped attempt reports the work it consumed, no evidence, and an
    /// undetermined answer.
    #[must_use]
    pub fn investigate(
        &self,
        theory: &PreparedTheory,
        request: &Request,
        cancellation: &Cancellation,
    ) -> Report {
        let admitted = match self.admit(theory, request) {
            Ok(admitted) => admitted,
            Err(rejection) => return Report::invalid(rejection),
        };
        let inputs = Inputs {
            theory,
            question: admitted.question,
            premises: &admitted.premises,
        };
        let mut ledger = Ledger::new(admitted.resource.steps, cancellation);
        let question = theory.terms().digest(admitted.question.goal).ok();
        let found = match question {
            Some(_) => evaluate(theory, &admitted.question, &admitted.premises, &mut ledger)
                .and_then(|proposals| settle(&inputs, proposals, &mut ledger)),
            None => Err(Halt::Failed(Mismatch::Foreign)),
        };
        let attempt = question.map(|question| Attempt {
            snapshot: theory.snapshot(),
            contract: admitted.contract.identity(),
            question,
            budget: admitted.resource,
            work: ledger.work(),
            strategy: STRATEGY,
            engine: ENGINE,
        });
        report(found, attempt)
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

/// The report of an attempt that ended with checked evidence or with a
/// halt. An attempt whose checked evidence leaves a sign of the question
/// undecided is incomplete.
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
