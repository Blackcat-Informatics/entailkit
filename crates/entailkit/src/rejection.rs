// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Why an engine operation was not performed.

use alloc::vec::Vec;
use core::fmt;

use entailkit_contract::ContractError;
use entailkit_core::{Account, Diagnostic, Quantity, bytes_of};
use entailkit_entailment::GraphFault;
use entailkit_ir::TheoryError;
use thin_rust_error::{ErrorValue, StructuredError};

use crate::request::RequestError;

/// The cause of one fault, by the layer that found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// The draft does not state an admissible theory.
    Theory(TheoryError),
    /// The selection or the envelopes are not admissible.
    Contract(ContractError),
    /// The request does not fit the prepared theory.
    Request(RequestError),
    /// The triples given to a materialization are no RDF 1.2 graph, or they
    /// are too many.
    Graph(GraphFault),
}

impl fmt::Display for Cause {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Theory(error) => error.fmt(formatter),
            Self::Contract(error) => error.fmt(formatter),
            Self::Request(error) => error.fmt(formatter),
            Self::Graph(fault) => fault.fmt(formatter),
        }
    }
}

impl core::error::Error for Cause {}

impl StructuredError for Cause {
    thin_rust_error::error_visit! {
        Theory(error) => "cause-theory" { "cause" => Cause(error) },
        Contract(error) => "cause-contract" { "cause" => Cause(error) },
        Request(error) => "cause-request" { "cause" => Cause(error) },
        Graph(error) => "cause-graph" { "cause" => Cause(error) },
    }
}

/// The faults that stopped an operation.
///
/// A rejection holds at least one diagnostic. An operation reports together
/// the faults it finds in one pass, and its own documentation states which
/// faults hide others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejection(Vec<Diagnostic<Cause>>);

impl Rejection {
    /// The rejection for the diagnostics of one layer.
    pub(crate) fn lift<C>(diagnostics: Vec<Diagnostic<C>>, cause: fn(C) -> Cause) -> Self {
        Self(
            diagnostics
                .into_iter()
                .map(|fault| fault.map_cause(cause))
                .collect(),
        )
    }

    /// Holds the destination list while the layer's diagnostics are
    /// still live. The paths and names move with the diagnostics.
    pub(crate) fn charged<C, A: Account + ?Sized>(
        diagnostics: Vec<Diagnostic<C>>,
        cause: fn(C) -> Cause,
        account: &mut A,
    ) -> Result<Self, A::Stop> {
        account.hold(
            Quantity::Memory,
            bytes_of::<Diagnostic<Cause>>(diagnostics.len()),
        )?;
        Ok(Self::lift(diagnostics, cause))
    }

    /// The rejection for faults already stated as causes.
    pub(crate) const fn new(diagnostics: Vec<Diagnostic<Cause>>) -> Self {
        Self(diagnostics)
    }

    /// The diagnostics, in the order the checks found them.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic<Cause>] {
        &self.0
    }
}

impl fmt::Display for Rejection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (position, diagnostic) in self.0.iter().enumerate() {
            if position > 0 {
                formatter.write_str("\n")?;
            }
            diagnostic.fmt(formatter)?;
        }
        Ok(())
    }
}

impl core::error::Error for Rejection {}

impl StructuredError for Rejection {
    thin_rust_error::error_visit! {
        @tuple self (diagnostics) => "rejection" {
            "diagnostics" => List(diagnostics.iter().map(|fault| ErrorValue::Cause(fault))),
        }
    }
}
