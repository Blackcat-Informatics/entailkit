// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The three forms of a derivation and the check of each.

use entailkit::{Evidence, Mismatch, Step};

use crate::engine::Case;
use crate::forms::{Disorder, order};

/// The form of a certificate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Form {
    Ordered,
    Tree,
    Unordered,
}

impl Form {
    /// The name a report prints.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Ordered => "ordered",
            Self::Tree => "tree",
            Self::Unordered => "unordered",
        }
    }
}

/// A certificate as its check receives it.
#[derive(Debug)]
pub(crate) enum Certificate {
    /// Steps the kernel checks as they stand.
    Direct(Evidence),
    /// Steps the ordering pass puts in order for the kernel.
    Permuted(Vec<Step>),
}

/// The obligation a certificate fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refusal {
    Pass(Disorder),
    Kernel(Mismatch),
}

impl Certificate {
    /// The certificate of a form with these steps.
    pub(crate) fn new(case: &Case, form: Form, steps: Vec<Step>) -> Self {
        match form {
            Form::Ordered | Form::Tree => Self::Direct(case.evidence(steps)),
            Form::Unordered => Self::Permuted(steps),
        }
    }

    /// Checks the certificate. `None` means that it concludes the
    /// question.
    pub(crate) fn check(&self, case: &Case) -> Result<Option<Refusal>, String> {
        let ordered;
        let evidence = match self {
            Self::Direct(evidence) => evidence,
            Self::Permuted(steps) => match order(steps) {
                Ok((steps, _)) => {
                    ordered = case.evidence(steps);
                    &ordered
                }
                Err(disorder) => return Ok(Some(Refusal::Pass(disorder))),
            },
        };
        Ok(case.refusal(evidence)?.map(Refusal::Kernel))
    }
}
