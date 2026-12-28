// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The native source of a theory.

use alloc::boxed::Box;

use entailkit_core::{Arena, Generation, Handle, HandleError, SourceRef};

/// A base sort as the caller named it.
#[derive(Debug)]
pub struct SortDecl {
    pub(crate) name: Box<str>,
}

/// A type as the caller stated it.
#[derive(Debug)]
pub enum TypeDecl {
    /// The type of propositions.
    Prop,
    /// The type of the members of a sort.
    Base(SortRef),
    /// The type of functions from `argument` to `result`.
    Arrow {
        /// The type of the argument.
        argument: TypeRef,
        /// The type of the result.
        result: TypeRef,
    },
}

/// A symbol as the caller declared it.
#[derive(Debug)]
pub struct SymbolDecl {
    pub(crate) name: Box<str>,
    pub(crate) ty: TypeRef,
}

/// A variable as the caller declared it.
#[derive(Debug)]
pub struct VariableDecl {
    pub(crate) name: Box<str>,
    pub(crate) ty: TypeRef,
}

/// A term as the caller stated it.
#[derive(Debug)]
pub enum TermDecl {
    /// A declared symbol.
    Symbol(SymbolRef),
    /// A declared variable.
    Variable(VariableRef),
    /// A head applied to arguments in order.
    Apply {
        /// The applied term.
        head: TermRef,
        /// The arguments, first to last.
        arguments: Box<[TermRef]>,
    },
    /// A function that binds one variable over a body.
    Lambda {
        /// The bound variable.
        variable: VariableRef,
        /// The body.
        body: TermRef,
    },
}

/// A scope as the caller named it.
#[derive(Debug)]
pub struct ScopeDecl {
    pub(crate) name: Box<str>,
}

/// A rule as the caller stated it.
#[derive(Debug)]
pub(crate) struct RuleDecl {
    pub(crate) variables: Box<[VariableRef]>,
    pub(crate) existentials: Box<[VariableRef]>,
    pub(crate) body: Box<[Premise]>,
    /// The disjuncts of the head, each a conjunction.
    pub(crate) head: Box<[Box<[Literal]>]>,
}

/// A claim as the caller stated it.
#[derive(Debug)]
pub(crate) struct ClaimDecl {
    pub(crate) content: Literal,
    pub(crate) scope: ScopeRef,
    pub(crate) force: Force,
    pub(crate) source: SourceRef,
}

/// A query as the caller stated it.
#[derive(Debug)]
pub struct QueryDecl {
    pub(crate) goal: TermRef,
}

/// The handle of a sort in a draft.
pub type SortRef = Handle<SortDecl>;
/// The handle of a type in a draft.
pub type TypeRef = Handle<TypeDecl>;
/// The handle of a symbol in a draft.
pub type SymbolRef = Handle<SymbolDecl>;
/// The handle of a variable in a draft.
pub type VariableRef = Handle<VariableDecl>;
/// The handle of a term in a draft.
pub type TermRef = Handle<TermDecl>;
/// The handle of a scope in a draft.
pub type ScopeRef = Handle<ScopeDecl>;
/// The handle of a query in a draft.
pub type QueryRef = Handle<QueryDecl>;

/// Whether a literal supports or opposes its atom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sign {
    /// The literal supports the atom.
    Positive,
    /// The literal opposes the atom.
    Negative,
}

/// An atom with its sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Literal {
    /// Whether the literal supports or opposes the atom.
    pub sign: Sign,
    /// The atom.
    pub atom: TermRef,
}

impl Literal {
    /// The literal that supports an atom.
    #[must_use]
    pub const fn positive(atom: TermRef) -> Self {
        Self {
            sign: Sign::Positive,
            atom,
        }
    }

    /// The literal that opposes an atom.
    #[must_use]
    pub const fn negative(atom: TermRef) -> Self {
        Self {
            sign: Sign::Negative,
            atom,
        }
    }
}

/// A condition of the body of a clause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Premise {
    /// The literal holds.
    Literal(Literal),
    /// The literal is not derivable: negation as failure. No registered
    /// evaluator covers it, and admission refuses the clause.
    NegationAsFailure(Literal),
}

/// The force of a claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Force {
    /// The source asserts the content.
    Asserted,
    /// The source mentions the content and does not assert it.
    Quoted,
}

/// A theory as a caller states it, before any check.
///
/// Every method records a declaration and returns its handle. Nothing is
/// checked until [`compile`](crate::compile). A handle is meaningful only
/// in the draft that issued it.
///
/// # Errors
///
/// Every method returns [`HandleError::Full`] when the draft holds as many
/// declarations of that kind as a handle can name.
#[derive(Debug, Default)]
pub struct TheoryDraft {
    pub(crate) sorts: Arena<SortDecl>,
    pub(crate) types: Arena<TypeDecl>,
    pub(crate) symbols: Arena<SymbolDecl>,
    pub(crate) variables: Arena<VariableDecl>,
    pub(crate) terms: Arena<TermDecl>,
    pub(crate) scopes: Arena<ScopeDecl>,
    pub(crate) rules: Arena<RuleDecl>,
    pub(crate) forbidden: Arena<SymbolRef>,
    pub(crate) claims: Arena<ClaimDecl>,
    pub(crate) queries: Arena<QueryDecl>,
}

#[expect(
    clippy::missing_errors_doc,
    reason = "the type documents the one error every method returns"
)]
impl TheoryDraft {
    /// Creates an empty draft.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Declares a base sort. Two declarations with one name are one sort.
    pub fn sort(&mut self, name: &str) -> Result<SortRef, HandleError> {
        self.sorts.push(SortDecl { name: name.into() })
    }

    /// States the type of propositions.
    pub fn prop(&mut self) -> Result<TypeRef, HandleError> {
        self.types.push(TypeDecl::Prop)
    }

    /// States the type of the members of a sort.
    pub fn base(&mut self, sort: SortRef) -> Result<TypeRef, HandleError> {
        self.types.push(TypeDecl::Base(sort))
    }

    /// States the type of functions from `argument` to `result`.
    pub fn arrow(&mut self, argument: TypeRef, result: TypeRef) -> Result<TypeRef, HandleError> {
        self.types.push(TypeDecl::Arrow { argument, result })
    }

    /// Declares a symbol with its type.
    pub fn symbol(&mut self, name: &str, ty: TypeRef) -> Result<SymbolRef, HandleError> {
        self.symbols.push(SymbolDecl {
            name: name.into(),
            ty,
        })
    }

    /// Declares a variable with its type. Two declarations with one name
    /// are two variables.
    pub fn variable(&mut self, name: &str, ty: TypeRef) -> Result<VariableRef, HandleError> {
        self.variables.push(VariableDecl {
            name: name.into(),
            ty,
        })
    }

    /// States the term that is a symbol.
    pub fn constant(&mut self, symbol: SymbolRef) -> Result<TermRef, HandleError> {
        self.terms.push(TermDecl::Symbol(symbol))
    }

    /// States the term that is a variable.
    pub fn reference(&mut self, variable: VariableRef) -> Result<TermRef, HandleError> {
        self.terms.push(TermDecl::Variable(variable))
    }

    /// States a head applied to arguments in order.
    pub fn apply(&mut self, head: TermRef, arguments: &[TermRef]) -> Result<TermRef, HandleError> {
        self.terms.push(TermDecl::Apply {
            head,
            arguments: arguments.into(),
        })
    }

    /// States the function that binds a variable over a body.
    pub fn lambda(&mut self, variable: VariableRef, body: TermRef) -> Result<TermRef, HandleError> {
        self.terms.push(TermDecl::Lambda { variable, body })
    }

    /// Declares a scope. Two declarations with one name are one scope.
    pub fn scope(&mut self, name: &str) -> Result<ScopeRef, HandleError> {
        self.scopes.push(ScopeDecl { name: name.into() })
    }

    /// States a rule: for all values of the variables, the head holds when
    /// every body literal holds.
    pub fn rule(
        &mut self,
        variables: &[VariableRef],
        body: &[Literal],
        head: Literal,
    ) -> Result<(), HandleError> {
        self.rules
            .push(RuleDecl {
                variables: variables.into(),
                existentials: Box::default(),
                body: body.iter().copied().map(Premise::Literal).collect(),
                head: Box::new([Box::new([head])]),
            })
            .map(|_| ())
    }

    /// States a clause: for all values of the universal variables, when
    /// every premise of the body holds, there are values of the existential
    /// variables under which one disjunct of the head holds. A disjunct is
    /// the conjunction of its literals.
    ///
    /// Admission accepts one disjunct of at least one literal. It refuses a
    /// head of no atom, a head of several disjuncts and a body with
    /// negation as failure. A conjunction with no existential variable
    /// states one rule for each of its literals.
    pub fn clause(
        &mut self,
        universals: &[VariableRef],
        existentials: &[VariableRef],
        body: &[Premise],
        disjuncts: &[&[Literal]],
    ) -> Result<(), HandleError> {
        self.rules
            .push(RuleDecl {
                variables: universals.into(),
                existentials: existentials.into(),
                body: body.into(),
                head: disjuncts.iter().map(|&all| all.into()).collect(),
            })
            .map(|_| ())
    }

    /// Declares that no rule derives a literal of a relation, of either
    /// sign. A claim about the relation is still admitted.
    pub fn never_derive(&mut self, relation: SymbolRef) -> Result<(), HandleError> {
        self.forbidden.push(relation).map(|_| ())
    }

    /// States a claim: a source asserts or quotes content in a scope.
    pub fn claim(
        &mut self,
        content: Literal,
        scope: ScopeRef,
        force: Force,
        source: SourceRef,
    ) -> Result<(), HandleError> {
        self.claims
            .push(ClaimDecl {
                content,
                scope,
                force,
                source,
            })
            .map(|_| ())
    }

    /// States a query: whether an atom is supported or opposed.
    pub fn query(&mut self, goal: TermRef) -> Result<QueryRef, HandleError> {
        self.queries.push(QueryDecl { goal })
    }

    /// The generation of the query handles this draft issues.
    pub(crate) const fn query_generation(&self) -> Generation {
        self.queries.generation()
    }
}
