// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Typed handles, diagnostics, structural keys and digests for `EntailKit`.
//!
//! This package is the lowest layer of the engine. It holds no solver state
//! and reaches no host service: it is `no_std` and uses only the allocation
//! library and first-party foundation packages of `thin-rust`.
//!
//! - [`Arena`] stores values behind [`Handle`]s that carry the [`Generation`]
//!   of the arena that issued them.
//! - [`Diagnostic`] reports a failure with its kind, source path, relevant
//!   bound and typed cause.
//! - [`KeyWriter`] frames a [`StructuralKey`] or digests its fields without
//!   keeping it, and [`Digest`] identifies content.
//! - [`Account`] is what an operation reserves its steps and every other
//!   [`Quantity`] from, and [`Levels`] holds each under its ceiling.

#![no_std]

extern crate alloc;

mod account;
mod arena;
mod diagnostic;
mod digest;
mod framing;
mod graph;
mod memory;
mod source;

pub use account::{ADDRESSABLE, Account, Amounts, Levels, Quantity};
pub use arena::{Arena, Generation, Handle, HandleError};
pub use diagnostic::{Bound, Diagnostic, Kind, Segment, SourcePath, count};
pub use digest::{Digest, Sha256};
pub use framing::{Domain, KeySink, KeyWriter, StructuralKey, key_bytes};
pub use graph::{Components, components, components_bytes};
pub use memory::{
    Scratch, bytes_of, entered, gather_bytes, grow, listed, lists_bytes, map_bytes, total,
};
pub use source::SourceRef;
