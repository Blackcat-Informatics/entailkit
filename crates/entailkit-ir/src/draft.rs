// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The native source of a theory.

use alloc::boxed::Box;

use entailkit_core::{Account, Arena, Generation, Handle, HandleError, SourceRef, bytes_of};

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
    /// The symbols declared to build a triple term.
    #[cfg(feature = "construction-exercise")]
    pub(crate) constructors: Arena<SymbolRef>,
    /// Constants, each with the triple term it names.
    #[cfg(feature = "construction-exercise")]
    pub(crate) structures: Arena<(TermRef, TermRef)>,
    pub(crate) claims: Arena<ClaimDecl>,
    pub(crate) queries: Arena<QueryDecl>,
    /// The bytes that the declarations box.
    boxed: u64,
}

/// A list of declarations of a draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The sorts.
    Sort,
    /// The types.
    Type,
    /// The symbols.
    Symbol,
    /// The variables.
    Variable,
    /// The terms.
    Term,
    /// The scopes.
    Scope,
    /// The rules.
    Rule,
    /// The relations that are never derived.
    Forbidden,
    /// The constructors.
    #[cfg(feature = "construction-exercise")]
    Constructor,
    /// The claims.
    Claim,
    /// The queries.
    Query,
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

    /// The bytes the draft requests besides itself.
    #[must_use]
    pub const fn memory(&self) -> u64 {
        let lists = [
            self.sorts.memory(),
            self.types.memory(),
            self.symbols.memory(),
            self.variables.memory(),
            self.terms.memory(),
            self.scopes.memory(),
            self.rules.memory(),
            self.forbidden.memory(),
            #[cfg(feature = "construction-exercise")]
            self.constructors.memory(),
            #[cfg(feature = "construction-exercise")]
            self.structures.memory(),
            self.claims.memory(),
            self.queries.memory(),
        ];
        let (mut sum, mut rest) = (self.boxed, lists.as_slice());
        while let [list, others @ ..] = rest {
            sum = sum.saturating_add(*list);
            rest = others;
        }
        sum
    }

    /// Makes room for one more declaration in a list, so stating it requests
    /// only what the declaration boxes: its name, or the entries it lists.
    ///
    /// # Errors
    ///
    /// Returns the stop of the account. The draft is then as it was.
    pub fn room<A: Account + ?Sized>(
        &mut self,
        part: Part,
        account: &mut A,
    ) -> Result<(), A::Stop> {
        match part {
            Part::Sort => self.sorts.grow(1, account),
            Part::Type => self.types.grow(1, account),
            Part::Symbol => self.symbols.grow(1, account),
            Part::Variable => self.variables.grow(1, account),
            Part::Term => self.terms.grow(1, account),
            Part::Scope => self.scopes.grow(1, account),
            Part::Rule => self.rules.grow(1, account),
            Part::Forbidden => self.forbidden.grow(1, account),
            #[cfg(feature = "construction-exercise")]
            Part::Constructor => self.constructors.grow(1, account),
            Part::Claim => self.claims.grow(1, account),
            Part::Query => self.queries.grow(1, account),
        }
    }

    const fn boxes(&mut self, bytes: u64) {
        self.boxed = self.boxed.saturating_add(bytes);
    }

    /// Declares a base sort. Two declarations with one name are one sort.
    pub fn sort(&mut self, name: &str) -> Result<SortRef, HandleError> {
        self.boxes(name.len() as u64);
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
        self.boxes(name.len() as u64);
        self.symbols.push(SymbolDecl {
            name: name.into(),
            ty,
        })
    }

    /// Declares a variable with its type. Two declarations with one name
    /// are two variables.
    pub fn variable(&mut self, name: &str, ty: TypeRef) -> Result<VariableRef, HandleError> {
        self.boxes(name.len() as u64);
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
        self.boxes(bytes_of::<TermRef>(arguments.len()));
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
        self.boxes(name.len() as u64);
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
        self.boxes(
            bytes_of::<VariableRef>(variables.len())
                + bytes_of::<Premise>(body.len())
                + bytes_of::<(Box<[Literal]>, Literal)>(1),
        );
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
        let atoms = disjuncts.iter().map(|all| bytes_of::<Literal>(all.len()));
        self.boxes(
            bytes_of::<VariableRef>(universals.len() + existentials.len())
                + bytes_of::<Premise>(body.len())
                + bytes_of::<Box<[Literal]>>(disjuncts.len())
                + atoms.sum::<u64>(),
        );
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

    /// Declares the symbol that builds a triple term from its subject, its
    /// predicate and its object.
    ///
    /// The head of a rule can then apply the symbol, as an argument of its
    /// atom, to constants, variables of the body and existential variables of
    /// the rule. Admission refuses every other use, also one inside another term,
    /// and a construction in a rule whose conclusions reach its own body. A
    /// [`names`](Self::names) declaration must name an item, a constant of the
    /// type that the symbol results in, and any other name is refused with
    /// [`ConstructionFault::Name`](crate::ConstructionFault::Name). A theory
    /// has one such symbol.
    ///
    /// Only a build with the `construction-exercise` feature has this method.
    /// No logic of the logic catalog admits a construction.
    #[cfg(feature = "construction-exercise")]
    pub fn constructor(&mut self, symbol: SymbolRef) -> Result<(), HandleError> {
        self.constructors.push(symbol).map(|_| ())
    }

    /// States that a constant names a triple term: the constructor applied
    /// to three constants. A rule that builds the triple term then concludes
    /// the constant.
    ///
    /// The constant is an item: its type is the one that the constructor
    /// results in. Admission refuses any other, and the constructor itself,
    /// with [`ConstructionFault::Name`](crate::ConstructionFault::Name).
    ///
    /// A constant names one triple term, and a triple term has one name. A
    /// constant that names one is declared before it is a part of another.
    /// Only a build with the `construction-exercise` feature has this method.
    #[cfg(feature = "construction-exercise")]
    pub fn names(&mut self, constant: TermRef, term: TermRef) -> Result<(), HandleError> {
        self.structures.push((constant, term)).map(|_| ())
    }

    /// States a claim: a source asserts or quotes content in a scope.
    pub fn claim(
        &mut self,
        content: Literal,
        scope: ScopeRef,
        force: Force,
        source: SourceRef,
    ) -> Result<(), HandleError> {
        self.boxes(source.as_str().len() as u64);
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
