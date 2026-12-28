// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The facets of the semantic contract and their registered alternatives.

use alloc::vec::Vec;
use core::fmt;

use thin_rust_error::StructuredError;

/// One facet of the semantic contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Facet {
    /// Admitted constructors, types and binders.
    Syntax,
    /// The class of models a consequence ranges over.
    Models,
    /// How consequence quantifies over those models.
    Consequence,
    /// The algebra of truth values.
    Truth,
    /// The negation operators and the closure assumptions they need.
    Negation,
    /// What makes two terms equal.
    Equality,
    /// The coordinates at which a claim is interpreted.
    Context,
    /// How the theory changes during an investigation.
    Evolution,
    /// Degrees attached to claims.
    Grading,
    /// How conflicting information is revised.
    Change,
    /// The structural rules of the consequence relation.
    Structure,
    /// The assurance a result must carry.
    Assurance,
}

impl Facet {
    /// The field name of the facet in a source path.
    #[must_use]
    pub const fn field(self) -> &'static str {
        match self {
            Self::Syntax => "syntax",
            Self::Models => "models",
            Self::Consequence => "consequence",
            Self::Truth => "truth",
            Self::Negation => "negation",
            Self::Equality => "equality",
            Self::Context => "context",
            Self::Evolution => "evolution",
            Self::Grading => "grading",
            Self::Change => "change",
            Self::Structure => "structure",
            Self::Assurance => "assurance",
        }
    }
}

impl fmt::Display for Facet {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.field())
    }
}

/// How far one implementation reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Status {
    /// Implemented for the whole definition.
    Available,
    /// Implemented for a stated part of the definition.
    Limited,
    /// Registered and not implemented.
    Planned,
}

impl Status {
    /// Whether any part is implemented.
    #[must_use]
    pub const fn is_implemented(self) -> bool {
        matches!(self, Self::Available | Self::Limited)
    }
}

impl fmt::Display for Status {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Available => "available",
            Self::Limited => "limited",
            Self::Planned => "planned",
        })
    }
}

/// The record of one registered alternative.
///
/// Admission and evaluation are reported apart. An alternative that
/// admission supports can be selected, and a theory and a request can be
/// admitted under it. That alone yields no result: a result exists only for
/// an alternative whose evaluation is implemented.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Descriptor {
    /// The facet the alternative belongs to.
    pub facet: Facet,
    /// The stable identifier of the alternative.
    pub id: &'static str,
    /// How far admission supports the alternative. A contract may select it
    /// only when this is implemented.
    pub admission: Status,
    /// How far the operations that produce and check results support the
    /// alternative.
    pub evaluation: Status,
}

impl Status {
    /// The stable code that a structured error reports for the status.
    const fn code(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Limited => "limited",
            Self::Planned => "planned",
        }
    }
}

impl StructuredError for Descriptor {
    thin_rust_error::error_visit! {
        @record self { facet, id, admission, evaluation } => "descriptor" {
            "facet" => Code(self.facet.field()),
            "id" => Code(self.id),
            "admission" => Code(self.admission.code()),
            "evaluation" => Code(self.evaluation.code()),
        }
    }
}

/// Defines the alternatives of one facet with their identifiers and
/// statuses.
macro_rules! alternatives {
    (
        $(#[$outer:meta])*
        $name:ident for $facet:ident {
            $(
                $(#[$inner:meta])*
                $variant:ident = $id:literal admitted $admission:ident, evaluated $evaluation:ident,
            )+
        }
    ) => {
        $(#[$outer])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name {
            $($(#[$inner])* $variant,)+
        }

        impl $name {
            /// Every registered alternative of this facet.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            /// The record of this alternative.
            #[must_use]
            pub const fn descriptor(self) -> Descriptor {
                match self {
                    $(Self::$variant => Descriptor {
                        facet: Facet::$facet,
                        id: $id,
                        admission: Status::$admission,
                        evaluation: Status::$evaluation,
                    },)+
                }
            }
        }
    };
}

alternatives! {
    /// The admitted constructors.
    Syntax for Syntax {
        /// Closed rules with a body of signed atoms and one signed atom as
        /// head, over typed terms. A rule set can be recursive.
        /// Evaluation reads atoms whose operands are constants and rule
        /// variables, and rules whose body binds every variable of the rule.
        SignedRules = "signed-rules" admitted Limited, evaluated Limited,
        /// Typed formulas with connectives and quantifiers.
        Formulas = "formulas" admitted Planned, evaluated Planned,
    }
}

alternatives! {
    /// The class of models.
    Models for Models {
        /// The least model of the rules over the selected claims.
        Least = "least" admitted Available, evaluated Available,
        /// All classical models.
        Classical = "classical" admitted Planned, evaluated Planned,
        /// The well-founded model.
        WellFounded = "well-founded" admitted Planned, evaluated Planned,
        /// The stable models.
        Stable = "stable" admitted Planned, evaluated Planned,
        /// Constructive models.
        Constructive = "constructive" admitted Planned, evaluated Planned,
        /// Typed models with full function domains.
        Standard = "standard" admitted Planned, evaluated Planned,
        /// Typed models with admitted function domains.
        Henkin = "henkin" admitted Planned, evaluated Planned,
    }
}

alternatives! {
    /// How consequence quantifies over models.
    Consequence for Consequence {
        /// A consequence holds in every selected model.
        Skeptical = "skeptical" admitted Available, evaluated Available,
        /// A consequence holds in some selected model.
        Credulous = "credulous" admitted Planned, evaluated Planned,
    }
}

alternatives! {
    /// The algebra of truth values.
    Truth for Truth {
        /// Support and opposition are established separately, so a
        /// proposition is supported, opposed, both or neither.
        FourValued = "four-valued" admitted Available, evaluated Available,
        /// Every proposition is true or false.
        TwoValued = "two-valued" admitted Planned, evaluated Planned,
        /// A proposition is true, false or undefined.
        ThreeValued = "three-valued" admitted Planned, evaluated Planned,
    }
}

alternatives! {
    /// A negation operator.
    Negation for Negation {
        /// Opposition that a claim or a rule head states.
        Explicit = "explicit" admitted Available, evaluated Available,
        /// Absence of support, read as opposition under a closure
        /// assumption.
        Failure = "failure" admitted Planned, evaluated Planned,
        /// Classical complement.
        Classical = "classical" admitted Planned, evaluated Planned,
    }
}

alternatives! {
    /// What makes two terms equal.
    Equality for Equality {
        /// Two terms are equal exactly when they are the same term.
        Structural = "structural" admitted Available, evaluated Available,
        /// Equality is a congruence the theory may extend.
        Congruence = "congruence" admitted Planned, evaluated Planned,
        /// Equality is identity in the selected models.
        Model = "model" admitted Planned, evaluated Planned,
    }
}

alternatives! {
    /// The coordinates of interpretation.
    Context for Context {
        /// Each claim holds in a named scope, and a request selects the
        /// scopes it reads.
        Scopes = "scopes" admitted Available, evaluated Available,
        /// Worlds with typed access relations.
        Modal = "modal" admitted Planned, evaluated Planned,
        /// Times and histories.
        Temporal = "temporal" admitted Planned, evaluated Planned,
    }
}

alternatives! {
    /// How the theory changes during an investigation.
    Evolution for Evolution {
        /// The theory does not change.
        Static = "static" admitted Available, evaluated Available,
        /// Claims are added and withdrawn.
        Incremental = "incremental" admitted Planned, evaluated Planned,
        /// A branch assumes further claims.
        Hypothetical = "hypothetical" admitted Planned, evaluated Planned,
        /// State changes along a transaction path.
        Transactional = "transactional" admitted Planned, evaluated Planned,
        /// Goals are invoked in order.
        Procedural = "procedural" admitted Planned, evaluated Planned,
    }
}

alternatives! {
    /// Degrees attached to claims.
    Grading for Grading {
        /// Claims carry no degree.
        Ungraded = "ungraded" admitted Available, evaluated Available,
        /// Probabilities under a dependence model.
        Probabilistic = "probabilistic" admitted Planned, evaluated Planned,
        /// Degrees in a fuzzy algebra.
        Fuzzy = "fuzzy" admitted Planned, evaluated Planned,
        /// A preference order.
        Preferential = "preferential" admitted Planned, evaluated Planned,
    }
}

alternatives! {
    /// How conflicting information is revised.
    Change for Change {
        /// Nothing is revised and conflict is reported.
        Monotone = "monotone" admitted Available, evaluated Available,
        /// Belief revision with entrenchment.
        Revision = "revision" admitted Planned, evaluated Planned,
        /// Defeasible rules with defeat.
        Defeasible = "defeasible" admitted Planned, evaluated Planned,
        /// Interventions on a causal model.
        Interventional = "interventional" admitted Planned, evaluated Planned,
    }
}

alternatives! {
    /// The structural rules of consequence.
    Structure for Structure {
        /// Premises may be reordered, ignored and reused.
        Unrestricted = "unrestricted" admitted Available, evaluated Available,
        /// Each premise is used exactly once.
        Linear = "linear" admitted Planned, evaluated Planned,
        /// Premises keep their order.
        Ordered = "ordered" admitted Planned, evaluated Planned,
    }
}

alternatives! {
    /// The assurance a result must carry.
    Assurance for Assurance {
        /// A decisive result carries evidence that an independent check
        /// accepts.
        Checked = "checked" admitted Available, evaluated Available,
        /// A result may be labelled provisional and carry no checked
        /// evidence.
        Provisional = "provisional" admitted Planned, evaluated Planned,
    }
}

/// Every registered alternative of every facet, in facet order.
#[must_use]
pub fn alternatives() -> Vec<Descriptor> {
    let mut all = Vec::new();
    all.extend(Syntax::ALL.iter().map(|each| each.descriptor()));
    all.extend(Models::ALL.iter().map(|each| each.descriptor()));
    all.extend(Consequence::ALL.iter().map(|each| each.descriptor()));
    all.extend(Truth::ALL.iter().map(|each| each.descriptor()));
    all.extend(Negation::ALL.iter().map(|each| each.descriptor()));
    all.extend(Equality::ALL.iter().map(|each| each.descriptor()));
    all.extend(Context::ALL.iter().map(|each| each.descriptor()));
    all.extend(Evolution::ALL.iter().map(|each| each.descriptor()));
    all.extend(Grading::ALL.iter().map(|each| each.descriptor()));
    all.extend(Change::ALL.iter().map(|each| each.descriptor()));
    all.extend(Structure::ALL.iter().map(|each| each.descriptor()));
    all.extend(Assurance::ALL.iter().map(|each| each.descriptor()));
    all
}
