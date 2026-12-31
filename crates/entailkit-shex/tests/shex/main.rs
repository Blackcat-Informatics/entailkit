// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The admission of schemas and the validation of graphs, through the public
//! interface and the account that a host passes in.

#[cfg(test)]
mod support;

mod admission;
mod effects;
mod linking;
mod matching;
mod nesting;
mod node;
mod recursion;
mod retained;
