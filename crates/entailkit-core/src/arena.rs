// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Arenas whose handles name the arena that issued them.

use alloc::vec::Vec;
use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;
use core::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

use thin_rust_error::StructuredError;

use crate::account::Account;
use crate::memory::{bytes_of, grow, regrown};

/// The next generation to issue. Generations only distinguish arenas within
/// one process and never leave it.
static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

/// The identity of one arena within a process.
///
/// A generation is compared for equality only. It is not a durable
/// identifier and no result depends on its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Generation(u64);

impl Generation {
    /// Issues a generation that no other arena in this process holds.
    #[must_use]
    pub fn fresh() -> Self {
        Self(NEXT_GENERATION.fetch_add(1, AtomicOrdering::Relaxed))
    }
}

/// A dense index into one [`Arena`], branded by the type it names.
///
/// A handle is valid only in the arena that issued it.
pub struct Handle<T> {
    index: u32,
    generation: Generation,
    marker: PhantomData<fn() -> T>,
}

impl<T> Handle<T> {
    /// The position of the value in its arena.
    #[must_use]
    pub const fn index(self) -> u32 {
        self.index
    }

    /// The generation of the arena that issued this handle.
    #[must_use]
    pub const fn generation(self) -> Generation {
        self.generation
    }
}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Handle<T> {}

impl<T> PartialEq for Handle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && self.generation == other.generation
    }
}

impl<T> Eq for Handle<T> {}

impl<T> PartialOrd for Handle<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for Handle<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.generation, self.index).cmp(&(other.generation, other.index))
    }
}

impl<T> Hash for Handle<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.index.hash(state);
        self.generation.hash(state);
    }
}

impl<T> fmt::Debug for Handle<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "#{}@{}", self.index, self.generation.0)
    }
}

/// Why an arena refused a handle or a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleError {
    /// The handle was issued by another arena.
    ForeignGeneration {
        /// The generation of the arena that was asked.
        expected: Generation,
        /// The generation the handle carries.
        found: Generation,
    },
    /// The handle names a position the arena does not hold.
    OutOfRange {
        /// The position the handle names.
        index: u32,
        /// The number of values in the arena.
        length: u32,
    },
    /// The arena holds as many values as a handle can name.
    Full,
}

impl fmt::Display for HandleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ForeignGeneration { .. } => formatter.write_str("handle from another arena"),
            Self::OutOfRange { index, length } => {
                write!(formatter, "handle {index} outside an arena of {length}")
            }
            Self::Full => formatter.write_str("arena is full"),
        }
    }
}

impl core::error::Error for HandleError {}

impl StructuredError for HandleError {
    thin_rust_error::error_visit! {
        ForeignGeneration { expected, found } => "handle-foreign-generation" {
            "expected" => Record(expected),
            "found" => Record(found),
        },
        OutOfRange { index, length } => "handle-out-of-range" {
            "index" => Unsigned(u128::from(*index)),
            "length" => Unsigned(u128::from(*length)),
        },
        Full => "handle-full" {},
    }
}

impl StructuredError for Generation {
    thin_rust_error::error_visit! {
        @tuple self (value) => "generation" {
            "value" => Unsigned(u128::from(*value)),
        }
    }
}

impl<T> StructuredError for Handle<T> {
    thin_rust_error::error_visit! {
        @record self { index, generation, marker } => "handle" {
            "index" => Unsigned(u128::from(self.index)),
            "generation" => Record(&self.generation),
        }
    }
}

/// An append-only store of values named by [`Handle`]s.
#[derive(Debug)]
pub struct Arena<T> {
    generation: Generation,
    items: Vec<T>,
}

impl<T> Arena<T> {
    /// Creates an empty arena with a fresh generation.
    #[must_use]
    pub fn new() -> Self {
        Self {
            generation: Generation::fresh(),
            items: Vec::new(),
        }
    }

    /// The generation every handle of this arena carries.
    #[must_use]
    pub const fn generation(&self) -> Generation {
        self.generation
    }

    /// The bytes the arena requests for its places. What its values box is
    /// not part of it.
    #[must_use]
    pub const fn memory(&self) -> u64 {
        bytes_of::<T>(self.items.capacity())
    }

    /// The most bytes that the arena requests beyond [`Arena::memory`] while
    /// some more values are pushed.
    #[must_use]
    pub fn room(&self, more: usize) -> u64 {
        regrown::<T>(self.items.capacity(), self.items.len().saturating_add(more))
    }

    /// Makes room for some more values, as [`grow`] does for a list.
    ///
    /// # Errors
    ///
    /// Returns the stop of the account.
    pub fn grow<A: Account + ?Sized>(
        &mut self,
        more: usize,
        account: &mut A,
    ) -> Result<(), A::Stop> {
        grow(&mut self.items, more, account)
    }

    /// The number of values stored.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether the arena holds no value.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Stores a value and returns its handle.
    ///
    /// # Errors
    ///
    /// Returns [`HandleError::Full`] when the arena already holds as many
    /// values as a handle can name.
    pub fn push(&mut self, item: T) -> Result<Handle<T>, HandleError> {
        let Ok(index) = u32::try_from(self.items.len()) else {
            return Err(HandleError::Full);
        };
        self.items.push(item);
        Ok(self.handle(index))
    }

    /// Returns the value a handle names.
    ///
    /// # Errors
    ///
    /// Returns [`HandleError::ForeignGeneration`] for a handle of another
    /// arena and [`HandleError::OutOfRange`] for a position this arena does
    /// not hold.
    pub fn get(&self, handle: Handle<T>) -> Result<&T, HandleError> {
        if handle.generation != self.generation {
            return Err(HandleError::ForeignGeneration {
                expected: self.generation,
                found: handle.generation,
            });
        }
        let length = u32::try_from(self.items.len()).unwrap_or(u32::MAX);
        usize::try_from(handle.index)
            .ok()
            .and_then(|position| self.items.get(position))
            .ok_or(HandleError::OutOfRange {
                index: handle.index,
                length,
            })
    }

    /// Visits every value with its handle, in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (Handle<T>, &T)> {
        (0_u32..)
            .zip(&self.items)
            .map(|(index, item)| (self.handle(index), item))
    }

    const fn handle(&self, index: u32) -> Handle<T> {
        Handle {
            index,
            generation: self.generation,
            marker: PhantomData,
        }
    }
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{Arena, HandleError};

    /// INVARIANT: a handle resolves only in the arena that issued it, even
    /// when another arena holds a value at the same position.
    #[test]
    fn a_handle_of_another_generation_is_rejected() {
        let mut first = Arena::new();
        let mut second = Arena::new();
        let in_first = first.push("permit").expect("an empty arena has room");
        let in_second = second.push("receipt").expect("an empty arena has room");

        assert_eq!(first.get(in_first), Ok(&"permit"));
        assert_eq!(in_first.index(), in_second.index());
        assert_eq!(
            first.get(in_second),
            Err(HandleError::ForeignGeneration {
                expected: first.generation(),
                found: second.generation(),
            })
        );
    }

    /// INVARIANT: handles follow insertion order, so an arena replays
    /// deterministically.
    #[test]
    fn handles_are_dense_in_insertion_order() {
        let mut arena = Arena::new();
        let earlier = arena.push('a').expect("an empty arena has room");
        let later = arena.push('b').expect("an arena of one has room");

        assert_eq!((earlier.index(), later.index()), (0, 1));
        let visited: alloc::vec::Vec<_> =
            arena.iter().map(|(handle, item)| (handle, *item)).collect();
        assert_eq!(visited, [(earlier, 'a'), (later, 'b')]);
    }
}
