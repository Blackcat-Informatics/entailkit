// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The termination analysis of a chase of existential rules.
//!
//! [`certify`] searches for a
//! [`TerminationCertificate`](entailkit_evidence::TerminationCertificate)
//! of the rules of a theory. Rules that no implemented criterion certifies
//! are refused. The refusal states that no certificate was found. It does
//! not state that a chase diverges.
//!
//! This package decides nothing: a caller relies only on a certificate that
//! the kernel accepts.

#![no_std]

extern crate alloc;

mod acyclicity;

pub use acyclicity::certify;
