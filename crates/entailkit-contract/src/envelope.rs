// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The envelopes of an attempt and the grant that bounds them.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use entailkit_core::{Bound, Diagnostic, Kind, SourcePath};

use crate::error::ContractError;

/// Deterministic ceilings on the work of one operation.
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
    /// An operation reserves its steps before it takes them.
    pub steps: u64,
}

impl ResourceEnvelope {
    /// The ceilings with their names, in a fixed order.
    fn ceilings(&self) -> [(&'static str, u64); 3] {
        [
            ("source_units", self.source_units),
            ("expanded_occurrences", self.expanded_occurrences),
            ("steps", self.steps),
        ]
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
        let root = SourcePath::root().field("envelopes");
        let mut diagnostics = Vec::new();
        let resource = root.clone().field("resource");
        let granted = self.resource.ceilings();
        for ((name, limit), (_, observed)) in granted.into_iter().zip(envelopes.resource.ceilings())
        {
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
            for (position, scope) in (0_u32..).zip(&envelopes.epistemic.scopes) {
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
        for (position, _) in (0_u32..).zip(&envelopes.value.hard_constraints) {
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
