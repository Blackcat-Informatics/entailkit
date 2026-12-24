// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! What an engine reports about itself.

use alloc::vec::Vec;

use crate::facets::{Descriptor, Status};

/// One operation of an engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Operation {
    /// The stable identifier of the operation.
    pub id: &'static str,
    /// Whether the operation can be called. A planned operation is never
    /// executable.
    pub status: Status,
}

/// The operations and semantic alternatives an engine registers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capabilities {
    /// The operations of the engine.
    pub operations: Vec<Operation>,
    /// Every registered alternative of every facet.
    pub alternatives: Vec<Descriptor>,
}
