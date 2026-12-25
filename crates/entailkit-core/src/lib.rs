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
//! - [`KeyWriter`] frames a [`StructuralKey`], and [`Digest`] identifies
//!   content.

#![no_std]

extern crate alloc;

mod arena;
mod diagnostic;
mod digest;
mod framing;
mod source;

pub use arena::{Arena, Generation, Handle, HandleError};
pub use diagnostic::{Bound, Diagnostic, Kind, Segment, SourcePath};
pub use digest::{Digest, Sha256};
pub use framing::{Domain, KeyWriter, StructuralKey};
pub use source::SourceRef;
