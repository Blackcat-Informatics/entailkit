// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! SHA-256 content digests.

use core::fmt;

/// A SHA-256 digest of content.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Digest([u8; 32]);

impl Digest {
    /// The digest of one byte string.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        Self(thin_rust_sha2::Sha256::digest(bytes))
    }

    /// The 32 bytes of the digest.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|byte| write!(formatter, "{byte:02x}"))
    }
}

impl fmt::Debug for Digest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Digest({self})")
    }
}

/// A streaming SHA-256 computation.
///
/// Feeding the same bytes in any split gives the same digest.
#[derive(Debug, Clone, Default)]
pub struct Sha256(Option<thin_rust_sha2::Sha256>);

impl Sha256 {
    /// Starts a computation over no bytes.
    #[must_use]
    pub const fn new() -> Self {
        // Keep construction constant. The first update selects the target path.
        Self(None)
    }

    /// Appends bytes to the message.
    pub fn update(&mut self, bytes: &[u8]) {
        self.0.get_or_insert_default().update(bytes);
    }

    /// Ends the message and returns its digest.
    #[must_use]
    pub fn finish(self) -> Digest {
        Digest(self.0.unwrap_or_default().finalize())
    }
}

#[cfg(test)]
mod tests {
    use super::{Digest, Sha256};
    use alloc::string::ToString;

    /// INVARIANT: the digest is SHA-256, so identities agree with every
    /// other implementation of the standard. The third message spans the
    /// padding boundary, which a single-block implementation gets wrong.
    #[test]
    fn digests_match_the_published_vectors() {
        let cases = [
            (
                "",
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                "abc",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
            (
                "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
        ];
        for (message, expected) in cases {
            let digest = Digest::of(message.as_bytes());
            assert_eq!(digest.to_string(), expected, "{message:?}");
            // The empty message finishes without an update.
            let mut stream = Sha256::new();
            for chunk in message.as_bytes().chunks(7) {
                stream.update(chunk);
            }
            assert_eq!(stream.finish(), digest, "{message:?}");
        }
    }

    /// INVARIANT: a digest depends on the bytes and never on how a caller
    /// split them across updates.
    #[test]
    fn a_split_message_has_the_digest_of_the_whole() {
        let message: alloc::vec::Vec<u8> = (0_u8..=255).cycle().take(1000).collect();
        let whole = Digest::of(&message);
        for split in [0, 1, 55, 56, 63, 64, 65, 128, 999, 1000] {
            let (head, tail) = message.split_at(split);
            let mut hasher = Sha256::new();
            hasher.update(head);
            hasher.update(tail);
            assert_eq!(hasher.finish(), whole, "split at {split}");
        }
    }
}
