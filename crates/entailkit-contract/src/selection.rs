// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Selections and the contracts they resolve to.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use entailkit_core::{Diagnostic, Digest, Domain, KeyWriter, Kind, SourcePath};

use crate::error::{ContractError, Incompatibility};
use crate::facets::{
    Assurance, Change, Consequence, Context, Descriptor, Equality, Evolution, Facet, Grading,
    Models, Negation, Structure, Syntax, Truth,
};

/// The layout version of a contract key.
const VERSION: u8 = 1;

/// A predicate declared complete in one context.
///
/// A predicate closed in one context stays open in every other.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClosureKey {
    /// The name of the predicate.
    pub predicate: Box<str>,
    /// The name of the context.
    pub context: Box<str>,
}

/// One choice for each facet of the semantic contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    /// The admitted constructors.
    pub syntax: Syntax,
    /// The class of models.
    pub models: Models,
    /// How consequence quantifies over models.
    pub consequence: Consequence,
    /// The algebra of truth values.
    pub truth: Truth,
    /// The negation operators a theory may use.
    pub negation: BTreeSet<Negation>,
    /// The predicates declared complete, each in one context.
    pub closure: BTreeSet<ClosureKey>,
    /// What makes two terms equal.
    pub equality: Equality,
    /// The coordinates of interpretation.
    pub context: Context,
    /// How the theory changes during an investigation.
    pub evolution: Evolution,
    /// Degrees attached to claims.
    pub grading: Grading,
    /// How conflicting information is revised.
    pub change: Change,
    /// The structural rules of consequence.
    pub structure: Structure,
    /// The assurance a result must carry.
    pub assurance: Assurance,
}

impl Selection {
    /// The least-model reading of signed rules over scoped claims.
    ///
    /// Support and opposition are derived separately, opposition is stated
    /// explicitly, nothing is closed and a decisive result is checked.
    #[must_use]
    pub fn signed_rules() -> Self {
        Self {
            syntax: Syntax::SignedRules,
            models: Models::Least,
            consequence: Consequence::Skeptical,
            truth: Truth::FourValued,
            negation: BTreeSet::from([Negation::Explicit]),
            closure: BTreeSet::new(),
            equality: Equality::Structural,
            context: Context::Scopes,
            evolution: Evolution::Static,
            grading: Grading::Ungraded,
            change: Change::Monotone,
            structure: Structure::Unrestricted,
            assurance: Assurance::Checked,
        }
    }

    /// Checks the selection and returns the contract it defines.
    ///
    /// # Errors
    ///
    /// Returns one diagnostic for each incompatible pair of choices and one
    /// for each chosen alternative that admission does not implement. Every
    /// path starts at `contract`.
    pub fn resolve(&self) -> Result<Contract, Vec<Diagnostic<ContractError>>> {
        let identity = self.identity()?;
        Ok(Contract {
            selection: self.clone(),
            identity,
        })
    }

    /// The identity of the contract that the selection resolves to, without
    /// a copy of the selection.
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of [`Selection::resolve`].
    pub fn identity(&self) -> Result<Digest, Vec<Diagnostic<ContractError>>> {
        let contract = SourcePath::root().field("contract");
        let mut diagnostics = Vec::new();
        if self.negation.contains(&Negation::Failure) && self.closure.is_empty() {
            diagnostics.push(Diagnostic::new(
                Kind::InvalidInput,
                contract.clone().field(Facet::Negation.field()),
                ContractError::Incompatible(Incompatibility::FailureWithoutClosure),
            ));
        }
        let choices = self.choices();
        for descriptor in &choices {
            if !descriptor.admission.is_implemented() {
                diagnostics.push(Diagnostic::new(
                    Kind::Unsupported,
                    contract.clone().field(descriptor.facet.field()),
                    ContractError::Unavailable {
                        descriptor: *descriptor,
                    },
                ));
            }
        }
        if !diagnostics.is_empty() {
            return Err(diagnostics);
        }
        let mut key = KeyWriter::digesting(Domain::Contract, VERSION);
        key.uint(choices.len() as u64);
        for descriptor in &choices {
            key.text(descriptor.facet.field()).text(descriptor.id);
        }
        key.uint(self.closure.len() as u64);
        for closed in &self.closure {
            key.text(&closed.predicate).text(&closed.context);
        }
        Ok(key.sum())
    }

    /// The record of every chosen alternative, in facet order.
    fn choices(&self) -> Vec<Descriptor> {
        let mut choices = alloc::vec![
            self.syntax.descriptor(),
            self.models.descriptor(),
            self.consequence.descriptor(),
            self.truth.descriptor(),
        ];
        choices.extend(self.negation.iter().map(|operator| operator.descriptor()));
        choices.extend([
            self.equality.descriptor(),
            self.context.descriptor(),
            self.evolution.descriptor(),
            self.grading.descriptor(),
            self.change.descriptor(),
            self.structure.descriptor(),
            self.assurance.descriptor(),
        ]);
        choices
    }
}

/// A selection that passed its checks, with its identity.
///
/// Two contracts have one identity exactly when their selections are equal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contract {
    selection: Selection,
    identity: Digest,
}

impl Contract {
    /// The selection the contract was resolved from.
    #[must_use]
    pub const fn selection(&self) -> &Selection {
        &self.selection
    }

    /// The identity of the contract.
    #[must_use]
    pub const fn identity(&self) -> Digest {
        self.identity
    }
}

#[cfg(test)]
mod tests {
    use super::{ClosureKey, Selection};
    use crate::error::{ContractError, Incompatibility};
    use crate::facets::{Models, Negation, Truth};
    use alloc::string::ToString;
    use alloc::vec::Vec;
    use entailkit_core::Kind;

    fn rejected(selection: &Selection) -> Vec<(Kind, alloc::string::String, ContractError)> {
        selection
            .resolve()
            .expect_err("the selection is not admitted")
            .into_iter()
            .map(|each| (each.kind(), each.path().to_string(), each.cause().clone()))
            .collect()
    }

    /// INVARIANT: negation as failure is admitted only with a closure
    /// assumption. A resolver that checked only whether an implementation
    /// exists would report the two selections below alike.
    #[test]
    fn negation_as_failure_needs_a_closure_assumption() {
        let explicit = Selection::signed_rules();
        assert!(explicit.resolve().is_ok());

        let mut open = explicit;
        open.negation.insert(Negation::Failure);
        let unavailable = (
            Kind::Unsupported,
            "contract.negation".to_string(),
            ContractError::Unavailable {
                descriptor: Negation::Failure.descriptor(),
            },
        );
        assert_eq!(
            rejected(&open),
            [
                (
                    Kind::InvalidInput,
                    "contract.negation".to_string(),
                    ContractError::Incompatible(Incompatibility::FailureWithoutClosure),
                ),
                unavailable.clone(),
            ]
        );

        let mut closed = open;
        closed.closure.insert(ClosureKey {
            predicate: "lt".into(),
            context: "survey".into(),
        });
        assert_eq!(rejected(&closed), [unavailable]);
    }

    /// INVARIANT: every unavailable choice is reported, each at its own
    /// facet, so one round of corrections is enough.
    #[test]
    fn each_planned_alternative_is_refused_at_its_facet() {
        let mut selection = Selection::signed_rules();
        selection.models = Models::Stable;
        selection.truth = Truth::TwoValued;
        assert_eq!(
            rejected(&selection),
            [
                (
                    Kind::Unsupported,
                    "contract.models".to_string(),
                    ContractError::Unavailable {
                        descriptor: Models::Stable.descriptor()
                    },
                ),
                (
                    Kind::Unsupported,
                    "contract.truth".to_string(),
                    ContractError::Unavailable {
                        descriptor: Truth::TwoValued.descriptor()
                    },
                ),
            ]
        );
    }

    /// INVARIANT: the identity of a contract follows its selection.
    #[test]
    fn a_changed_selection_changes_the_contract_identity() {
        let first = Selection::signed_rules()
            .resolve()
            .expect("the preset is admitted");
        let again = Selection::signed_rules()
            .resolve()
            .expect("the preset is admitted");
        let mut closed = Selection::signed_rules();
        closed.closure.insert(ClosureKey {
            predicate: "lt".into(),
            context: "survey".into(),
        });
        let closed = closed
            .resolve()
            .expect("a closure assumption alone is admitted");
        assert_eq!(first.identity(), again.identity());
        assert_ne!(first.identity(), closed.identity());
    }
}
