// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The store of symbols, variables and terms.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use entailkit_core::{
    Arena, Digest, Domain, Handle, HandleError, KeyWriter, bytes_of, entered, key_bytes,
    lists_bytes, map_bytes,
};

use crate::error::TermError;
use crate::types::{PART, SortId, Type, TypeId, Types};

/// The layout version of symbol and term keys.
const VERSION: u8 = 1;

/// A declared symbol.
#[derive(Debug)]
pub struct Symbol {
    name: Box<str>,
    ty: TypeId,
    digest: Digest,
}

/// The handle of a declared symbol.
pub type SymbolId = Handle<Symbol>;

/// A declared variable.
#[derive(Debug)]
pub struct Variable {
    name: Box<str>,
    ty: TypeId,
}

/// The handle of a declared variable.
///
/// Each declaration is a different variable, whatever its name.
pub type VariableId = Handle<Variable>;

/// The shape of one term.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Term {
    /// A declared symbol.
    Const(SymbolId),
    /// A variable no binder has bound.
    Free(VariableId),
    /// A bound variable, named by the number of binders between it and its
    /// own binder.
    Bound {
        /// The number of binders between the variable and its binder.
        index: u32,
        /// The type of the variable.
        ty: TypeId,
    },
    /// A head applied to all of its arguments in order. The head is never
    /// itself an application.
    App {
        /// The applied term.
        head: TermId,
        /// The arguments, first to last.
        arguments: Box<[TermId]>,
    },
    /// A function of one parameter.
    Lam {
        /// The type of the parameter.
        parameter: TypeId,
        /// The body, in which index zero names the parameter.
        body: TermId,
    },
}

/// An interned term with what the store knows about it.
#[derive(Debug)]
pub struct TermEntry {
    term: Term,
    ty: TypeId,
    digest: Digest,
    /// The number of enclosing binders the term needs.
    loose: u32,
    /// One free variable of the term, when it has any.
    free: Option<VariableId>,
    /// The number of nodes of the term written out as a tree.
    expanded: u64,
}

/// The handle of a term.
pub type TermId = Handle<TermEntry>;

/// The memo of one abstraction: the result for a term at a binder depth.
type Closed = BTreeMap<(TermId, u32), TermId>;

/// The variables one abstraction binds, each with the index it has directly
/// under the binders.
type Binders = BTreeMap<VariableId, u32>;

/// What one operation on a store can add to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Addition {
    /// A sort with a name of some bytes.
    Sort(usize),
    /// A type.
    Type,
    /// A symbol with a name of some bytes.
    Symbol(usize),
    /// A variable with a name of some bytes.
    Variable(usize),
    /// A term with some arguments, those of its head included.
    Term(usize),
    /// The terms that closing a term over some variables rebuilds. The term
    /// has some nodes.
    Closed {
        /// The nodes, with each part that is shared counted once for each
        /// place it stands in.
        nodes: u64,
        /// The number of variables.
        variables: usize,
    },
    /// An abstraction over a body of some nodes, with its type.
    Abstraction(u64),
}

/// A store of sorts, types, symbols, variables and well-typed terms.
///
/// Equal terms share one handle. A handle is valid only in the store that
/// issued it, and every operation refuses a handle of another store.
#[derive(Debug, Default)]
pub struct TermStore {
    types: Types,
    symbols: Arena<Symbol>,
    symbol_names: BTreeMap<Box<str>, SymbolId>,
    variables: Arena<Variable>,
    terms: Arena<TermEntry>,
    interned: BTreeMap<Term, TermId>,
    /// The size of the symbols, the variables and the terms.
    bytes: u64,
    /// The bytes that the names and the arguments box.
    boxed: u64,
    /// An upper bound on the name in a repeated binder diagnostic.
    longest_variable: usize,
}

impl TermStore {
    /// The bytes the store requests besides itself, with its maps at an upper
    /// bound.
    #[must_use]
    pub fn memory(&self) -> u64 {
        self.types
            .memory()
            .saturating_add(self.symbols.memory())
            .saturating_add(map_bytes::<(Box<str>, SymbolId)>(self.symbol_names.len()))
            .saturating_add(self.variables.memory())
            .saturating_add(self.terms.memory())
            .saturating_add(map_bytes::<(Term, TermId)>(self.interned.len()))
            .saturating_add(self.boxed)
    }

    /// The most bytes that an operation requests beyond
    /// [`TermStore::memory`]: what the store keeps of it, and what the
    /// operation needs until it ends.
    #[must_use]
    pub fn room(&self, addition: Addition) -> u64 {
        match addition {
            Addition::Sort(name) => self.types.sort_room(name),
            Addition::Type => self.types.type_room(),
            Addition::Symbol(name) => self
                .symbols
                .room(1)
                .saturating_add(entered::<(Box<str>, SymbolId)>(self.symbol_names.len(), 1))
                .saturating_add(bytes_of::<[u8; 2]>(name))
                .saturating_add(key_bytes(name as u64)),
            Addition::Variable(name) => self.variables.room(1).saturating_add(name as u64),
            Addition::Term(arguments) => self.term_room(1, arguments),
            Addition::Closed { nodes, variables } => {
                let nodes = usize::try_from(nodes).unwrap_or(usize::MAX);
                // A repeated binder copies one name into its diagnostic.
                let name = if variables > 1 {
                    self.longest_variable
                } else {
                    0
                };
                // A term is copied while its parts are rebuilt in a list.
                self.term_room(nodes, nodes)
                    .saturating_add(bytes_of::<TermId>(nodes))
                    .saturating_add(lists_bytes::<TermId>(1, nodes))
                    .saturating_add(map_bytes::<((TermId, u32), TermId)>(nodes))
                    .saturating_add(lists_bytes::<(TermId, u32)>(1, nodes))
                    .saturating_add(map_bytes::<(VariableId, u32)>(variables))
                    .saturating_add(name as u64)
            }
            Addition::Abstraction(nodes) => {
                let nodes = nodes.saturating_add(1);
                let closed = Addition::Closed {
                    nodes,
                    variables: 1,
                };
                self.room(closed).saturating_add(self.types.type_room())
            }
        }
    }

    /// The most bytes that interning some terms with some arguments together
    /// requests. A term is held once in its place and once as a key.
    fn term_room(&self, terms: usize, arguments: usize) -> u64 {
        let named = bytes_of::<Digest>(arguments.saturating_add(3));
        self.terms
            .room(terms)
            .saturating_add(entered::<(Term, TermId)>(self.interned.len(), terms))
            .saturating_add(bytes_of::<[TermId; 2]>(arguments))
            .saturating_add(key_bytes(named))
    }

    /// Creates an empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The size of what the store holds: each name at its length, and four
    /// bytes for the kind of each sort, symbol, variable, type and term and
    /// for each part it names. It is the same on every target.
    #[must_use]
    pub const fn bytes(&self) -> u64 {
        self.types.bytes().saturating_add(self.bytes)
    }

    /// The most bytes that [`TermStore::bytes`] grows by when one term of
    /// some parts is stated.
    #[must_use]
    pub const fn term_size(parts: u64) -> u64 {
        PART.saturating_mul(parts.saturating_add(1))
    }

    /// The most bytes that [`TermStore::bytes`] grows by when a term is
    /// closed that has some nodes when it is written out.
    #[must_use]
    pub const fn closed_size(nodes: u64) -> u64 {
        // A node has at most three numbers besides its place in another.
        nodes.saturating_mul(4 * PART)
    }

    /// Counts a named declaration.
    fn named_size(&mut self, name: &str) {
        let size = (name.len() as u64).saturating_add(Self::term_size(1));
        self.bytes = self.bytes.saturating_add(size);
    }

    /// Returns the base sort of a name, declaring it on first use.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] when the store is full.
    pub fn sort(&mut self, name: &str) -> Result<SortId, TermError> {
        self.types.sort(name)
    }

    /// The content digest of a base sort.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store.
    pub fn sort_digest(&self, sort: SortId) -> Result<Digest, TermError> {
        self.types.sort_digest(sort)
    }

    /// Returns the type of propositions.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] when the store is full.
    pub fn prop(&mut self) -> Result<TypeId, TermError> {
        self.types.intern(Type::Prop)
    }

    /// Returns the type of the members of a base sort.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store or a
    /// full store.
    pub fn base(&mut self, sort: SortId) -> Result<TypeId, TermError> {
        self.types.intern(Type::Base(sort))
    }

    /// Returns the type of functions from `argument` to `result`.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::OrderExceeded`] when the type would be above
    /// [`MAX_ORDER`](crate::MAX_ORDER), and [`TermError::Handle`] for a
    /// handle of another store or a full store.
    pub fn arrow(&mut self, argument: TypeId, result: TypeId) -> Result<TypeId, TermError> {
        self.types.intern(Type::Arrow { argument, result })
    }

    /// The shape of a type.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store.
    pub fn ty(&self, ty: TypeId) -> Result<Type, TermError> {
        self.types.get(ty)
    }

    /// The order of a type: its rank plus one.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store.
    pub fn order(&self, ty: TypeId) -> Result<u8, TermError> {
        self.types.order(ty)
    }

    /// The content digest of a type.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store.
    pub fn type_digest(&self, ty: TypeId) -> Result<Digest, TermError> {
        self.types.digest(ty)
    }

    /// Declares a symbol, or returns the symbol already declared with this
    /// name and type.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::ConflictingSymbol`] when the name is declared
    /// with another type, and [`TermError::Handle`] for a handle of another
    /// store or a full store.
    pub fn symbol(&mut self, name: &str, ty: TypeId) -> Result<SymbolId, TermError> {
        let type_digest = self.types.digest(ty)?;
        if let Some(&known) = self.symbol_names.get(name) {
            if self.symbols.get(known)?.ty == ty {
                return Ok(known);
            }
            return Err(TermError::ConflictingSymbol { name: name.into() });
        }
        let mut key = KeyWriter::new(Domain::Symbol, VERSION);
        key.text(name).digest(&type_digest);
        let symbol = Symbol {
            name: name.into(),
            ty,
            digest: key.finish().digest(),
        };
        let id = self.symbols.push(symbol)?;
        self.named_size(name);
        self.boxed = self.boxed.saturating_add(bytes_of::<[u8; 2]>(name.len()));
        self.symbol_names.insert(name.into(), id);
        Ok(id)
    }

    /// The symbol of a name, or `None` for a name the store does not
    /// declare.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<SymbolId> {
        self.symbol_names.get(name).copied()
    }

    /// The name of a symbol.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store.
    pub fn symbol_name(&self, symbol: SymbolId) -> Result<&str, TermError> {
        Ok(&self.symbols.get(symbol)?.name)
    }

    /// The type of a symbol.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store.
    pub fn symbol_type(&self, symbol: SymbolId) -> Result<TypeId, TermError> {
        Ok(self.symbols.get(symbol)?.ty)
    }

    /// The content digest of a symbol: its name and type.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store.
    pub fn symbol_digest(&self, symbol: SymbolId) -> Result<Digest, TermError> {
        Ok(self.symbols.get(symbol)?.digest)
    }

    /// Declares a new variable. Two declarations with one name are two
    /// variables.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store or a
    /// full store.
    pub fn variable(&mut self, name: &str, ty: TypeId) -> Result<VariableId, TermError> {
        self.types.get(ty)?;
        let id = self.variables.push(Variable {
            name: name.into(),
            ty,
        })?;
        self.longest_variable = self.longest_variable.max(name.len());
        self.named_size(name);
        self.boxed = self.boxed.saturating_add(name.len() as u64);
        Ok(id)
    }

    /// The name a variable was declared with.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store.
    pub fn variable_name(&self, variable: VariableId) -> Result<&str, TermError> {
        Ok(&self.variables.get(variable)?.name)
    }

    /// The type a variable was declared with.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store.
    pub fn variable_type(&self, variable: VariableId) -> Result<TypeId, TermError> {
        Ok(self.variables.get(variable)?.ty)
    }

    /// Returns the term that is a symbol.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store or a
    /// full store.
    pub fn constant(&mut self, symbol: SymbolId) -> Result<TermId, TermError> {
        let ty = self.symbols.get(symbol)?.ty;
        self.intern(Term::Const(symbol), ty)
    }

    /// Returns the term that is a free variable.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store or a
    /// full store.
    pub fn free(&mut self, variable: VariableId) -> Result<TermId, TermError> {
        let ty = self.variables.get(variable)?.ty;
        self.intern(Term::Free(variable), ty)
    }

    /// Applies a head to arguments in order.
    ///
    /// Applying the result to further arguments gives the same term as
    /// applying the head to all of them at once.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::IllSorted`] for an argument whose type its
    /// position does not accept, [`TermError::TooManyArguments`] when the
    /// head accepts fewer arguments, and [`TermError::Handle`] for a handle
    /// of another store or a full store.
    pub fn apply(&mut self, head: TermId, arguments: &[TermId]) -> Result<TermId, TermError> {
        let mut ty = self.terms.get(head)?.ty;
        for (position, &argument) in (0_u32..).zip(arguments) {
            let found = self.terms.get(argument)?.ty;
            let Type::Arrow {
                argument: expected,
                result,
            } = self.types.get(ty)?
            else {
                return Err(TermError::TooManyArguments {
                    accepted: position,
                    given: u32::try_from(arguments.len()).unwrap_or(u32::MAX),
                });
            };
            if expected != found {
                return Err(TermError::IllSorted {
                    position,
                    expected,
                    found,
                });
            }
            ty = result;
        }
        if arguments.is_empty() {
            return Ok(head);
        }
        let (head, arguments) = match &self.terms.get(head)?.term {
            Term::App {
                head: inner,
                arguments: earlier,
            } => (*inner, earlier.iter().chain(arguments).copied().collect()),
            _ => (head, arguments.into()),
        };
        self.intern(Term::App { head, arguments }, ty)
    }

    /// Binds one variable over a body and returns the function.
    ///
    /// The work is bounded by the size of the body written out as a tree.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::OrderExceeded`] when the function type would be
    /// above [`MAX_ORDER`](crate::MAX_ORDER), and [`TermError::Handle`] for
    /// a handle of another store or a full store.
    pub fn lambda(&mut self, variable: VariableId, body: TermId) -> Result<TermId, TermError> {
        let parameter = self.variables.get(variable)?.ty;
        let body = self.close(body, &[variable])?;
        let result = self.terms.get(body)?.ty;
        let ty = self.types.intern(Type::Arrow {
            argument: parameter,
            result,
        })?;
        self.intern(Term::Lam { parameter, body }, ty)
    }

    /// Binds a telescope of variables over a term.
    ///
    /// The result stands under one binder for each variable, the first
    /// variable outermost. Each occurrence of a telescope variable becomes a
    /// bound variable, and a bound variable that already pointed outside the
    /// term still points at its own binder.
    ///
    /// The work is bounded by the length of the telescope plus the size of
    /// the term written out as a tree.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::RepeatedBinder`] when a variable appears twice
    /// in the telescope, and [`TermError::Handle`] for a handle of another
    /// store or a full store.
    pub fn close(&mut self, term: TermId, telescope: &[VariableId]) -> Result<TermId, TermError> {
        self.terms.get(term)?;
        let width = u32::try_from(telescope.len()).map_err(|_error| HandleError::Full)?;
        let mut binders = Binders::new();
        for (position, &variable) in (0_u32..).zip(telescope) {
            let name = &self.variables.get(variable)?.name;
            if binders.insert(variable, width - 1 - position).is_some() {
                return Err(TermError::RepeatedBinder {
                    variable: name.clone(),
                });
            }
        }
        let mut closed = term;
        let mut done = Closed::new();
        let mut stack = alloc::vec![(term, 0_u32)];
        while let Some(&(current, depth)) = stack.last() {
            if !done.contains_key(&(current, depth)) {
                let Some(rebuilt) = self.rebuild(current, depth, &binders, &done, &mut stack)?
                else {
                    continue;
                };
                done.insert((current, depth), rebuilt);
                if current == term && depth == 0 {
                    closed = rebuilt;
                }
            }
            stack.pop();
        }
        Ok(closed)
    }

    /// The shape of a term.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store.
    pub fn term(&self, term: TermId) -> Result<&Term, TermError> {
        Ok(&self.terms.get(term)?.term)
    }

    /// The type of a term.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store.
    pub fn type_of(&self, term: TermId) -> Result<TypeId, TermError> {
        Ok(self.terms.get(term)?.ty)
    }

    /// One free variable of a term, or `None` when it has no free variable.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store.
    pub fn free_variable(&self, term: TermId) -> Result<Option<VariableId>, TermError> {
        Ok(self.terms.get(term)?.free)
    }

    /// The number of nodes of a term written out as a tree, counting a
    /// shared subterm once for each use. The count saturates.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::Handle`] for a handle of another store.
    pub fn expanded_size(&self, term: TermId) -> Result<u64, TermError> {
        Ok(self.terms.get(term)?.expanded)
    }

    /// The content digest of a term with no free variable.
    ///
    /// Equal digests mean equal structure over equal names and types. The
    /// digest does not depend on the order in which a store received its
    /// declarations.
    ///
    /// # Errors
    ///
    /// Returns [`TermError::OpenTerm`] for a term with a free variable, and
    /// [`TermError::Handle`] for a handle of another store.
    pub fn digest(&self, term: TermId) -> Result<Digest, TermError> {
        let entry = self.terms.get(term)?;
        match entry.free {
            Some(variable) => Err(TermError::OpenTerm {
                variable: self.variables.get(variable)?.name.clone(),
            }),
            None => Ok(entry.digest),
        }
    }

    /// Rebuilds one term of an abstraction, or schedules the children it
    /// still needs and returns `None`.
    fn rebuild(
        &mut self,
        current: TermId,
        depth: u32,
        binders: &Binders,
        done: &Closed,
        stack: &mut Vec<(TermId, u32)>,
    ) -> Result<Option<TermId>, TermError> {
        let width = u32::try_from(binders.len()).map_err(|_error| HandleError::Full)?;
        let entry = self.terms.get(current)?;
        if entry.free.is_none() && entry.loose <= depth {
            return Ok(Some(current));
        }
        let ty = entry.ty;
        let rebuilt = match entry.term.clone() {
            Term::Const(_) => current,
            Term::Free(variable) => match binders.get(&variable) {
                Some(&offset) => {
                    let index = depth.saturating_add(offset);
                    self.intern(Term::Bound { index, ty }, ty)?
                }
                None => current,
            },
            Term::Bound { index, ty } => self.intern(
                Term::Bound {
                    index: index.saturating_add(width),
                    ty,
                },
                ty,
            )?,
            Term::App { head, arguments } => {
                let children = || core::iter::once(head).chain(arguments.iter().copied());
                let rebuilt: Vec<TermId> = children()
                    .filter_map(|child| done.get(&(child, depth)).copied())
                    .collect();
                let Some((&head, arguments)) = rebuilt
                    .split_first()
                    .filter(|_| rebuilt.len() > arguments.len())
                else {
                    stack.extend(
                        children()
                            .filter(|child| !done.contains_key(&(*child, depth)))
                            .map(|child| (child, depth)),
                    );
                    return Ok(None);
                };
                self.intern(
                    Term::App {
                        head,
                        arguments: arguments.into(),
                    },
                    ty,
                )?
            }
            Term::Lam { parameter, body } => {
                let inner = depth.saturating_add(1);
                let Some(&body) = done.get(&(body, inner)) else {
                    stack.push((body, inner));
                    return Ok(None);
                };
                self.intern(Term::Lam { parameter, body }, ty)?
            }
        };
        Ok(Some(rebuilt))
    }

    /// Returns the handle of a term of a known type, inserting it on first
    /// use.
    fn intern(&mut self, term: Term, ty: TypeId) -> Result<TermId, TermError> {
        if let Some(&known) = self.interned.get(&term) {
            return Ok(known);
        }
        let mut key = KeyWriter::new(Domain::Term, VERSION);
        let (loose, free, expanded) = match &term {
            Term::Const(symbol) => {
                key.uint(0).digest(&self.symbols.get(*symbol)?.digest);
                (0, None, 1)
            }
            Term::Free(variable) => {
                key.uint(1).uint(u64::from(variable.index()));
                (0, Some(*variable), 1)
            }
            Term::Bound { index, .. } => {
                key.uint(2).uint(u64::from(*index));
                (index.saturating_add(1), None, 1)
            }
            Term::App { head, arguments } => {
                let head = self.terms.get(*head)?;
                key.uint(3)
                    .digest(&head.digest)
                    .uint(arguments.len() as u64);
                let mut loose = head.loose;
                let mut free = head.free;
                let mut expanded = head.expanded.saturating_add(1);
                for argument in arguments {
                    let argument = self.terms.get(*argument)?;
                    key.digest(&argument.digest);
                    loose = loose.max(argument.loose);
                    free = free.or(argument.free);
                    expanded = expanded.saturating_add(argument.expanded);
                }
                (loose, free, expanded)
            }
            Term::Lam { body, .. } => {
                let body = self.terms.get(*body)?;
                key.uint(4).digest(&body.digest);
                (
                    body.loose.saturating_sub(1),
                    body.free,
                    body.expanded.saturating_add(1),
                )
            }
        };
        key.digest(&self.types.digest(ty)?);
        let entry = TermEntry {
            term: term.clone(),
            ty,
            digest: key.finish().digest(),
            loose,
            free,
            expanded,
        };
        let parts = match &term {
            Term::Const(_) | Term::Free(_) => 1,
            Term::Bound { .. } | Term::Lam { .. } => 2,
            Term::App { arguments, .. } => (arguments.len() as u64).saturating_add(1),
        };
        let id = self.terms.push(entry)?;
        self.bytes = self.bytes.saturating_add(Self::term_size(parts));
        if let Term::App { arguments, .. } = &term {
            let boxed = bytes_of::<[TermId; 2]>(arguments.len());
            self.boxed = self.boxed.saturating_add(boxed);
        }
        self.interned.insert(term, id);
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::{TermId, TermStore};
    use crate::error::TermError;
    use crate::types::{MAX_ORDER, TypeId};
    use entailkit_core::HandleError;

    /// A store with a sort `node`, its type and a relation `lt` over two
    /// nodes.
    fn ordered() -> (TermStore, TypeId, TermId) {
        let mut store = TermStore::new();
        let node = store.sort("node").expect("room for a sort");
        let node = store.base(node).expect("room for a type");
        let prop = store.prop().expect("room for a type");
        let unary = store.arrow(node, prop).expect("a first-order type");
        let binary = store.arrow(node, unary).expect("a first-order type");
        let lt = store.symbol("lt", binary).expect("a new symbol");
        let lt = store.constant(lt).expect("room for a term");
        (store, node, lt)
    }

    fn individual(store: &mut TermStore, name: &str, ty: TypeId) -> TermId {
        let symbol = store.symbol(name, ty).expect("a new symbol");
        store.constant(symbol).expect("room for a term")
    }

    /// INVARIANT: terms that differ only in the names of bound variables are
    /// one term, and a binder that reuses a name is a different binder. A
    /// store that identified variables by name would merge the last pair.
    #[test]
    fn alpha_variants_share_content_and_shadowing_stays_distinct() {
        let (mut store, node, lt) = ordered();
        let mut function = |outer: &str, inner: &str, pick_outer: bool| {
            let outer = store.variable(outer, node).expect("room for a variable");
            let inner = store.variable(inner, node).expect("room for a variable");
            let first = if pick_outer { outer } else { inner };
            let first = store.free(first).expect("room for a term");
            let second = store.free(inner).expect("room for a term");
            let body = store.apply(lt, &[first, second]).expect("well sorted");
            let body = store.lambda(inner, body).expect("a first-order function");
            store.lambda(outer, body).expect("a first-order function")
        };

        let named_xy = function("x", "y", true);
        let named_uv = function("u", "v", true);
        assert_eq!(named_xy, named_uv);

        let shadowed_uses_outer = function("x", "x", true);
        let shadowed_uses_inner = function("x", "x", false);
        assert_eq!(shadowed_uses_outer, named_xy);
        assert_ne!(shadowed_uses_inner, shadowed_uses_outer);
        assert_ne!(
            store.digest(shadowed_uses_inner).expect("closed"),
            store.digest(shadowed_uses_outer).expect("closed")
        );
    }

    /// BOUNDARY: an application is admitted exactly when each argument has
    /// the type of its position and the head accepts that many arguments.
    #[test]
    fn an_application_is_checked_against_the_type_of_its_head() {
        let (mut store, node, lt) = ordered();
        let weight = store.sort("weight").expect("room for a sort");
        let weight = store.base(weight).expect("room for a type");
        let a = individual(&mut store, "a", node);
        let b = individual(&mut store, "b", node);
        let heavy = individual(&mut store, "heavy", weight);

        let admitted = store.apply(lt, &[a, b]).expect("well sorted");
        let partial = store.apply(lt, &[a]).expect("well sorted");
        assert_eq!(store.apply(partial, &[b]), Ok(admitted));
        assert_ne!(store.apply(lt, &[b, a]), Ok(admitted));

        assert_eq!(
            store.apply(lt, &[a, heavy]),
            Err(TermError::IllSorted {
                position: 1,
                expected: node,
                found: weight
            })
        );
        assert_eq!(
            store.apply(lt, &[a, b, a]),
            Err(TermError::TooManyArguments {
                accepted: 2,
                given: 3
            })
        );

        let (mut other, _, foreign) = ordered();
        assert!(matches!(
            store.apply(foreign, &[a, b]),
            Err(TermError::Handle(HandleError::ForeignGeneration { .. }))
        ));
        assert!(other.apply(foreign, &[]).is_ok());
    }

    /// BOUNDARY: a type of order four is admitted and a type of order five
    /// is refused.
    #[test]
    fn a_type_above_fourth_order_is_refused() {
        let (mut store, node, _) = ordered();
        let prop = store.prop().expect("room for a type");
        let mut ty = node;
        for order in 2..=MAX_ORDER {
            ty = store.arrow(ty, prop).expect("within the admitted orders");
            assert_eq!(store.order(ty), Ok(order));
        }
        assert_eq!(
            store.arrow(ty, prop),
            Err(TermError::OrderExceeded {
                order: MAX_ORDER + 1,
                limit: MAX_ORDER
            })
        );
    }

    /// INVARIANT: binding over a term that already stands under a binder
    /// puts the new binder inside and keeps the earlier bound variable on
    /// its own binder. Without the shift both variables would get index
    /// zero.
    #[test]
    fn a_later_binder_nests_inside_an_earlier_one() {
        let (mut store, node, lt) = ordered();
        let x = store.variable("x", node).expect("room for a variable");
        let y = store.variable("y", node).expect("room for a variable");
        let free_x = store.free(x).expect("room for a term");
        let free_y = store.free(y).expect("room for a term");
        let atom = store.apply(lt, &[free_x, free_y]).expect("well sorted");

        let together = store.close(atom, &[y, x]).expect("distinct binders");
        let under_y = store.close(atom, &[y]).expect("one binder");
        assert_eq!(store.close(under_y, &[x]), Ok(together));
        assert_ne!(store.close(atom, &[x, y]), Ok(together));
        assert_eq!(
            store.close(atom, &[x, x]),
            Err(TermError::RepeatedBinder {
                variable: "x".into()
            })
        );
    }

    /// INVARIANT: content identity depends on names, types and structure.
    /// It does not depend on the order of declaration, and it is refused
    /// for a term whose meaning still depends on a free variable.
    #[test]
    fn content_identity_ignores_declaration_order() {
        let (mut first, first_node, first_lt) = ordered();
        let first_a = individual(&mut first, "a", first_node);
        let first_b = individual(&mut first, "b", first_node);
        let forward = first
            .apply(first_lt, &[first_a, first_b])
            .expect("well sorted");
        let backward = first
            .apply(first_lt, &[first_b, first_a])
            .expect("well sorted");

        let mut second = TermStore::new();
        let prop = second.prop().expect("room for a type");
        let other = second.sort("other").expect("room for a sort");
        let node = second.sort("node").expect("room for a sort");
        let node = second.base(node).expect("room for a type");
        let other = second.base(other).expect("room for a type");
        individual(&mut second, "unrelated", other);
        let b = individual(&mut second, "b", node);
        let a = individual(&mut second, "a", node);
        let unary = second.arrow(node, prop).expect("a first-order type");
        let binary = second.arrow(node, unary).expect("a first-order type");
        let lt = individual(&mut second, "lt", binary);
        let again = second.apply(lt, &[a, b]).expect("well sorted");

        assert_eq!(first.digest(forward), second.digest(again));
        assert_ne!(first.digest(forward), first.digest(backward));

        let x = first
            .variable("x", first_node)
            .expect("room for a variable");
        let x = first.free(x).expect("room for a term");
        let open = first.apply(first_lt, &[first_a, x]).expect("well sorted");
        assert_eq!(
            first.digest(open),
            Err(TermError::OpenTerm {
                variable: "x".into()
            })
        );
    }

    /// INVARIANT: a name has one type in a store.
    #[test]
    fn a_symbol_keeps_the_type_it_was_declared_with() {
        let (mut store, node, _) = ordered();
        let prop = store.prop().expect("room for a type");
        let first = store.symbol("a", node).expect("a new symbol");
        assert_eq!(store.symbol("a", node), Ok(first));
        assert_eq!(
            store.symbol("a", prop),
            Err(TermError::ConflictingSymbol { name: "a".into() })
        );
    }
}
