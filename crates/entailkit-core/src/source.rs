// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! References to the source material a claim comes from.

use alloc::boxed::Box;
use core::fmt;

/// The host's name for one piece of source material.
///
/// The engine compares references for equality and carries them into
/// evidence. It never opens, fetches or interprets one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceRef(Box<str>);

impl SourceRef {
    /// Wraps the host's name for a source.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self(name.into())
    }

    /// The host's name for the source.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SourceRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
