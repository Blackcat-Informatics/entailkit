// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The envelopes of an attempt and the grant that bounds them.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use entailkit_core::{Amounts, Bound, Diagnostic, Kind, Quantity, SourcePath};

use crate::error::ContractError;

/// Deterministic ceilings on the work of one operation.
///
/// An operation reserves each amount before it uses it. It stops at the
/// first reservation that would pass a ceiling, and the stop names the
/// ceiling. A ceiling that is not to bind is stated as `u64::MAX`, as
/// [`ResourceEnvelope::UNBOUNDED`] does for all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceEnvelope {
    /// The greatest size of a source. A source unit is one declaration (a
    /// sort, type, symbol, variable, term, scope, rule, claim or query),
    /// one entry of a list that a declaration holds, or one byte of a name
    /// or a source reference.
    pub source_units: u64,
    /// The most term occurrences the rules, claims and queries of a source
    /// may expand to.
    pub expanded_occurrences: u64,
    /// The most steps an operation may take. A step is one term node read
    /// or built, or one line of 64 bytes of stored rows read or written.
    pub steps: u64,
    /// The most candidate rows an operation may compare, as
    /// [`Quantity::Joins`] counts them. Like the steps, those of the
    /// attempts it continues count.
    pub joins: u64,
    /// The most facts an operation may hold at one time, as
    /// [`Quantity::Facts`] counts them.
    pub facts: u64,
    /// The greatest size of the terms an operation may state, as
    /// [`Quantity::TermBytes`] counts it.
    pub term_bytes: u64,
    /// The greatest size of the evidence an operation may build, as
    /// [`Quantity::ProofBytes`] counts it.
    pub proof_bytes: u64,
    /// The most memory an operation may hold at one time, in bytes, as
    /// [`Quantity::Memory`] counts it.
    pub memory: u64,
}

impl ResourceEnvelope {
    /// No ceiling. A host that names some ceilings and leaves the rest open
    /// takes the rest from here.
    pub const UNBOUNDED: Self = Self {
        source_units: u64::MAX,
        expanded_occurrences: u64::MAX,
        steps: u64::MAX,
        joins: u64::MAX,
        facts: u64::MAX,
        term_bytes: u64::MAX,
        proof_bytes: u64::MAX,
        memory: u64::MAX,
    };

    /// The ceilings on the quantities that an account holds besides steps.
    #[must_use]
    pub const fn quantities(&self) -> Amounts {
        Amounts::UNBOUNDED
            .with(Quantity::Joins, self.joins)
            .with(Quantity::Facts, self.facts)
            .with(Quantity::TermBytes, self.term_bytes)
            .with(Quantity::ProofBytes, self.proof_bytes)
            .with(Quantity::Memory, self.memory)
    }

    /// The ceilings with their names, in a fixed order.
    fn ceilings(&self) -> impl Iterator<Item = (&'static str, u64)> {
        let quantities = self.quantities();
        let measured = Quantity::ALL.into_iter();
        [
            ("source_units", self.source_units),
            ("expanded_occurrences", self.expanded_occurrences),
            ("steps", self.steps),
        ]
        .into_iter()
        .chain(measured.map(move |quantity| (quantity.name(), quantities.of(quantity))))
    }
}

/// The view of the sources an attempt may read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EpistemicEnvelope {
    /// The scopes whose asserted claims the attempt may use as premises.
    /// Naming more than one scope reads them as one shared scope.
    pub scopes: BTreeSet<Box<str>>,
}

/// Whether a hard constraint forbids or requires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstraintKind {
    /// The constraint forbids an outcome.
    Prohibition,
    /// The constraint requires an outcome.
    Obligation,
}

/// A prohibition or obligation every admissible result must satisfy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardConstraint {
    /// Who issued the constraint.
    pub issuer: Box<str>,
    /// The scope the constraint applies in.
    pub scope: Box<str>,
    /// Whether the constraint forbids or requires.
    pub kind: ConstraintKind,
}

/// The values a result must respect.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValueEnvelope {
    /// The hard constraints. No implementation enforces one, so a request
    /// that states any is refused.
    pub hard_constraints: Vec<HardConstraint>,
}

/// The three envelopes of one attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelopes {
    /// The ceilings on work.
    pub resource: ResourceEnvelope,
    /// The view of the sources.
    pub epistemic: EpistemicEnvelope,
    /// The values a result must respect.
    pub value: ValueEnvelope,
}

/// The scopes a host lets attempts read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScopeGrant {
    /// Every scope.
    Any,
    /// The named scopes and no other.
    Named(BTreeSet<Box<str>>),
}

/// The upper boundary a host sets on every attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostGrant {
    /// The highest ceilings a request may ask for.
    pub resource: ResourceEnvelope,
    /// The scopes a request may read.
    pub scopes: ScopeGrant,
}

impl HostGrant {
    /// Checks envelopes against the grant.
    ///
    /// Returns one diagnostic for each ceiling above the grant, each scope
    /// outside it and each hard value constraint. An empty list means the
    /// envelopes are within the grant. Every path starts at `envelopes`.
    #[must_use]
    pub fn check(&self, envelopes: &Envelopes) -> Vec<Diagnostic<ContractError>> {
        self.check_parts(&envelopes.resource, &envelopes.epistemic, &envelopes.value)
    }

    /// Checks the envelopes of one attempt as [`HostGrant::check`] does,
    /// each from where the caller has it.
    #[must_use]
    pub fn check_parts(
        &self,
        ceilings: &ResourceEnvelope,
        epistemic: &EpistemicEnvelope,
        value: &ValueEnvelope,
    ) -> Vec<Diagnostic<ContractError>> {
        let root = SourcePath::root().field("envelopes");
        let mut diagnostics = Vec::new();
        let resource = root.clone().field("resource");
        let granted = self.resource.ceilings();
        for ((name, limit), (_, observed)) in granted.zip(ceilings.ceilings()) {
            if observed > limit {
                diagnostics.push(
                    Diagnostic::new(
                        Kind::Refused,
                        resource.clone().field(name),
                        ContractError::BroaderThanGrant,
                    )
                    .with_bound(Bound {
                        name,
                        limit,
                        observed,
                    }),
                );
            }
        }
        if let ScopeGrant::Named(granted) = &self.scopes {
            let scopes = root.clone().field("epistemic").field("scopes");
            for (position, scope) in (0_u32..).zip(&epistemic.scopes) {
                if !granted.contains(scope) {
                    diagnostics.push(Diagnostic::new(
                        Kind::Refused,
                        scopes.clone().index(position),
                        ContractError::ScopeNotGranted {
                            scope: scope.clone(),
                        },
                    ));
                }
            }
        }
        let constraints = root.field("value").field("hard_constraints");
        for (position, _) in (0_u32..).zip(&value.hard_constraints) {
            diagnostics.push(Diagnostic::new(
                Kind::Unsupported,
                constraints.clone().index(position),
                ContractError::ValueConstraint,
            ));
        }
        diagnostics
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ConstraintKind, Envelopes, EpistemicEnvelope, HardConstraint, HostGrant, ResourceEnvelope,
        ScopeGrant, ValueEnvelope,
    };
    use crate::error::ContractError;
    use alloc::collections::BTreeSet;
    use alloc::string::ToString;
    use entailkit_core::{Bound, Kind};

    fn grant() -> HostGrant {
        HostGrant {
            resource: ResourceEnvelope {
                source_units: 10,
                expanded_occurrences: 100,
                steps: 1000,
                joins: 1000,
                facts: 1000,
                term_bytes: 1000,
                proof_bytes: 1000,
                memory: 1000,
            },
            scopes: ScopeGrant::Named(BTreeSet::from(["survey".into()])),
        }
    }

    fn within() -> Envelopes {
        Envelopes {
            resource: ResourceEnvelope {
                source_units: 10,
                expanded_occurrences: 100,
                steps: 1000,
                joins: 1000,
                facts: 1000,
                term_bytes: 1000,
                proof_bytes: 1000,
                memory: 1000,
            },
            epistemic: EpistemicEnvelope {
                scopes: BTreeSet::from(["survey".into()]),
            },
            value: ValueEnvelope::default(),
        }
    }

    /// BOUNDARY: a request equal to the grant is admitted and a request one
    /// unit above it is refused with the bound. A check that narrowed the
    /// request to the grant would admit both.
    #[test]
    fn a_request_broader_than_the_grant_is_refused() {
        assert_eq!(grant().check(&within()), []);

        let mut joined = within();
        joined.resource.joins = 1001;
        let diagnostics = grant().check(&joined);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(
            diagnostics[0].path().to_string(),
            "envelopes.resource.joins"
        );

        let mut broader = within();
        broader.resource.expanded_occurrences = 101;
        let diagnostics = grant().check(&broader);
        let [refusal] = diagnostics.as_slice() else {
            panic!("one ceiling is exceeded: {diagnostics:?}");
        };
        assert_eq!(refusal.kind(), Kind::Refused);
        assert_eq!(
            refusal.path().to_string(),
            "envelopes.resource.expanded_occurrences"
        );
        assert_eq!(
            refusal.bound(),
            Some(Bound {
                name: "expanded_occurrences",
                limit: 100,
                observed: 101
            })
        );
        assert_eq!(refusal.cause(), &ContractError::BroaderThanGrant);
    }

    /// INVARIANT: a scope the host did not grant and a constraint nothing
    /// enforces are each reported, with different kinds.
    #[test]
    fn an_ungranted_scope_and_a_value_constraint_are_reported_apart() {
        let mut request = within();
        request.epistemic.scopes.insert("audit".into());
        request.value.hard_constraints.push(HardConstraint {
            issuer: "registry".into(),
            scope: "survey".into(),
            kind: ConstraintKind::Prohibition,
        });
        let reported: alloc::vec::Vec<_> = grant()
            .check(&request)
            .into_iter()
            .map(|each| (each.kind(), each.path().to_string(), each.cause().clone()))
            .collect();
        assert_eq!(
            reported,
            [
                (
                    Kind::Refused,
                    "envelopes.epistemic.scopes[0]".to_string(),
                    ContractError::ScopeNotGranted {
                        scope: "audit".into()
                    },
                ),
                (
                    Kind::Unsupported,
                    "envelopes.value.hard_constraints[0]".to_string(),
                    ContractError::ValueConstraint,
                ),
            ]
        );
    }
}
