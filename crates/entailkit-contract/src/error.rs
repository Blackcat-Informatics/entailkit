// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Why a contract or an envelope was not admitted.

use alloc::boxed::Box;
use core::fmt;

use thin_rust_error::StructuredError;

use crate::facets::Descriptor;

/// A pair of selections that cannot hold together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Incompatibility {
    /// Negation as failure is selected and no predicate is declared closed.
    FailureWithoutClosure,
}

/// Why a contract or an envelope was not admitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContractError {
    /// Two selections cannot hold together.
    Incompatible(Incompatibility),
    /// Admission of a selected alternative is not implemented.
    Unavailable {
        /// The record of the selected alternative.
        descriptor: Descriptor,
    },
    /// A requested ceiling is above the one the host granted.
    BroaderThanGrant,
    /// A requested scope is outside those the host granted.
    ScopeNotGranted {
        /// The name of the scope.
        scope: Box<str>,
    },
    /// A hard value constraint was stated and no implementation enforces
    /// one.
    ValueConstraint,
}

impl fmt::Display for ContractError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Incompatible(Incompatibility::FailureWithoutClosure) => {
                formatter.write_str("negation as failure needs a closure assumption")
            }
            Self::Unavailable { descriptor } => write!(
                formatter,
                "admission of the {} alternative `{}` is {}",
                descriptor.facet, descriptor.id, descriptor.admission
            ),
            Self::BroaderThanGrant => formatter.write_str("the request exceeds the host grant"),
            Self::ScopeNotGranted { scope } => {
                write!(formatter, "the host grant does not include scope `{scope}`")
            }
            Self::ValueConstraint => formatter.write_str("hard value constraints are not enforced"),
        }
    }
}

impl core::error::Error for ContractError {}

impl Incompatibility {
    /// The stable code that a structured error reports for the pair.
    const fn code(self) -> &'static str {
        match self {
            Self::FailureWithoutClosure => "failure-without-closure",
        }
    }
}

impl StructuredError for ContractError {
    thin_rust_error::error_visit! {
        Incompatible(incompatibility) => "contract-incompatible" {
            "incompatibility" => Code(incompatibility.code()),
        },
        Unavailable { descriptor } => "contract-unavailable" {
            "descriptor" => Record(descriptor),
        },
        BroaderThanGrant => "contract-broader-than-grant" {},
        ScopeNotGranted { scope } => "contract-scope-not-granted" {
            "scope" => Identifier(scope),
        },
        ValueConstraint => "contract-value-constraint" {},
    }
}
