// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Sorts and simple types with their order.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use core::mem::size_of;

use entailkit_core::{Arena, Digest, Domain, Handle, KeyWriter, entered, key_bytes, map_bytes};

use crate::error::TermError;

/// The highest order a type may have.
///
/// A base type has rank zero and `A -> B` has rank
/// `max(rank(A) + 1, rank(B))`. The order of a type is its rank plus one.
pub const MAX_ORDER: u8 = 4;

/// The layout version of sort and type keys.
const VERSION: u8 = 1;

/// A named base sort.
#[derive(Debug)]
pub struct Sort {
    digest: Digest,
}

/// The handle of a base sort.
pub type SortId = Handle<Sort>;

/// A simple type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Type {
    /// The type of propositions.
    Prop,
    /// The type of the members of a base sort.
    Base(SortId),
    /// The type of functions from `argument` to `result`.
    Arrow {
        /// The type of the argument.
        argument: TypeId,
        /// The type of the result.
        result: TypeId,
    },
}

/// An interned type with its cached rank and digest.
#[derive(Debug)]
pub struct TypeEntry {
    ty: Type,
    rank: u8,
    digest: Digest,
}

/// The handle of a type.
pub type TypeId = Handle<TypeEntry>;

/// The sorts and types of one store.
#[derive(Debug, Default)]
pub(crate) struct Types {
    sorts: Arena<Sort>,
    sort_names: BTreeMap<Box<str>, SortId>,
    entries: Arena<TypeEntry>,
    interned: BTreeMap<Type, TypeId>,
    /// The size of the names of the sorts.
    names: u64,
    /// The numbers the sorts and the types hold.
    parts: u64,
}

/// The bytes of one number: a kind or a part.
pub(crate) const PART: u64 = 4;

impl Types {
    /// The bytes the types request.
    pub(crate) fn memory(&self) -> u64 {
        self.sorts
            .memory()
            .saturating_add(map_bytes::<(Box<str>, SortId)>(self.sort_names.len()))
            .saturating_add(self.names)
            .saturating_add(self.entries.memory())
            .saturating_add(map_bytes::<(Type, TypeId)>(self.interned.len()))
    }

    /// The most bytes that stating a sort with a name of some bytes requests.
    pub(crate) fn sort_room(&self, name: usize) -> u64 {
        let name = name as u64;
        self.sorts
            .room(1)
            .saturating_add(entered::<(Box<str>, SortId)>(self.sort_names.len(), 1))
            .saturating_add(name)
            .saturating_add(key_bytes(name))
    }

    /// The most bytes that stating a type requests.
    pub(crate) fn type_room(&self) -> u64 {
        self.entries
            .room(1)
            .saturating_add(entered::<(Type, TypeId)>(self.interned.len(), 1))
            .saturating_add(key_bytes(2 * size_of::<Digest>() as u64))
    }

    /// The size of the sorts and the types.
    pub(crate) const fn bytes(&self) -> u64 {
        self.names.saturating_add(self.parts.saturating_mul(PART))
    }

    pub(crate) fn sort(&mut self, name: &str) -> Result<SortId, TermError> {
        if let Some(&known) = self.sort_names.get(name) {
            return Ok(known);
        }
        let mut key = KeyWriter::new(Domain::Sort, VERSION);
        key.text(name);
        let sort = Sort {
            digest: key.finish().digest(),
        };
        let id = self.sorts.push(sort)?;
        self.sort_names.insert(name.into(), id);
        self.names = self.names.saturating_add(name.len() as u64);
        self.parts = self.parts.saturating_add(1);
        Ok(id)
    }

    pub(crate) fn sort_digest(&self, sort: SortId) -> Result<Digest, TermError> {
        Ok(self.sorts.get(sort)?.digest)
    }

    pub(crate) fn intern(&mut self, ty: Type) -> Result<TypeId, TermError> {
        if let Some(&known) = self.interned.get(&ty) {
            return Ok(known);
        }
        let mut key = KeyWriter::new(Domain::Type, VERSION);
        let rank = match ty {
            Type::Prop => {
                key.uint(0);
                0
            }
            Type::Base(sort) => {
                key.uint(1).digest(&self.sorts.get(sort)?.digest);
                0
            }
            Type::Arrow { argument, result } => {
                let argument = self.entries.get(argument)?;
                let result = self.entries.get(result)?;
                key.uint(2).digest(&argument.digest).digest(&result.digest);
                let rank = argument.rank.saturating_add(1).max(result.rank);
                if rank >= MAX_ORDER {
                    return Err(TermError::OrderExceeded {
                        order: rank.saturating_add(1),
                        limit: MAX_ORDER,
                    });
                }
                rank
            }
        };
        let id = self.entries.push(TypeEntry {
            ty,
            rank,
            digest: key.finish().digest(),
        })?;
        self.interned.insert(ty, id);
        self.parts = self.parts.saturating_add(match ty {
            Type::Prop => 1,
            Type::Base(_) => 2,
            Type::Arrow { .. } => 3,
        });
        Ok(id)
    }

    pub(crate) fn get(&self, ty: TypeId) -> Result<Type, TermError> {
        Ok(self.entries.get(ty)?.ty)
    }

    pub(crate) fn order(&self, ty: TypeId) -> Result<u8, TermError> {
        Ok(self.entries.get(ty)?.rank.saturating_add(1))
    }

    pub(crate) fn digest(&self, ty: TypeId) -> Result<Digest, TermError> {
        Ok(self.entries.get(ty)?.digest)
    }
}
