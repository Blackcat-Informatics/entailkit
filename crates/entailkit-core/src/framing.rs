// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Versioned, domain-separated, length-framed structural keys.

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::digest::Digest;

/// The kind of thing a structural key identifies.
///
/// Every key begins with its domain, so keys of different kinds never
/// collide. A domain keeps its tag for as long as any stored key uses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Domain {
    /// A base sort.
    Sort,
    /// A type.
    Type,
    /// A declared symbol.
    Symbol,
    /// A term.
    Term,
    /// A rule.
    Rule,
    /// A claim.
    Claim,
    /// A prepared theory.
    Theory,
    /// A resolved contract.
    Contract,
    /// A named scope.
    Scope,
    /// A piece of evidence, or one step of a derivation.
    Evidence,
    /// The rules and the axioms of an entailment regime.
    Regime,
    /// An individual that a rule with existential variables creates.
    Witness,
    /// The rules and the never-derive declarations of a theory, without its
    /// claims.
    Program,
    /// The asserted claims of some scopes of a theory.
    Source,
}

impl Domain {
    /// The byte that opens every key of this domain.
    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Sort => 1,
            Self::Type => 2,
            Self::Symbol => 3,
            Self::Term => 4,
            Self::Rule => 5,
            Self::Claim => 6,
            Self::Theory => 7,
            Self::Contract => 8,
            Self::Scope => 9,
            Self::Evidence => 10,
            Self::Regime => 11,
            Self::Witness => 12,
            Self::Program => 13,
            Self::Source => 14,
        }
    }
}

/// The exchanged identity of a structure.
///
/// Two structures have equal keys exactly when their writers received the
/// same domain, version and field sequence.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StructuralKey(Box<[u8]>);

impl StructuralKey {
    /// The bytes of the key.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The digest of the key.
    #[must_use]
    pub fn digest(&self) -> Digest {
        Digest::of(&self.0)
    }
}

/// Writes the fields of one [`StructuralKey`].
///
/// A variable-length field carries its length, so no two field sequences
/// produce the same bytes.
#[derive(Debug)]
pub struct KeyWriter {
    bytes: Vec<u8>,
}

impl KeyWriter {
    /// Starts a key of one domain at one version of its layout.
    #[must_use]
    pub fn new(domain: Domain, version: u8) -> Self {
        Self {
            bytes: alloc::vec![domain.tag(), version],
        }
    }

    /// Appends an unsigned integer.
    pub fn uint(&mut self, value: u64) -> &mut Self {
        let mut rest = value;
        loop {
            let [low, ..] = rest.to_le_bytes();
            rest >>= 7;
            if rest == 0 {
                self.bytes.push(low & 0x7f);
                return self;
            }
            self.bytes.push(low | 0x80);
        }
    }

    /// Appends a byte string with its length.
    pub fn bytes(&mut self, bytes: &[u8]) -> &mut Self {
        self.uint(bytes.len() as u64);
        self.bytes.extend_from_slice(bytes);
        self
    }

    /// Appends text with its length.
    pub fn text(&mut self, text: &str) -> &mut Self {
        self.bytes(text.as_bytes())
    }

    /// Appends a digest.
    pub fn digest(&mut self, digest: &Digest) -> &mut Self {
        self.bytes.extend_from_slice(digest.as_bytes());
        self
    }

    /// Ends the key.
    #[must_use]
    pub fn finish(self) -> StructuralKey {
        StructuralKey(self.bytes.into_boxed_slice())
    }
}

/// The most bytes that a key of some bytes requests while it is written. Its
/// list doubles as it grows, and the space it leaves is requested until its
/// bytes have moved.
#[must_use]
pub const fn key_bytes(written: u64) -> u64 {
    written.saturating_add(128).saturating_mul(3)
}

#[cfg(test)]
mod tests {
    use super::{Domain, KeyWriter, StructuralKey};

    fn pair(domain: Domain, first: &str, second: &str) -> StructuralKey {
        let mut writer = KeyWriter::new(domain, 1);
        writer.text(first).text(second);
        writer.finish()
    }

    /// INVARIANT: framing is injective. Plain concatenation maps both of
    /// these field sequences to the bytes `abc`.
    #[test]
    fn moving_a_field_boundary_changes_the_key() {
        assert_ne!(
            pair(Domain::Symbol, "ab", "c"),
            pair(Domain::Symbol, "a", "bc")
        );
        assert_eq!(
            pair(Domain::Symbol, "ab", "c"),
            pair(Domain::Symbol, "ab", "c")
        );
    }

    /// INVARIANT: equal fields under different domains are different keys.
    #[test]
    fn the_domain_separates_equal_fields() {
        assert_ne!(
            pair(Domain::Sort, "node", ""),
            pair(Domain::Symbol, "node", "")
        );
    }

    /// BOUNDARY: an integer of eight or more bits takes a continuation
    /// byte, so 128 cannot be read as the two integers 0 and 1.
    #[test]
    fn integers_are_self_delimiting() {
        let mut one = KeyWriter::new(Domain::Term, 1);
        one.uint(128);
        let mut two = KeyWriter::new(Domain::Term, 1);
        two.uint(0).uint(1);
        assert_ne!(one.finish(), two.finish());
    }
}
