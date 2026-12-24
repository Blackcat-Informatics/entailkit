// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The public entry points.

use alloc::vec::Vec;

use entailkit_contract::{
    Capabilities, Contract, HostGrant, Operation, ResourceEnvelope, Selection, Status, alternatives,
};
use entailkit_core::{Bound, Diagnostic, Kind, SourcePath};
use entailkit_ir::{PreparedTheory, ScopeId, TheoryDraft, compile};

use crate::rejection::{Cause, Rejection};
use crate::request::{AdmittedRequest, Request, RequestError};

/// The operations of an engine with the status of each.
///
/// An operation is listed as available only when it can be called and its
/// result does not rest on an unchecked search.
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
        status: Status::Planned,
    },
    Operation {
        id: "verify",
        status: Status::Planned,
    },
];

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
