// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Admission of a draft.
//!
//! A draft arena is append-only, so a declaration only refers to earlier
//! declarations of its own arena. Each arena is lowered in order with a memo
//! and nothing recurses over the depth of a term or a type.
//!
//! Admission is bounded before it works. The size of the draft is counted
//! first, in declarations, list entries and name bytes, so every pass over
//! the draft is bounded by the source ceiling. Only the terms that a rule, a
//! claim or a query reaches are lowered. Each store operation, each walk
//! along a chain of faulty parts or along a type, and each diagnostic
//! reserves its steps first, and a diagnostic copies a name the store holds
//! only after its steps are reserved. Nothing more is lowered or reported
//! once the step ceiling is passed. The occurrences of an atom are counted
//! from the size the store already holds before any is recorded.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_contract::{Contract, Negation, ResourceEnvelope};
use entailkit_core::{
    Account, Arena, Bound, Diagnostic, Digest, Domain, HandleError, KeyWriter, Kind, Quantity,
    Scratch, Segment, SourcePath, bytes_of, gather_bytes, grow, key_bytes, lists_bytes, map_bytes,
};
use entailkit_terms::{
    Addition, SortId, SymbolId, Term, TermError, TermId, TermStore, Type, TypeId, VariableId,
};

use crate::draft::{
    Force, Literal, Premise, RuleDecl, Sign, TermDecl, TermRef, TheoryDraft, TypeDecl, TypeRef,
    VariableRef,
};
use crate::error::{ConstructionFault, Fragment, TheoryError, Unprepared};
use crate::theory::{
    Claim, NamedStructure, Occurrence, OccurrenceId, Port, PreparedTheory, Query, Rule, Scope,
    ScopeId, SignedAtom, Site, constructed, operand,
};

/// The layout version of claim and theory keys and of the key of a rule
/// with no existential variable.
const VERSION: u8 = 1;

/// The layout version of the key of a rule with an existential variable,
/// which also states the number of those variables and of head atoms.
const EXISTENTIAL_VERSION: u8 = 2;

/// The diagnostics of a rejected draft.
type Diagnostics = Vec<Diagnostic<TheoryError>>;

/// The part of a draft term a fault lies in.
#[derive(Debug, Clone, Copy)]
enum Step {
    Whole,
    Head,
    Argument(u32),
    Variable,
    Body,
}

impl Step {
    fn extend<A: Account + ?Sized>(
        self,
        mut path: SourcePath,
        account: &mut A,
    ) -> Result<SourcePath, A::Stop> {
        let more = match self {
            Self::Whole => 0,
            Self::Argument(_) => 2,
            Self::Head | Self::Variable | Self::Body => 1,
        };
        path.grow(more, account)?;
        Ok(match self {
            Self::Whole => path,
            Self::Head => path.field("head"),
            Self::Argument(position) => path.field("arguments").index(position),
            Self::Variable => path.field("variable"),
            Self::Body => path.field("body"),
        })
    }
}

/// Why a draft term has no content.
#[derive(Debug, Clone)]
enum Fault {
    /// The term is at fault, as a whole or at one part.
    Here(Step, TheoryError),
    /// An earlier draft term that is a part of this one has no content.
    Part(Step, u32),
    /// The term names a declaration that was reported at its own path.
    Reported,
}

/// Checks a draft and returns the theory it states.
///
/// Admission counts the size of the draft against `ceilings.source_units`
/// before it reads a declaration. A source unit is one declaration, one
/// entry of a list that a declaration holds (an argument of an application,
/// a variable or a body literal of a rule, or a head literal or disjunct
/// after the first) or one byte of a name or a source reference.
///
/// A clause whose head is a conjunction with no existential variable is
/// admitted as one rule for each atom of the head, each with the whole body
/// and variable list, at the cost of the same rules stated one by one. A
/// clause with an existential variable stays one rule. A head of no atom, a
/// disjunctive head, negation as failure, a head variable that the body does
/// not use and that is not existential, an existential variable that the
/// body uses or the head does not, and a head of a relation that is declared
/// never derived are each refused by their own [`TheoryError`].
///
/// A constructor builds a triple term in the head of a rule with no
/// existential variable, from constants and variables of the body. Any other
/// use of it, and a rule with a construction whose conclusions reach its own
/// body, is refused with [`TheoryError::Construction`]. Each value a chase
/// builds is then made of values that the rule did not contribute to, so a
/// construction adds finitely many values to a chase that ends without it.
///
/// It then lowers the signature and the terms that a rule, a claim or a
/// query reaches, and closes each rule over its variables. Each of those
/// operations reserves its steps against `ceilings.steps` first: a symbol
/// or a variable takes one step, an application one more for each argument
/// of the resulting term, a binder one more for each node of its body, and
/// a literal one more for each variable of its rule and each node of its
/// atom. A diagnostic takes one step, one more for each byte of a name it
/// carries, one for each part between a declaration and the faulty term it
/// names, and one for each place of a relation whose arity it reports. Once
/// the step ceiling is passed nothing more is lowered or reported, and the
/// ceiling is the last diagnostic. The term occurrences of the rules, claims
/// and queries are counted against `ceilings.expanded_occurrences` before
/// any is recorded.
///
/// `account` holds the size of every name, type and term before the store
/// takes it in, as [`Quantity::TermBytes`]. The steps are counted against
/// `ceilings.steps` alone and are not spent on the account.
///
/// A type that no symbol or variable uses and a term that no rule, claim or
/// query reaches are counted as declarations, are not checked and are not
/// part of the theory.
///
/// # Errors
///
/// Returns [`Unprepared::Stopped`] when the account refuses, and
/// [`Unprepared::Faults`] with the diagnostics of the draft, each with the
/// path of the part at fault: a handle of another draft, an ill-sorted
/// argument, a wrong arity, a free or repeated variable, a type above the
/// highest order, a symbol declared with two types, a literal the contract
/// does not admit, or a ceiling that was reached. One fault can hide another: a draft above the
/// source ceiling is not read, and an application reports the first of its
/// arguments at fault.
pub fn compile<A: Account + ?Sized>(
    draft: &TheoryDraft,
    contract: &Contract,
    ceilings: &ResourceEnvelope,
    account: &mut A,
) -> Result<PreparedTheory, Unprepared<A::Stop>> {
    let source_units = source_units(draft);
    if source_units > ceilings.source_units {
        let fault = ceiling("source_units", ceilings.source_units, source_units);
        return Err(Unprepared::Faults(alloc::vec![fault]));
    }
    let whole = |error| Unprepared::Faults(alloc::vec![diagnostic(SourcePath::root(), error)]);
    let mut compiler = Compiler::open(draft, contract, ceilings, account)?;
    compiler.lower_signature();
    compiler.stand()?;
    compiler.lower_constructor();
    compiler.lower_terms();
    compiler.stand()?;
    let structures = compiler.lower_structures();
    compiler.stand()?;
    let scopes = compiler.lower_scopes();
    compiler.stand()?;
    let rules = compiler.lower_rules();
    compiler.stand()?;
    compiler.check_recursion(&rules);
    compiler.stand()?;
    let claims = compiler.lower_claims(&scopes);
    compiler.stand()?;
    let queries = compiler.lower_queries();
    compiler.stand()?;
    compiler.check_whole()?;
    if !compiler.diagnostics.is_empty() {
        let boxed = bytes_of::<NamedStructure>(structures.capacity());
        drop(structures);
        compiler.account.release(Quantity::Memory, boxed);
        return Err(compiler.reject(scopes, rules, claims, queries));
    }
    let boxed = compiler.boxed;
    compiler.naming(
        scopes.table.len(),
        rules.len(),
        claims.len(),
        structures.len(),
    );
    compiler.stand()?;
    let Scopes {
        table: scopes,
        names: scope_names,
        ..
    } = scopes;
    let snapshot = compiler.snapshot(&scopes, &rules, &claims, &structures);
    let snapshot = snapshot.map_err(whole)?;
    let program = compiler.program(&rules).map_err(whole)?;
    let existential = (0_u32..)
        .zip(&rules)
        .find_map(|(position, rule)| rule.definite_head().is_none().then_some(position));
    compiler.memory.end(compiler.account);
    Ok(PreparedTheory {
        existential,
        boxed,
        terms: compiler.store,
        scopes,
        scope_names,
        rules,
        constructor: compiler.constructor,
        structures,
        claims,
        queries,
        query_generation: draft.query_generation(),
        occurrences: compiler.occurrences,
        snapshot,
        program,
        contract: contract.identity(),
        source_units,
        expanded_occurrences: compiler.expanded,
    })
}

/// The most bytes a declaration with a name adds to a store.
/// A store with the type of propositions, once the working lists of the
/// admission are held.
fn opened<A: Account + ?Sized>(
    draft: &TheoryDraft,
    account: &mut A,
) -> Result<(TermStore, TypeId, Scratch), Unprepared<A::Stop>> {
    let (mut store, mut memory) = (TermStore::new(), Scratch::default());
    let room = store.room(Addition::Type);
    account
        .hold(Quantity::TermBytes, TermStore::term_size(0))
        .and_then(|()| memory.hold(working(draft), account))
        .and_then(|()| account.hold(Quantity::Memory, room))
        .map_err(Unprepared::Stopped)?;
    let prop = store.prop().map_err(|error| {
        let fault = diagnostic(SourcePath::root(), error.into());
        Unprepared::Faults(alloc::vec![fault])
    })?;
    account.release(Quantity::Memory, room.saturating_sub(store.memory()));
    Ok((store, prop, memory))
}

/// The bytes of the lists that an admission of a draft works on, each as
/// long as the draft states: a result for each declaration, whether each
/// term is reached, and the relations that are never derived.
fn working(draft: &TheoryDraft) -> u64 {
    [
        bytes_of::<Result<SortId, TheoryError>>(draft.sorts.len()),
        bytes_of::<Result<TypeId, TheoryError>>(draft.types.len()),
        bytes_of::<Option<SymbolId>>(draft.symbols.len()),
        bytes_of::<Option<VariableId>>(draft.variables.len()),
        bytes_of::<Option<Result<TermId, Fault>>>(draft.terms.len()),
        bytes_of::<(&TermDecl, bool)>(draft.terms.len()),
        map_bytes::<SymbolId>(draft.forbidden.len()),
        // A declaration, its literal and the diagnostic being made each
        // use at most four segments. Include the old allocation during a
        // move. A retained path is charged separately by describe.
        bytes_of::<Segment>(4 * 4),
    ]
    .into_iter()
    .fold(0, u64::saturating_add)
}

/// The most bytes that the lowering of a clause requests: the lists of its
/// rules, and the lists and the sets it works on. The terms of its literals
/// have some nodes together.
fn clause_size(decl: &RuleDecl, nodes: u64) -> u64 {
    let nodes = usize::try_from(nodes).unwrap_or(usize::MAX);
    let variables = decl.variables.len().saturating_add(decl.existentials.len());
    let atoms = decl.head.iter().map(|all| all.len());
    let head = atoms.fold(0, usize::saturating_add);
    let rules = if decl.existentials.is_empty() {
        head
    } else {
        1
    };
    let literals = decl.body.len().saturating_add(head);
    let kept = bytes_of::<TypeId>(variables)
        .saturating_add(bytes_of::<SignedAtom>(decl.body.len()))
        .saturating_mul(rules as u64)
        .saturating_add(bytes_of::<SignedAtom>(head));
    let digests = variables.saturating_add(literals).saturating_add(4);
    let named = bytes_of::<[u64; 5]>(digests);
    [
        kept,
        // A list becomes a box in a second place.
        kept,
        bytes_of::<VariableId>(variables),
        map_bytes::<VariableId>(variables).saturating_mul(4),
        bytes_of::<Literal>(decl.body.len()),
        bytes_of::<Option<SignedAtom>>(literals),
        lists_bytes::<SignedAtom>(2, literals),
        lists_bytes::<TermId>(2, literals),
        map_bytes::<TermId>(nodes),
        lists_bytes::<TermId>(1, nodes),
        key_bytes(named),
    ]
    .into_iter()
    .fold(0, u64::saturating_add)
}

const fn named(name: &str) -> u64 {
    TermStore::term_size(1).saturating_add(name.len() as u64)
}

/// The diagnostic of one cause at one path.
fn diagnostic(path: SourcePath, error: TheoryError) -> Diagnostic<TheoryError> {
    let (kind, bound) = (error.kind(), error.bound());
    let diagnostic = Diagnostic::new(kind, path, error);
    match bound {
        Some(bound) => diagnostic.with_bound(bound),
        None => diagnostic,
    }
}

/// The diagnostic of a ceiling that was reached.
fn ceiling(name: &'static str, limit: u64, observed: u64) -> Diagnostic<TheoryError> {
    Diagnostic::new(
        Kind::LimitExceeded,
        SourcePath::root(),
        TheoryError::CeilingReached,
    )
    .with_bound(Bound {
        name,
        limit,
        observed,
    })
}

/// The size of a draft in source units: one for each declaration, one for
/// each entry of a list that a declaration holds and one for each byte of a
/// name or a source reference.
///
/// The draft holds each of these in memory, so the count reads no more than
/// the caller already built and allocates nothing.
fn source_units(draft: &TheoryDraft) -> u64 {
    let declared = [
        draft.sorts.len(),
        draft.types.len(),
        draft.symbols.len(),
        draft.variables.len(),
        draft.terms.len(),
        draft.scopes.len(),
        draft.rules.len(),
        draft.forbidden.len(),
        draft.constructors.len(),
        draft.structures.len(),
        draft.claims.len(),
        draft.queries.len(),
    ];
    let sorts = draft.sorts.iter().map(|(_, sort)| sort.name.len());
    let symbols = draft.symbols.iter().map(|(_, symbol)| symbol.name.len());
    let variables = draft.variables.iter();
    let variables = variables.map(|(_, variable)| variable.name.len());
    let scopes = draft.scopes.iter().map(|(_, scope)| scope.name.len());
    let terms = draft.terms.iter().map(|(_, term)| match term {
        TermDecl::Apply { arguments, .. } => arguments.len(),
        TermDecl::Symbol(_) | TermDecl::Variable(_) | TermDecl::Lambda { .. } => 0,
    });
    let rules = draft.rules.iter();
    let rules = rules.map(|(_, rule)| {
        let atoms = rule.head.iter().map(|all| all.len());
        let head = atoms.fold(rule.head.len(), usize::saturating_add);
        // A head of one atom is part of the declaration of its rule.
        let lists = [
            rule.variables.len(),
            rule.existentials.len(),
            rule.body.len(),
        ];
        lists
            .into_iter()
            .fold(head.saturating_sub(2), usize::saturating_add)
    });
    let claims = draft.claims.iter();
    let claims = claims.map(|(_, claim)| claim.source.as_str().len());
    let held = sorts
        .chain(symbols)
        .chain(variables)
        .chain(scopes)
        .chain(terms)
        .chain(rules)
        .chain(claims);
    declared
        .into_iter()
        .chain(held)
        .fold(0_u64, |total, units| total.saturating_add(units as u64))
}

/// The steps a diagnostic takes: one, and one more for each byte of a name
/// it carries.
fn weight(error: &TheoryError) -> u64 {
    let name = match error {
        TheoryError::ConflictingSymbol { name }
        | TheoryError::FreeVariable { name }
        | TheoryError::RepeatedVariable { name }
        | TheoryError::UnboundHeadVariable { name }
        | TheoryError::ExistentialInBody { name }
        | TheoryError::ExistentialNotInHead { name }
        | TheoryError::ForbiddenHead { relation: name }
        | TheoryError::Construction {
            constructor: name, ..
        } => name.len(),
        _ => 0,
    };
    (name as u64).saturating_add(1)
}

/// The path of the head atom at a place. A head of one atom is the head.
fn head_path(rule: &SourcePath, head: &[Literal], place: u32) -> SourcePath {
    let path = rule.clone().field("head");
    if head.len() == 1 {
        path
    } else {
        path.index(place)
    }
}

/// The memo entry at a draft index.
fn slot<T>(memo: &[T], index: u32) -> Option<&T> {
    memo.get(usize::try_from(index).ok()?)
}

/// Marks the draft terms that a rule, a claim, a query or the name of a
/// triple term reaches.
///
/// A draft term only refers to earlier terms, so one pass from the last
/// term to the first marks every part of a marked term.
fn reached(draft: &TheoryDraft) -> Vec<bool> {
    let terms: Vec<&TermDecl> = draft.terms.iter().map(|(_, term)| term).collect();
    let mut reached = alloc::vec![false; terms.len()];
    let mark = |reached: &mut [bool], reference: TermRef| {
        let entry = usize::try_from(reference.index()).ok();
        if let Some(entry) = entry.and_then(|index| reached.get_mut(index)) {
            *entry = true;
        }
    };
    for (_, rule) in draft.rules.iter() {
        let body = rule.body.iter().map(|premise| match premise {
            Premise::Literal(literal) | Premise::NegationAsFailure(literal) => literal,
        });
        for literal in body.chain(rule.head.iter().flatten()) {
            mark(&mut reached, literal.atom);
        }
    }
    for (_, claim) in draft.claims.iter() {
        mark(&mut reached, claim.content.atom);
    }
    for (_, query) in draft.queries.iter() {
        mark(&mut reached, query.goal);
    }
    for (_, structure) in draft.structures.iter() {
        mark(&mut reached, structure.constant);
        mark(&mut reached, structure.term);
    }
    for (index, term) in terms.iter().enumerate().rev() {
        if !reached.get(index).copied().unwrap_or(false) {
            continue;
        }
        match term {
            TermDecl::Symbol(_) | TermDecl::Variable(_) => {}
            TermDecl::Apply { head, arguments } => {
                mark(&mut reached, *head);
                for argument in arguments {
                    mark(&mut reached, *argument);
                }
            }
            TermDecl::Lambda { body, .. } => mark(&mut reached, *body),
        }
    }
    reached
}

/// The cause for a draft index with no memo entry.
fn missing(index: u32, length: usize) -> TheoryError {
    TheoryError::Handle(HandleError::OutOfRange {
        index,
        length: u32::try_from(length).unwrap_or(u32::MAX),
    })
}

/// Records every use of a term below one atom, whole atom first, then each
/// part in port order.
fn materialize(
    store: &TermStore,
    table: &mut Arena<Occurrence>,
    root: TermId,
    site: Site,
) -> Result<OccurrenceId, TheoryError> {
    let whole = table.push(Occurrence {
        content: root,
        parent: None,
        port: Port::Root,
        site,
    })?;
    let mut stack = alloc::vec![(root, whole)];
    while let Some((term, occurrence)) = stack.pop() {
        let parent = Some(occurrence);
        let first = stack.len();
        match store.term(term)? {
            Term::App { head, arguments } => {
                let part = Occurrence {
                    content: *head,
                    parent,
                    port: Port::Head,
                    site,
                };
                stack.push((*head, table.push(part)?));
                for (position, argument) in (0_u32..).zip(arguments) {
                    let part = Occurrence {
                        content: *argument,
                        parent,
                        port: Port::Argument(position),
                        site,
                    };
                    stack.push((*argument, table.push(part)?));
                }
            }
            Term::Lam { body, .. } => {
                let part = Occurrence {
                    content: *body,
                    parent,
                    port: Port::Body,
                    site,
                };
                stack.push((*body, table.push(part)?));
            }
            Term::Const(_) | Term::Free(_) | Term::Bound { .. } => {}
        }
        if let Some(parts) = stack.get_mut(first..) {
            parts.reverse();
        }
    }
    Ok(whole)
}

/// The scopes of a draft after declarations with one name are merged.
struct Scopes {
    /// The distinct scopes.
    table: Arena<Scope>,
    /// The scope each name denotes.
    names: BTreeMap<Box<str>, ScopeId>,
    /// The scope of each declaration, in draft order.
    ids: Vec<Option<ScopeId>>,
}

/// The state of one admission.
struct Compiler<'draft, 'a, A: Account + ?Sized> {
    account: &'a mut A,
    /// The first refusal of the account. Nothing is lowered after it.
    stopped: Option<A::Stop>,
    /// The memory that the admission gives back when it ends.
    memory: Scratch,
    /// The bytes that the scopes, the rules and the claims box.
    boxed: u64,
    draft: &'draft TheoryDraft,
    explicit_negation: bool,
    ceilings: ResourceEnvelope,
    store: TermStore,
    prop: TypeId,
    sorts: Vec<Result<SortId, TheoryError>>,
    types: Vec<Result<TypeId, TheoryError>>,
    symbols: Vec<Option<SymbolId>>,
    variables: Vec<Option<VariableId>>,
    /// The content of each draft term a declaration reaches, and `None`
    /// for a term nothing reaches.
    terms: Vec<Option<Result<TermId, Fault>>>,
    /// The relations that no rule may derive.
    forbidden: BTreeSet<SymbolId>,
    /// The symbol that builds a triple term.
    constructor: Option<SymbolId>,
    /// The rules that build one, each by the position of its clause in the
    /// draft and its own.
    constructions: Vec<(u32, usize)>,
    occurrences: Arena<Occurrence>,
    /// The occurrences counted against the ceiling.
    expanded: u64,
    /// The steps reserved against the ceiling.
    steps: u64,
    diagnostics: Diagnostics,
}

/// What is held for what the store is about to take in.
struct Room {
    /// The term bytes held.
    terms: u64,
    /// The memory held.
    memory: u64,
    /// The term bytes of the store before.
    stated: u64,
    /// The memory of the store before.
    requested: u64,
}

impl<'draft, 'a, A: Account + ?Sized> Compiler<'draft, 'a, A> {
    /// The state of an admission before it reads a declaration.
    fn open(
        draft: &'draft TheoryDraft,
        contract: &Contract,
        ceilings: &ResourceEnvelope,
        account: &'a mut A,
    ) -> Result<Self, Unprepared<A::Stop>> {
        let (store, prop, memory) = opened(draft, account)?;
        Ok(Self {
            account,
            stopped: None,
            memory,
            boxed: 0,
            draft,
            explicit_negation: contract.selection().negation.contains(&Negation::Explicit),
            ceilings: *ceilings,
            store,
            prop,
            sorts: Vec::with_capacity(draft.sorts.len()),
            types: Vec::with_capacity(draft.types.len()),
            symbols: Vec::with_capacity(draft.symbols.len()),
            variables: Vec::with_capacity(draft.variables.len()),
            terms: Vec::with_capacity(draft.terms.len()),
            forbidden: BTreeSet::new(),
            constructor: None,
            constructions: Vec::new(),
            occurrences: Arena::new(),
            expanded: 0,
            steps: 0,
            diagnostics: Vec::new(),
        })
    }
}

impl<A: Account + ?Sized> Compiler<'_, '_, A> {
    /// Return only the diagnostics. The caller can then spend the memory
    /// of the tables and unfinished theory on converting the faults.
    fn reject(
        self,
        scopes: Scopes,
        rules: Vec<Rule>,
        claims: Vec<Claim>,
        queries: Vec<Query>,
    ) -> Unprepared<A::Stop> {
        let bytes = [
            self.memory.held(),
            self.store.memory(),
            scopes.table.memory(),
            map_bytes::<(Box<str>, ScopeId)>(scopes.names.len()),
            bytes_of::<Rule>(rules.capacity()),
            bytes_of::<Claim>(claims.capacity()),
            bytes_of::<Query>(queries.capacity()),
            self.occurrences.memory(),
            self.boxed,
        ];
        let terms = self.store.bytes();
        drop((scopes, rules, claims, queries));
        self.account.release(Quantity::TermBytes, terms);
        self.account
            .release(Quantity::Memory, bytes.into_iter().sum());
        Unprepared::Faults(self.diagnostics)
    }

    /// Holds the most term bytes and memory that the next change of the
    /// store can add. Once the account refuses, nothing more is held or
    /// reserved.
    fn room(&mut self, terms: u64, addition: Addition) -> Result<Room, Fault> {
        let memory = self.store.room(addition);
        self.hold(Quantity::TermBytes, terms)?;
        self.hold(Quantity::Memory, memory)?;
        Ok(Room {
            terms,
            memory,
            stated: self.store.bytes(),
            requested: self.store.memory(),
        })
    }

    /// Holds an amount of a quantity, unless the account refused before.
    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Fault> {
        if self.stopped.is_some() {
            return Err(Fault::Reported);
        }
        let held = self.account.hold(quantity, amount);
        self.asked(held)
    }

    /// Holds memory until the total of the admission is taken back.
    fn work(&mut self, bytes: u64) -> Result<(), Fault> {
        if self.stopped.is_some() {
            return Err(Fault::Reported);
        }
        let held = self.memory.hold(bytes, &mut *self.account);
        self.asked(held)
    }

    /// Records a refusal of the account.
    fn asked<T>(&mut self, held: Result<T, A::Stop>) -> Result<T, Fault> {
        held.map_err(|stop| {
            self.stopped = Some(stop);
            Fault::Reported
        })
    }

    /// Adds an entry to a list of the theory, which grows under the account.
    fn list<T>(&mut self, list: &mut Vec<T>, entry: T) -> Result<(), Fault> {
        if self.stopped.is_some() {
            return Err(Fault::Reported);
        }
        let grown = grow(list, 1, &mut *self.account);
        self.asked(grown)?;
        list.push(entry);
        Ok(())
    }

    /// Whether the account lets the next declaration be read. It asks before
    /// each one, so a cancelled admission ends there, and once the account
    /// refuses it is not asked again.
    fn proceeds(&mut self) -> bool {
        if self.stopped.is_none() {
            self.stopped = self.account.hold(Quantity::TermBytes, 0).err();
        }
        self.stopped.is_none()
    }

    /// Ends the admission when the account refused in the phase before.
    fn stand(&mut self) -> Result<(), Unprepared<A::Stop>> {
        self.stopped
            .take()
            .map_or(Ok(()), |stop| Err(Unprepared::Stopped(stop)))
    }

    /// Gives back what the change did not add.
    fn settle(&mut self, room: &Room) {
        let stated = self.store.bytes().saturating_sub(room.stated);
        let spare = room.terms.saturating_sub(stated);
        self.account.release(Quantity::TermBytes, spare);
        let requested = self.store.memory().saturating_sub(room.requested);
        let spare = room.memory.saturating_sub(requested);
        self.account.release(Quantity::Memory, spare);
    }

    /// Records a diagnostic when the step ceiling admits it.
    fn report(&mut self, path: SourcePath, error: TheoryError) {
        let weight = weight(&error);
        if self.reserve(weight).is_ok()
            && self
                .describe(path.memory().saturating_add(weight - 1))
                .is_ok()
        {
            self.diagnostics.push(diagnostic(path, error));
        }
    }

    /// Holds any path and name bytes that the account does not hold yet
    /// and makes room for one more diagnostic.
    fn describe(&mut self, boxed: u64) -> Result<(), Fault> {
        self.hold(Quantity::Memory, boxed)?;
        let grown = grow(&mut self.diagnostics, 1, &mut *self.account);
        self.asked(grown)
    }

    /// Records a diagnostic that carries a name the store holds. The steps
    /// of the diagnostic are reserved before the name is copied.
    fn report_named(
        &mut self,
        path: SourcePath,
        name: impl Fn(&TermStore) -> Result<&str, TermError>,
        error: impl FnOnce(Box<str>) -> TheoryError,
    ) {
        let bytes = name(&self.store).map_or(0, str::len) as u64;
        if self.reserve(bytes.saturating_add(1)).is_ok()
            && self.describe(path.memory().saturating_add(bytes)).is_ok()
        {
            let name = name(&self.store).unwrap_or_default().into();
            self.diagnostics.push(diagnostic(path, error(name)));
        }
    }

    /// Whether the step ceiling is passed.
    const fn spent(&self) -> bool {
        self.steps > self.ceilings.steps
    }

    /// Reserves steps for work about to be done. Once the ceiling is passed
    /// nothing more is reserved, and the caller does none of that work.
    fn reserve(&mut self, cost: u64) -> Result<(), Fault> {
        if self.spent() || self.stopped.is_some() {
            return Err(Fault::Reported);
        }
        self.steps = self.steps.saturating_add(cost);
        if self.spent() {
            return Err(Fault::Reported);
        }
        Ok(())
    }

    /// Lowers sorts, types, symbols and variables.
    fn lower_signature(&mut self) {
        let draft = self.draft;
        for (_, sort) in draft.sorts.iter() {
            let Ok(room) = self.room(named(&sort.name), Addition::Sort(sort.name.len())) else {
                return;
            };
            let lowered = self.store.sort(&sort.name).map_err(TheoryError::from);
            self.settle(&room);
            self.sorts.push(lowered);
        }
        for (_, ty) in draft.types.iter() {
            let Ok(room) = self.room(TermStore::term_size(2), Addition::Type) else {
                return;
            };
            let lowered = self.lower_type(ty);
            self.settle(&room);
            self.types.push(lowered);
        }
        for (position, (_, symbol)) in (0_u32..).zip(draft.symbols.iter()) {
            if !self.proceeds() {
                return;
            }
            let path = SourcePath::root().field("symbols").index(position);
            let added = Addition::Symbol(symbol.name.len());
            let lowered = self.declare(path, &symbol.name, symbol.ty, added, TermStore::symbol);
            self.symbols.push(lowered);
        }
        for (position, (_, variable)) in (0_u32..).zip(draft.variables.iter()) {
            if !self.proceeds() {
                return;
            }
            let path = SourcePath::root().field("variables").index(position);
            let added = Addition::Variable(variable.name.len());
            let named = &variable.name;
            let lowered = self.declare(path, named, variable.ty, added, TermStore::variable);
            self.variables.push(lowered);
        }
    }

    fn lower_type(&mut self, ty: &TypeDecl) -> Result<TypeId, TheoryError> {
        match *ty {
            TypeDecl::Prop => Ok(self.prop),
            TypeDecl::Base(sort) => {
                self.draft.sorts.get(sort)?;
                let lowered = slot(&self.sorts, sort.index())
                    .cloned()
                    .unwrap_or_else(|| Err(missing(sort.index(), self.sorts.len())))?;
                Ok(self.store.base(lowered)?)
            }
            TypeDecl::Arrow { argument, result } => {
                let argument = self.resolve_type(argument)?;
                let result = self.resolve_type(result)?;
                Ok(self.store.arrow(argument, result)?)
            }
        }
    }

    fn resolve_type(&self, reference: TypeRef) -> Result<TypeId, TheoryError> {
        self.draft.types.get(reference)?;
        slot(&self.types, reference.index())
            .cloned()
            .unwrap_or_else(|| Err(missing(reference.index(), self.types.len())))
    }

    /// Declares a named, typed item and reports a fault at its path.
    fn declare<T>(
        &mut self,
        path: SourcePath,
        name: &str,
        ty: TypeRef,
        added: Addition,
        declare: fn(&mut TermStore, &str, TypeId) -> Result<T, TermError>,
    ) -> Option<T> {
        let ty = match self.resolve_type(ty) {
            Ok(ty) => ty,
            Err(error) => {
                self.report(path.field("type"), error);
                return None;
            }
        };
        let room = self.room(named(name), added).ok()?;
        let declared = declare(&mut self.store, name, ty);
        self.settle(&room);
        match declared {
            Ok(declared) => Some(declared),
            Err(error) => {
                self.report(path, error.into());
                None
            }
        }
    }

    fn lower_terms(&mut self) {
        let draft = self.draft;
        for ((_, term), reached) in draft.terms.iter().zip(reached(draft)) {
            if !self.proceeds() {
                return;
            }
            let lowered = reached.then(|| self.lower_term(term));
            self.terms.push(lowered);
        }
    }

    fn lower_term(&mut self, term: &TermDecl) -> Result<TermId, Fault> {
        let whole = |error: TermError| Fault::Here(Step::Whole, error.into());
        match term {
            TermDecl::Symbol(symbol) => {
                self.reserve(1)?;
                let checked = self.draft.symbols.get(*symbol);
                checked.map_err(|error| Fault::Here(Step::Whole, error.into()))?;
                let symbol = slot(&self.symbols, symbol.index()).copied().flatten();
                let symbol = symbol.ok_or(Fault::Reported)?;
                let room = self.room(TermStore::term_size(1), Addition::Term(0))?;
                let lowered = self.store.constant(symbol).map_err(whole);
                self.settle(&room);
                lowered
            }
            TermDecl::Variable(variable) => {
                self.reserve(1)?;
                let variable = self.variable(*variable, Step::Whole)?;
                let room = self.room(TermStore::term_size(1), Addition::Term(0))?;
                let lowered = self.store.free(variable).map_err(whole);
                self.settle(&room);
                lowered
            }
            TermDecl::Apply { head, arguments } => {
                let head = self.part(*head, Step::Head)?;
                let earlier = match self.store.term(head) {
                    Ok(Term::App { arguments, .. }) => arguments.len(),
                    _ => 0,
                };
                let spine = earlier.saturating_add(arguments.len()) as u64;
                self.reserve(spine.saturating_add(1))?;
                let mark = self.memory.held();
                let applied = self.application(head, arguments, earlier);
                self.memory.rewind(mark, &mut *self.account);
                applied
            }
            TermDecl::Lambda { variable, body } => {
                let variable = self.variable(*variable, Step::Variable)?;
                let body = self.part(*body, Step::Body)?;
                let size = self.store.expanded_size(body).unwrap_or(u64::MAX);
                self.reserve(size.saturating_add(1))?;
                // The abstraction and its type are two more.
                let closed = TermStore::closed_size(size.saturating_add(2));
                let room = self.room(closed, Addition::Abstraction(size))?;
                let lowered = self.store.lambda(variable, body).map_err(whole);
                self.settle(&room);
                lowered
            }
        }
    }

    /// The argument list dies on every exit, including a fault in one
    /// argument. The caller gives its memory back before the next term.
    fn application(
        &mut self,
        head: TermId,
        arguments: &[TermRef],
        earlier: usize,
    ) -> Result<TermId, Fault> {
        self.work(bytes_of::<TermId>(arguments.len()))?;
        let mut lowered = Vec::with_capacity(arguments.len());
        for (position, argument) in (0_u32..).zip(arguments) {
            lowered.push(self.part(*argument, Step::Argument(position))?);
        }
        let added = earlier.saturating_add(arguments.len());
        let parts = TermStore::term_size((added as u64).saturating_add(1));
        let room = self.room(parts, Addition::Term(added))?;
        let applied = self.store.apply(head, &lowered);
        self.settle(&room);
        applied.map_err(|error| match error {
            TermError::IllSorted { position, .. } => {
                Fault::Here(Step::Argument(position), TheoryError::IllSorted)
            }
            other => Fault::Here(Step::Whole, other.into()),
        })
    }

    /// The content of an earlier draft term used as a part.
    fn part(&self, reference: TermRef, step: Step) -> Result<TermId, Fault> {
        let checked = self.draft.terms.get(reference);
        checked.map_err(|error| Fault::Here(step, error.into()))?;
        match slot(&self.terms, reference.index()).and_then(Option::as_ref) {
            Some(Ok(term)) => Ok(*term),
            Some(Err(_)) => Err(Fault::Part(step, reference.index())),
            None => Err(Fault::Here(
                step,
                missing(reference.index(), self.terms.len()),
            )),
        }
    }

    /// The store variable of a draft variable.
    fn variable(&self, reference: VariableRef, step: Step) -> Result<VariableId, Fault> {
        let checked = self.draft.variables.get(reference);
        checked.map_err(|error| Fault::Here(step, error.into()))?;
        slot(&self.variables, reference.index())
            .copied()
            .flatten()
            .ok_or(Fault::Reported)
    }

    /// The content of the term a declaration names. A fault is reported at
    /// the path of the part it lies in.
    fn root(&mut self, reference: TermRef, path: &SourcePath) -> Option<TermId> {
        if let Err(error) = self.draft.terms.get(reference) {
            self.report(path.clone(), error.into());
            return None;
        }
        let mut index = reference.index();
        if let Some(Ok(term)) = slot(&self.terms, index).and_then(Option::as_ref) {
            return Some(*term);
        }
        // A chain of faulty subterms can be as deep as the whole draft.
        self.hold(Quantity::Memory, bytes_of::<Segment>(path.segments().len()))
            .ok()?;
        let mut path = path.clone();
        let error = loop {
            match slot(&self.terms, index).cloned().flatten() {
                Some(Err(Fault::Part(step, part))) => {
                    if self.reserve(1).is_err() {
                        break None;
                    }
                    let longer = step.extend(path, &mut *self.account);
                    path = self.asked(longer).ok()?;
                    index = part;
                }
                Some(Err(Fault::Here(step, error))) => {
                    let longer = step.extend(path, &mut *self.account);
                    path = self.asked(longer).ok()?;
                    break Some(error);
                }
                Some(Err(Fault::Reported)) => break None,
                _ => break Some(missing(index, self.terms.len())),
            }
        };
        if let Some(error) = error {
            let cost = weight(&error);
            if self.reserve(cost).is_ok() && self.describe(cost - 1).is_ok() {
                self.diagnostics.push(diagnostic(path, error));
                return None;
            }
        }
        self.account.release(Quantity::Memory, path.memory());
        None
    }

    /// Lowers one literal of a declaration: closes its atom over a
    /// telescope, checks it and records its occurrences.
    fn atom(
        &mut self,
        literal: Literal,
        telescope: &[VariableId],
        path: SourcePath,
        site: Site,
    ) -> Option<SignedAtom> {
        let open = self.root(literal.atom, &path)?;
        let nodes = self.store.expanded_size(open).unwrap_or(u64::MAX);
        let cost = nodes.saturating_add(telescope.len() as u64);
        self.reserve(cost.saturating_add(1)).ok()?;
        let closed = self.close_atom(open, telescope, &path).and_then(|atom| {
            if literal.sign == Sign::Negative && !self.explicit_negation {
                return Err(Fault::Here(Step::Whole, TheoryError::NegationNotSelected));
            }
            let head = matches!(site, Site::RuleHead { .. });
            self.check_constructions(atom.0, telescope.len(), head, &path)?;
            Ok(atom)
        });
        let (term, relation) = match closed {
            Ok(atom) => atom,
            Err(Fault::Here(_, error)) => {
                self.report(path, error);
                return None;
            }
            Err(Fault::Part(..) | Fault::Reported) => return None,
        };
        let added = self.store.expanded_size(term).unwrap_or(u64::MAX);
        self.expanded = self.expanded.saturating_add(added);
        if self.over_occurrences() || !self.diagnostics.is_empty() {
            return None;
        }
        let parts = usize::try_from(added).unwrap_or(usize::MAX);
        let mark = self.memory.held();
        self.work(lists_bytes::<(TermId, OccurrenceId)>(1, parts))
            .ok()?;
        let grown = self.occurrences.grow(parts, &mut *self.account);
        self.asked(grown).ok()?;
        let listed = materialize(&self.store, &mut self.occurrences, term, site);
        self.memory.rewind(mark, &mut *self.account);
        match listed {
            Ok(occurrence) => Some(SignedAtom {
                sign: literal.sign,
                term,
                relation,
                occurrence,
            }),
            Err(error) => {
                self.report(path, error);
                None
            }
        }
    }

    /// Checks that each argument of an atom that applies the constructor is
    /// of the head of a rule, with parts that are constants or variables.
    fn check_constructions(
        &mut self,
        atom: TermId,
        width: usize,
        head: bool,
        path: &SourcePath,
    ) -> Result<(), Fault> {
        let fault = self.misbuilt(atom, width, head);
        let fault = fault.map_err(|error| Fault::Here(Step::Whole, error.into()))?;
        if let Some(fault) = fault {
            self.report_construction(path.clone(), fault);
            return Err(Fault::Reported);
        }
        Ok(())
    }

    /// The first fault of a construction among the arguments of an atom.
    fn misbuilt(
        &self,
        atom: TermId,
        width: usize,
        head: bool,
    ) -> Result<Option<ConstructionFault>, TermError> {
        let width = u32::try_from(width).unwrap_or(u32::MAX);
        let Term::App { arguments, .. } = self.store.term(atom)? else {
            return Ok(None);
        };
        for &argument in arguments {
            let Some(parts) = constructed(&self.store, self.constructor, argument)? else {
                continue;
            };
            if !head {
                return Ok(Some(ConstructionFault::Place));
            }
            for (position, part) in (0_u32..).zip(parts) {
                if operand(&self.store, part, width)?.is_none() {
                    return Ok(Some(ConstructionFault::Part { position }));
                }
            }
        }
        Ok(None)
    }

    /// Reports a fault of a construction under the name of the constructor.
    fn report_construction(&mut self, path: SourcePath, fault: ConstructionFault) {
        let Some(constructor) = self.constructor else {
            return;
        };
        self.report_named(
            path,
            |store| store.symbol_name(constructor),
            |constructor| TheoryError::Construction { constructor, fault },
        );
    }

    /// Reads the constructor of triple terms: one symbol, whose type takes
    /// three arguments to the member of a sort.
    fn lower_constructor(&mut self) {
        let draft = self.draft;
        for (position, (_, &symbol)) in (0_u32..).zip(draft.constructors.iter()) {
            if !self.proceeds() || self.reserve(1).is_err() {
                break;
            }
            let path = SourcePath::root().field("constructors").index(position);
            if let Err(error) = draft.symbols.get(symbol) {
                self.report(path, error.into());
                continue;
            }
            let Some(symbol) = slot(&self.symbols, symbol.index()).copied().flatten() else {
                continue;
            };
            let known = *self.constructor.get_or_insert(symbol);
            if known != symbol || !matches!(self.builds(symbol), Ok(true)) {
                self.report_named(
                    path,
                    |store| store.symbol_name(symbol),
                    |constructor| TheoryError::Construction {
                        constructor,
                        fault: ConstructionFault::Constructor,
                    },
                );
            }
        }
    }

    /// Whether the type of a symbol takes three arguments to the member of
    /// a sort.
    fn builds(&self, symbol: SymbolId) -> Result<bool, TermError> {
        let mut ty = self.store.symbol_type(symbol)?;
        for _ in 0..3 {
            let Type::Arrow { result, .. } = self.store.ty(ty)? else {
                return Ok(false);
            };
            ty = result;
        }
        Ok(matches!(self.store.ty(ty)?, Type::Base(_)))
    }

    /// Reads the constants that name a triple term.
    fn lower_structures(&mut self) -> Vec<NamedStructure> {
        let draft = self.draft;
        let mut structures = Vec::new();
        let count = draft.structures.len();
        let mark = self.memory.held();
        let sets = map_bytes::<TermId>(count)
            .saturating_add(map_bytes::<[TermId; 3]>(count))
            .saturating_add(map_bytes::<TermId>(count.saturating_mul(3)));
        if self.work(sets).is_err() {
            return structures;
        }
        let (mut names, mut wholes, mut used) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        for (position, (_, stated)) in (0_u32..).zip(draft.structures.iter()) {
            if !self.proceeds() || self.reserve(5).is_err() {
                break;
            }
            let path = SourcePath::root().field("structures").index(position);
            let name = self.root(stated.constant, &path.clone().field("constant"));
            let term = self.root(stated.term, &path.clone().field("term"));
            let (Some(name), Some(term)) = (name, term) else {
                continue;
            };
            if self.constructor.is_none() {
                self.report(
                    path,
                    TheoryError::Construction {
                        constructor: Box::default(),
                        fault: ConstructionFault::Constructor,
                    },
                );
                continue;
            }
            let constant = |term| matches!(self.store.term(term), Ok(Term::Const(_)));
            let parts = constructed(&self.store, self.constructor, term)
                .ok()
                .flatten();
            let parts =
                parts.filter(|parts| constant(name) && parts.iter().all(|&at| constant(at)));
            let Some(parts) = parts else {
                self.report_construction(path, ConstructionFault::Name);
                continue;
            };
            used.extend(parts);
            let fault = if used.contains(&name) {
                Some(ConstructionFault::Circular)
            } else if !names.insert(name) || !wholes.insert(parts) {
                Some(ConstructionFault::Renamed)
            } else {
                None
            };
            if let Some(fault) = fault {
                self.report_construction(path, fault);
            } else if self
                .list(&mut structures, NamedStructure { name, parts })
                .is_err()
            {
                break;
            }
        }
        drop((names, wholes, used));
        self.memory.rewind(mark, &mut *self.account);
        structures
    }

    /// Refuses each rule with a construction whose conclusions reach a
    /// relation that its body reads, through any rules.
    ///
    /// The walk from one head takes a step for each rule it reads and one
    /// for each literal of those.
    fn check_recursion(&mut self, rules: &[Rule]) {
        let building = core::mem::take(&mut self.constructions);
        let listed = bytes_of::<(u32, usize)>(building.capacity());
        if !building.is_empty() && !self.spent() {
            self.walk_constructions(rules, &building);
        }
        drop(building);
        self.account.release(Quantity::Memory, listed);
    }

    /// Walks from the head of each rule that builds a triple term.
    fn walk_constructions(&mut self, rules: &[Rule], building: &[(u32, usize)]) {
        let mark = self.memory.held();
        let literals = rules.iter().map(|rule| rule.body.len() + rule.head.len());
        let literals = literals.fold(0, usize::saturating_add);
        let readers = map_bytes::<((Sign, SymbolId), Vec<usize>)>(literals)
            .saturating_add(lists_bytes::<usize>(literals, literals))
            .saturating_add(map_bytes::<(Sign, SymbolId)>(literals))
            .saturating_add(lists_bytes::<(Sign, SymbolId)>(1, literals));
        if self.work(readers).is_err() || self.reserve(literals as u64).is_err() {
            return;
        }
        let node = |atom: &SignedAtom| (atom.sign, atom.relation);
        let mut readers: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for (place, rule) in rules.iter().enumerate() {
            for literal in &rule.body {
                readers.entry(node(literal)).or_default().push(place);
            }
        }
        for &(clause, place) in building {
            let Some(rule) = rules.get(place) else {
                continue;
            };
            let mut open: Vec<_> = rule.head.iter().map(node).collect();
            let mut reached: BTreeSet<_> = open.iter().copied().collect();
            while let Some(relation) = open.pop() {
                for reader in readers.get(&relation).into_iter().flatten() {
                    let Some(reader) = rules.get(*reader) else {
                        continue;
                    };
                    if self.reserve(1 + reader.head.len() as u64).is_err() {
                        return;
                    }
                    let concluded = reader.head.iter().map(node);
                    open.extend(concluded.filter(|&relation| reached.insert(relation)));
                }
            }
            if rule
                .body
                .iter()
                .any(|literal| reached.contains(&node(literal)))
            {
                let path = SourcePath::root().field("rules").index(clause);
                self.report_construction(path.field("head"), ConstructionFault::Recursive);
            }
        }
        drop(readers);
        self.memory.rewind(mark, &mut *self.account);
    }

    /// Whether the occurrences counted so far are above the ceiling. A count
    /// that saturated is above every ceiling.
    const fn over_occurrences(&self) -> bool {
        self.expanded > self.ceilings.expanded_occurrences || self.expanded == u64::MAX
    }

    /// Closes an atom over a telescope and returns it with its relation. A
    /// variable the telescope leaves free is reported at the atom's path.
    fn close_atom(
        &mut self,
        open: TermId,
        telescope: &[VariableId],
        path: &SourcePath,
    ) -> Result<(TermId, SymbolId), Fault> {
        let here = |error: TheoryError| Fault::Here(Step::Whole, error);
        let stored = |error: TermError| Fault::Here(Step::Whole, error.into());
        let nodes = self.store.expanded_size(open).map_err(stored)?;
        let closing = Addition::Closed {
            nodes,
            variables: telescope.len(),
        };
        let room = self.room(TermStore::closed_size(nodes), closing)?;
        let closed = self.store.close(open, telescope);
        self.settle(&room);
        let term = closed.map_err(stored)?;
        if let Some(variable) = self.store.free_variable(term).map_err(stored)? {
            self.report_named(
                path.clone(),
                |store| store.variable_name(variable),
                |name| TheoryError::FreeVariable { name },
            );
            return Err(Fault::Reported);
        }
        let (head, given) = match self.store.term(term).map_err(stored)? {
            Term::App { head, arguments } => {
                (*head, u32::try_from(arguments.len()).unwrap_or(u32::MAX))
            }
            _ => (term, 0),
        };
        let ty = self.store.type_of(term).map_err(stored)?;
        if ty != self.prop {
            return Err(here(self.shortfall(ty, given)?));
        }
        match self.store.term(head).map_err(stored)? {
            Term::Const(relation) => Ok((term, *relation)),
            _ => Err(here(TheoryError::OutsideFragment(Fragment::VariableHead))),
        }
    }

    /// Why a term of this type, with this many arguments given, is not an
    /// atom. Each place the walk passes takes one step.
    fn shortfall(&mut self, ty: TypeId, given: u32) -> Result<TheoryError, Fault> {
        let mut remaining = 0_u32;
        let mut ty = ty;
        while let Ok(Type::Arrow { result, .. }) = self.store.ty(ty) {
            self.reserve(1)?;
            remaining = remaining.saturating_add(1);
            ty = result;
        }
        Ok(if ty == self.prop {
            TheoryError::WrongArity {
                accepted: given.saturating_add(remaining),
                given,
            }
        } else {
            TheoryError::NotProposition
        })
    }

    /// Holds the memory of the scopes of the draft, and returns the most of
    /// it that their names take: each once in its place and once as a key.
    fn scoped(&mut self, scopes: &mut Arena<Scope>) -> Result<u64, Fault> {
        let count = self.draft.scopes.len();
        let sizes = self.draft.scopes.iter();
        let sizes = sizes.map(|(_, scope)| scope.name.len());
        let (total, widest) = sizes.fold((0_usize, 0), |(sum, most), size| {
            (sum.saturating_add(size), most.max(size))
        });
        let held =
            map_bytes::<(Box<str>, ScopeId)>(count).saturating_add(bytes_of::<[u8; 2]>(total));
        self.hold(Quantity::Memory, held)?;
        let listed = bytes_of::<Option<ScopeId>>(count);
        self.work(listed.saturating_add(key_bytes(widest as u64)))?;
        let grown = scopes.grow(count, &mut *self.account);
        self.asked(grown)?;
        Ok(held)
    }

    /// Lowers the draft's scopes. Declarations with one name are one scope.
    fn lower_scopes(&mut self) -> Scopes {
        let draft = self.draft;
        let (mut scopes, mut names) = (Arena::new(), BTreeMap::new());
        let count = draft.scopes.len();
        let Ok(held) = self.scoped(&mut scopes) else {
            return Scopes {
                table: scopes,
                names,
                ids: Vec::new(),
            };
        };
        let mut ids = Vec::with_capacity(count);
        for (position, (_, scope)) in (0_u32..).zip(draft.scopes.iter()) {
            if !self.proceeds() {
                break;
            }
            let known = names.get(&scope.name).copied();
            let id = known.or_else(|| {
                let mut key = KeyWriter::new(Domain::Scope, VERSION);
                key.text(&scope.name);
                match scopes.push(Scope {
                    name: scope.name.clone(),
                    digest: key.finish().digest(),
                }) {
                    Ok(id) => {
                        names.insert(scope.name.clone(), id);
                        Some(id)
                    }
                    Err(error) => {
                        let path = SourcePath::root().field("scopes").index(position);
                        self.report(path, error.into());
                        None
                    }
                }
            });
            ids.push(id);
        }
        let sizes = scopes.iter().map(|(_, scope)| scope.name.len());
        let boxed = bytes_of::<[u8; 2]>(sizes.fold(0, usize::saturating_add));
        self.boxed = self.boxed.saturating_add(boxed);
        let kept = map_bytes::<(Box<str>, ScopeId)>(names.len()).saturating_add(boxed);
        self.account
            .release(Quantity::Memory, held.saturating_sub(kept));
        Scopes {
            table: scopes,
            names,
            ids,
        }
    }

    fn lower_rules(&mut self) -> Vec<Rule> {
        let draft = self.draft;
        self.lower_never_derive();
        let mut rules = Vec::new();
        for (position, (_, rule)) in (0_u32..).zip(draft.rules.iter()) {
            if self.spent() || !self.proceeds() {
                break;
            }
            let path = SourcePath::root().field("rules").index(position);
            let literals = rule.body.iter().map(|premise| match premise {
                Premise::Literal(literal) | Premise::NegationAsFailure(literal) => literal,
            });
            let nodes = literals.chain(rule.head.iter().flatten());
            let nodes = nodes.filter_map(|literal| self.content(*literal));
            let nodes = nodes.filter_map(|atom| self.store.expanded_size(atom).ok());
            let nodes = nodes.fold(0, u64::saturating_add);
            let (mark, first) = (self.memory.held(), rules.len());
            if self.work(clause_size(rule, nodes)).is_err() {
                break;
            }
            self.lower_rule(rule, &path, &mut rules);
            for place in first..rules.len() {
                if rules.get(place).is_some_and(|rule| rule.constructions > 0) {
                    let grown = grow(&mut self.constructions, 1, &mut *self.account);
                    if self.asked(grown).is_err() {
                        return rules;
                    }
                    self.constructions.push((position, place));
                }
            }
            let added = rules.iter().skip(first).map(Rule::boxed);
            let boxed = added.fold(0, u64::saturating_add);
            self.boxed = self.boxed.saturating_add(boxed);
            self.memory.keep(mark, boxed, &mut *self.account);
        }
        rules
    }

    /// Reads the relations that are declared never derived.
    fn lower_never_derive(&mut self) {
        let draft = self.draft;
        for (position, (_, &symbol)) in (0_u32..).zip(draft.forbidden.iter()) {
            if !self.proceeds() || self.reserve(1).is_err() {
                break;
            }
            let path = SourcePath::root().field("never_derive").index(position);
            if let Err(error) = draft.symbols.get(symbol) {
                self.report(path, error.into());
                continue;
            }
            let Some(relation) = slot(&self.symbols, symbol.index()).copied().flatten() else {
                continue;
            };
            match self.concludes(relation) {
                Ok(true) => {
                    self.forbidden.insert(relation);
                }
                Ok(false) => self.report(path, TheoryError::NotProposition),
                Err(_) => break,
            }
        }
    }

    /// Whether a symbol is a relation: its type ends in the type of
    /// propositions. Each place the walk passes takes one step.
    fn concludes(&mut self, symbol: SymbolId) -> Result<bool, Fault> {
        let stored = |error: TermError| Fault::Here(Step::Whole, error.into());
        let mut ty = self.store.symbol_type(symbol).map_err(stored)?;
        while let Ok(Type::Arrow { result, .. }) = self.store.ty(ty) {
            self.reserve(1)?;
            ty = result;
        }
        Ok(ty == self.prop)
    }

    /// Lowers one clause into the rules it states.
    fn lower_rule(&mut self, decl: &RuleDecl, path: &SourcePath, rules: &mut Vec<Rule>) {
        let Some((body, head)) = self.horn(decl, path) else {
            return;
        };
        let Some(telescope) = self.telescope(decl, path) else {
            return;
        };
        let first = u32::try_from(rules.len()).unwrap_or(u32::MAX);
        let lowered = self.body(first, &body, &telescope, path);
        let split = decl.existentials.is_empty();
        let heads: Vec<Option<SignedAtom>> = (0_u32..)
            .zip(head)
            .map(|(place, literal)| {
                let (rule, literal_place) = if split {
                    (first.saturating_add(place), 0)
                } else {
                    (first, place)
                };
                let site = Site::RuleHead {
                    rule,
                    literal: literal_place,
                };
                let at = head_path(path, head, place);
                self.atom(*literal, &telescope, at, site)
            })
            .collect();
        self.check_variables(decl, &telescope, &body, head, path);
        let heads: Option<Vec<SignedAtom>> = heads.into_iter().collect();
        let (Some(lowered), Some(heads)) = (lowered, heads) else {
            return;
        };
        let existentials = decl.existentials.len();
        if !split {
            let built = heads.iter().map(|head| self.built(head));
            if built.fold(0, u32::saturating_add) > 0 {
                let at = path.clone().field("head");
                self.report_construction(at, ConstructionFault::Existential);
                return;
            }
            self.push_rule(&telescope, existentials, lowered, heads, path, rules);
            return;
        }
        // Each rule of a conjunction has the body atoms of its own.
        let mut lowered = Some(lowered);
        for (place, head) in (0_u32..).zip(heads) {
            let rule = first.saturating_add(place);
            let own = lowered
                .take()
                .or_else(|| self.body(rule, &body, &telescope, path));
            let Some(own) = own else {
                return;
            };
            self.push_rule(&telescope, 0, own, alloc::vec![head], path, rules);
        }
    }

    /// The body literals and the conjunction of a clause that is a rule, or
    /// `None` once each way it is not one is reported.
    fn horn<'decl>(
        &mut self,
        decl: &'decl RuleDecl,
        path: &SourcePath,
    ) -> Option<(Vec<Literal>, &'decl [Literal])> {
        let mut body = Vec::with_capacity(decl.body.len());
        for (index, premise) in (0_u32..).zip(&decl.body) {
            match *premise {
                Premise::Literal(literal) => body.push(literal),
                Premise::NegationAsFailure(_) => {
                    let at = path.clone().field("body").index(index);
                    self.report(at, TheoryError::NegationAsFailure);
                }
            }
        }
        let head: &[Literal] = match &*decl.head {
            [all] => all,
            [] => &[],
            _ => {
                let at = path.clone().field("head");
                self.report(at, TheoryError::DisjunctiveHead);
                return None;
            }
        };
        if head.is_empty() {
            self.report(path.clone().field("head"), TheoryError::EmptyHead);
            return None;
        }
        (body.len() == decl.body.len()).then_some((body, head))
    }

    /// Lowers the body of one rule.
    fn body(
        &mut self,
        rule: u32,
        body: &[Literal],
        telescope: &[VariableId],
        path: &SourcePath,
    ) -> Option<Vec<SignedAtom>> {
        let mut lowered = Vec::with_capacity(body.len());
        for (index, literal) in (0_u32..).zip(body) {
            let site = Site::RuleBody {
                rule,
                literal: index,
            };
            let at = path.clone().field("body").index(index);
            lowered.push(self.atom(*literal, telescope, at, site));
        }
        lowered.into_iter().collect()
    }

    /// The content of the atom of a literal, when it has one.
    fn content(&self, literal: Literal) -> Option<TermId> {
        self.part(literal.atom, Step::Whole).ok()
    }

    /// The relation an open atom applies, when it applies a symbol.
    fn applied(&self, atom: TermId) -> Option<SymbolId> {
        let head = match self.store.term(atom).ok()? {
            Term::App { head, .. } => *head,
            _ => atom,
        };
        match self.store.term(head).ok()? {
            Term::Const(relation) => Some(*relation),
            _ => None,
        }
    }

    /// The variables free in an open term. Each shared part is read once,
    /// and the steps of the atom that holds them were reserved when it was
    /// lowered.
    fn free_variables(&self, term: TermId) -> BTreeSet<VariableId> {
        let mut found = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut pending = alloc::vec![term];
        while let Some(term) = pending.pop() {
            let closed = !matches!(self.store.free_variable(term), Ok(Some(_)));
            if closed || !seen.insert(term) {
                continue;
            }
            match self.store.term(term) {
                Ok(Term::Free(variable)) => {
                    found.insert(*variable);
                }
                Ok(Term::App { head, arguments }) => {
                    pending.push(*head);
                    pending.extend(arguments);
                }
                Ok(Term::Lam { body, .. }) => pending.push(*body),
                Ok(Term::Const(_) | Term::Bound { .. }) | Err(_) => {}
            }
        }
        found
    }

    /// Checks what a clause may derive and how its head and body share
    /// variables. A clause with an atom that has no content is not checked:
    /// that atom is reported already.
    fn check_variables(
        &mut self,
        decl: &RuleDecl,
        telescope: &[VariableId],
        body: &[Literal],
        head: &[Literal],
        path: &SourcePath,
    ) {
        if self.spent() {
            return;
        }
        let read = |literal: &Literal| self.content(*literal);
        let body: Option<Vec<TermId>> = body.iter().map(read).collect();
        let atoms: Option<Vec<TermId>> = head.iter().map(read).collect();
        let (Some(body), Some(atoms)) = (body, atoms) else {
            return;
        };
        let universals = telescope.len().saturating_sub(decl.existentials.len());
        let (universals, existentials) = telescope.split_at(universals);
        let mut bound = BTreeSet::new();
        for (index, &atom) in (0_u32..).zip(&body) {
            let found = self.free_variables(atom);
            for &variable in existentials.iter().filter(|held| found.contains(held)) {
                self.report_named(
                    path.clone().field("body").index(index),
                    |store| store.variable_name(variable),
                    |name| TheoryError::ExistentialInBody { name },
                );
            }
            bound.extend(found);
        }
        let mut used = BTreeSet::new();
        for (place, &atom) in (0_u32..).zip(&atoms) {
            let at = head_path(path, head, place);
            let relation = self.applied(atom);
            if let Some(relation) = relation.filter(|held| self.forbidden.contains(held)) {
                self.report_named(
                    at.clone(),
                    |store| store.symbol_name(relation),
                    |relation| TheoryError::ForbiddenHead { relation },
                );
            }
            let found = self.free_variables(atom);
            for &variable in universals {
                let first = found.contains(&variable) && !used.contains(&variable);
                if first && !bound.contains(&variable) {
                    self.report_named(
                        at.clone(),
                        |store| store.variable_name(variable),
                        |name| TheoryError::UnboundHeadVariable { name },
                    );
                }
            }
            used.extend(found);
        }
        for (position, &variable) in (0_u32..).zip(existentials) {
            if !used.contains(&variable) {
                self.report_named(
                    path.clone().field("existentials").index(position),
                    |store| store.variable_name(variable),
                    |name| TheoryError::ExistentialNotInHead { name },
                );
            }
        }
    }

    /// The store variables of the variable lists of a clause, the universal
    /// variables first.
    fn telescope(&mut self, decl: &RuleDecl, path: &SourcePath) -> Option<Vec<VariableId>> {
        let count = decl.variables.len().saturating_add(decl.existentials.len());
        let mut telescope = Vec::with_capacity(count);
        let mut listed = BTreeSet::new();
        let mut complete = true;
        let universals = (0_u32..).zip(&decl.variables);
        let universals = universals.map(|entry| ("variables", entry));
        let existentials = (0_u32..).zip(&decl.existentials);
        let existentials = existentials.map(|entry| ("existentials", entry));
        for (list, (position, reference)) in universals.chain(existentials) {
            if self.spent() {
                return None;
            }
            let at = || path.clone().field(list).index(position);
            match self.variable(*reference, Step::Whole) {
                Ok(variable) if listed.insert(variable) => telescope.push(variable),
                Ok(variable) => {
                    self.report_named(
                        at(),
                        |store| store.variable_name(variable),
                        |name| TheoryError::RepeatedVariable { name },
                    );
                    complete = false;
                }
                Err(Fault::Here(_, error)) => {
                    self.report(at(), error);
                    complete = false;
                }
                Err(Fault::Part(..) | Fault::Reported) => complete = false,
            }
        }
        complete.then_some(telescope)
    }

    /// The number of arguments of an atom that build a triple term.
    fn built(&self, atom: &SignedAtom) -> u32 {
        let arguments = match self.store.term(atom.term) {
            Ok(Term::App { arguments, .. }) => &**arguments,
            _ => &[],
        };
        let built = arguments.iter().filter(|&&argument| {
            matches!(
                constructed(&self.store, self.constructor, argument),
                Ok(Some(_))
            )
        });
        u32::try_from(built.count()).unwrap_or(u32::MAX)
    }

    /// Assembles a rule with its identity and adds it.
    fn push_rule(
        &mut self,
        telescope: &[VariableId],
        existentials: usize,
        body: Vec<SignedAtom>,
        head: Vec<SignedAtom>,
        path: &SourcePath,
        rules: &mut Vec<Rule>,
    ) {
        match self.rule(telescope, existentials, body, head) {
            // A refusal of the account ends the admission.
            Ok(rule) => drop(self.list(rules, rule)),
            Err(error) => self.report(path.clone(), error),
        }
    }

    /// Assembles a rule and its identity.
    fn rule(
        &self,
        telescope: &[VariableId],
        existentials: usize,
        body: Vec<SignedAtom>,
        head: Vec<SignedAtom>,
    ) -> Result<Rule, TheoryError> {
        let version = if existentials == 0 {
            VERSION
        } else {
            EXISTENTIAL_VERSION
        };
        let mut key = KeyWriter::new(Domain::Rule, version);
        let mut variables = Vec::with_capacity(telescope.len());
        key.uint(telescope.len() as u64);
        for variable in telescope {
            let ty = self.store.variable_type(*variable)?;
            key.digest(&self.store.type_digest(ty)?);
            variables.push(ty);
        }
        if existentials > 0 {
            key.uint(existentials as u64);
            key.uint(head.len() as u64);
        }
        key.uint(body.len() as u64);
        for literal in body.iter().chain(&head) {
            key.uint(u64::from(literal.sign == Sign::Negative));
            key.digest(&self.store.digest(literal.term)?);
        }
        let constructions = head.iter().map(|head| self.built(head));
        Ok(Rule {
            constructions: constructions.fold(0, u32::saturating_add),
            variables: variables.into(),
            body: body.into(),
            head: head.into(),
            existentials: u32::try_from(existentials).map_err(|_overflow| HandleError::Full)?,
            identity: key.finish().digest(),
        })
    }

    fn lower_claims(&mut self, scopes: &Scopes) -> Vec<Claim> {
        let Scopes {
            table: scopes, ids, ..
        } = scopes;
        let draft = self.draft;
        let mut claims = Vec::new();
        for (position, (_, claim)) in (0_u32..).zip(draft.claims.iter()) {
            if self.spent() || !self.proceeds() {
                break;
            }
            let path = SourcePath::root().field("claims").index(position);
            let at = path.clone().field("content");
            let content = self.atom(claim.content, &[], at, Site::Claim(position));
            let scope = match draft.scopes.get(claim.scope) {
                Ok(_) => slot(ids, claim.scope.index()).copied().flatten(),
                Err(error) => {
                    self.report(path.clone().field("scope"), error.into());
                    None
                }
            };
            let (Some(content), Some(scope)) = (content, scope) else {
                continue;
            };
            let source = claim.source.as_str().len() as u64;
            let mark = self.memory.held();
            // The key holds three digests and the source beside four numbers.
            let named = key_bytes(source.saturating_add(4 * bytes_of::<Digest>(1)));
            if self.hold(Quantity::Memory, source).is_err() || self.work(named).is_err() {
                break;
            }
            let identity = scopes
                .get(scope)
                .map_err(TheoryError::from)
                .and_then(|scope| {
                    let mut key = KeyWriter::new(Domain::Claim, VERSION);
                    key.uint(u64::from(content.sign == Sign::Negative));
                    key.digest(&self.store.digest(content.term)?);
                    key.digest(&scope.digest);
                    key.uint(u64::from(claim.force == Force::Quoted));
                    key.text(claim.source.as_str());
                    Ok(key.finish().digest())
                });
            self.memory.rewind(mark, &mut *self.account);
            self.boxed = self.boxed.saturating_add(source);
            match identity {
                Ok(identity) => {
                    let claim = Claim {
                        content,
                        scope,
                        force: claim.force,
                        source: claim.source.clone(),
                        identity,
                    };
                    if self.list(&mut claims, claim).is_err() {
                        break;
                    }
                }
                Err(error) => self.report(path, error),
            }
        }
        claims
    }

    fn lower_queries(&mut self) -> Vec<Query> {
        let draft = self.draft;
        let mut queries = Vec::new();
        for (position, (_, query)) in (0_u32..).zip(draft.queries.iter()) {
            if self.spent() || !self.proceeds() {
                break;
            }
            let path = SourcePath::root()
                .field("queries")
                .index(position)
                .field("goal");
            let goal = Literal::positive(query.goal);
            if let Some(atom) = self.atom(goal, &[], path, Site::Query(position)) {
                let query = Query {
                    goal: atom.term,
                    relation: atom.relation,
                    occurrence: atom.occurrence,
                };
                if self.list(&mut queries, query).is_err() {
                    break;
                }
            }
        }
        queries
    }

    /// Checks that concern the theory as a whole: the step and occurrence
    /// ceilings.
    fn check_whole(&mut self) -> Result<(), Unprepared<A::Stop>> {
        let count = usize::from(self.spent()) + usize::from(self.over_occurrences());
        grow(&mut self.diagnostics, count, &mut *self.account).map_err(Unprepared::Stopped)?;
        let ceilings = self.ceilings;
        if self.spent() {
            self.diagnostics
                .push(ceiling("steps", ceilings.steps, self.steps));
        }
        if self.over_occurrences() {
            let limit = ceilings.expanded_occurrences;
            self.diagnostics
                .push(ceiling("expanded_occurrences", limit, self.expanded));
        }
        Ok(())
    }

    /// Holds what the identities of the theory and of its rules request: a
    /// set of digests for each kind of declaration, and the key.
    fn naming(&mut self, scopes: usize, rules: usize, claims: usize, structures: usize) {
        let forbidden = self.forbidden.len();
        let kinds = [
            self.sorts.len(),
            self.symbols.len(),
            scopes,
            rules,
            claims,
            forbidden,
        ];
        let sets = kinds.iter().map(|&kind| gather_bytes::<Digest>(kind));
        let sets = sets.fold(0, u64::saturating_add);
        let sets = sets.saturating_add(gather_bytes::<[Digest; 4]>(structures));
        // The key also holds the constructor, and four digests for each
        // triple term that has a name.
        let digests = structures.saturating_mul(4).saturating_add(7);
        let named = kinds.into_iter().fold(digests, usize::saturating_add);
        let key = key_bytes(bytes_of::<Digest>(named));
        // A refusal is read where the phase ends.
        let _ = self.work(sets.saturating_add(key));
    }

    /// The identity of the theory's content: its sorts, symbols, scopes,
    /// rules and claims, each as a sorted set, and the set of relations
    /// that are never derived when it is not empty. A theory with a
    /// constructor then names it and the triple terms that have a name.
    fn snapshot(
        &self,
        scopes: &Arena<Scope>,
        rules: &[Rule],
        claims: &[Claim],
        structures: &[NamedStructure],
    ) -> Result<Digest, TheoryError> {
        let mut sorts = BTreeSet::new();
        for sort in self.sorts.iter().flatten() {
            sorts.insert(self.store.sort_digest(*sort)?);
        }
        let mut symbols = BTreeSet::new();
        for symbol in self.symbols.iter().flatten() {
            symbols.insert(self.store.symbol_digest(*symbol)?);
        }
        let scopes: BTreeSet<Digest> = scopes.iter().map(|(_, scope)| scope.digest).collect();
        let rules: BTreeSet<Digest> = rules.iter().map(|rule| rule.identity).collect();
        let claims: BTreeSet<Digest> = claims.iter().map(|claim| claim.identity).collect();
        let mut key = KeyWriter::new(Domain::Theory, VERSION);
        for section in [&sorts, &symbols, &scopes, &rules, &claims] {
            key.uint(section.len() as u64);
            for digest in section {
                key.digest(digest);
            }
        }
        if !self.forbidden.is_empty() || self.constructor.is_some() {
            let forbidden = self.forbidden()?;
            key.uint(forbidden.len() as u64);
            for digest in &forbidden {
                key.digest(digest);
            }
        }
        if let Some(constructor) = self.constructor {
            key.digest(&self.store.symbol_digest(constructor)?);
            let mut named = BTreeSet::new();
            for &NamedStructure { name, parts } in structures {
                let [subject, predicate, object] = parts;
                let digest = |term| self.store.digest(term);
                named.insert([
                    digest(name)?,
                    digest(subject)?,
                    digest(predicate)?,
                    digest(object)?,
                ]);
            }
            key.uint(named.len() as u64);
            for digest in named.iter().flatten() {
                key.digest(digest);
            }
        }
        Ok(key.finish().digest())
    }

    /// The identity of the rules and of the relations that are never
    /// derived, each as a sorted set, and of the constructor when there is
    /// one.
    fn program(&self, rules: &[Rule]) -> Result<Digest, TheoryError> {
        let rules: BTreeSet<Digest> = rules.iter().map(|rule| rule.identity).collect();
        let mut key = KeyWriter::new(Domain::Program, VERSION);
        for section in [&rules, &self.forbidden()?] {
            key.uint(section.len() as u64);
            for digest in section {
                key.digest(digest);
            }
        }
        if let Some(constructor) = self.constructor {
            key.digest(&self.store.symbol_digest(constructor)?);
        }
        Ok(key.finish().digest())
    }

    /// The digests of the relations that are never derived.
    fn forbidden(&self) -> Result<BTreeSet<Digest>, TheoryError> {
        let relations = self.forbidden.iter();
        let digest = |&relation| Ok(self.store.symbol_digest(relation)?);
        relations.map(digest).collect()
    }
}

#[cfg(test)]
mod tests {
    use alloc::string::String;
    use alloc::vec::Vec;
    use core::convert::Infallible;

    use entailkit_contract::{ResourceEnvelope, Selection};
    use entailkit_core::{Account, Quantity, SourceRef};
    use entailkit_terms::Term;

    use super::compile;
    use crate::draft::{Force, Literal, TheoryDraft};
    use crate::error::Unprepared;
    use crate::theory::{Port, PreparedTheory, Site};

    /// An account that refuses nothing.
    struct Free;

    impl Account for Free {
        type Stop = Infallible;

        fn spend(&mut self, _: u64) -> Result<(), Infallible> {
            Ok(())
        }

        fn hold(&mut self, _: Quantity, _: u64) -> Result<(), Infallible> {
            Ok(())
        }

        fn release(&mut self, _: Quantity, _: u64) {}
    }

    /// An account that refuses one request and every later one, and counts
    /// the requests.
    struct Ending {
        left: usize,
        asked: usize,
    }

    impl Account for Ending {
        type Stop = ();

        fn spend(&mut self, _: u64) -> Result<(), ()> {
            self.asked += 1;
            self.left = self.left.checked_sub(1).ok_or(())?;
            Ok(())
        }

        fn hold(&mut self, _: Quantity, _: u64) -> Result<(), ()> {
            self.spend(0)
        }

        fn release(&mut self, _: Quantity, _: u64) {}
    }

    /// INVARIANT: the admission ends at the first refusal of its account,
    /// in whichever phase it falls, and asks for nothing after it. It asks
    /// before each declaration, also one that adds no term, so a cancelled
    /// admission does not read the rest of the draft.
    #[test]
    fn an_admission_ends_at_the_first_refusal() {
        let contract = Selection::signed_rules().resolve().unwrap();
        let ceilings = ResourceEnvelope::UNBOUNDED;
        let mut whole = Vec::new();
        for claims in [1, 9] {
            let mut draft = TheoryDraft::new();
            let sort = draft.sort("item").unwrap();
            let item = draft.base(sort).unwrap();
            let prop = draft.prop().unwrap();
            let unary = draft.arrow(item, prop).unwrap();
            let [p, a] = [("p", unary), ("a", item)].map(|(name, ty)| {
                let symbol = draft.symbol(name, ty).unwrap();
                draft.constant(symbol).unwrap()
            });
            let atom = draft.apply(p, &[a]).unwrap();
            let survey = draft.scope("survey").unwrap();
            for _ in 0..claims {
                let stated = Literal::positive(atom);
                let source = SourceRef::new("survey-1");
                draft
                    .claim(stated, survey, Force::Asserted, source)
                    .unwrap();
            }
            draft.query(atom).unwrap();
            for left in 0.. {
                let mut account = Ending { left, asked: 0 };
                match compile(&draft, &contract, &ceilings, &mut account) {
                    Err(Unprepared::Stopped(())) => assert_eq!(account.asked, left + 1),
                    Err(Unprepared::Faults(faults)) => panic!("{faults:?}"),
                    Ok(_) => {
                        assert_eq!(account.asked, left);
                        whole.push(left);
                        break;
                    }
                }
            }
        }
        assert!(whole[1] >= whole[0] + 8);
    }

    /// The names of the operands of the atom at a site, read from the
    /// occurrence table in the order it holds them.
    fn operands(theory: &PreparedTheory, site: Site) -> Vec<String> {
        let mut atoms = theory
            .occurrences()
            .filter(|(_, part)| part.port == Port::Root);
        let (whole, _) = atoms.find(|(_, part)| part.site == site).unwrap();
        theory
            .occurrences()
            .filter(|(_, part)| part.parent == Some(whole) && part.port != Port::Head)
            .map(
                |(_, part)| match theory.terms().term(part.content).unwrap() {
                    Term::Const(symbol) => theory.terms().symbol_name(*symbol).unwrap().into(),
                    other => panic!("operand {other:?} is not a symbol"),
                },
            )
            .collect()
    }

    /// INVARIANT: the occurrence table gives back each atom as it was
    /// stated, and the count checked against the ceiling is the number of
    /// occurrences recorded. A table keyed by content would hold `a` once
    /// for `lt(a, a)`, and a set of operands would read `lt(b, a)` as
    /// `lt(a, b)`.
    #[test]
    fn the_occurrence_table_round_trips_operand_order_and_repeated_references() {
        let mut draft = TheoryDraft::new();
        let sort = draft.sort("item").unwrap();
        let item = draft.base(sort).unwrap();
        let prop = draft.prop().unwrap();
        let unary = draft.arrow(item, prop).unwrap();
        let binary = draft.arrow(item, unary).unwrap();
        let symbol = draft.symbol("lt", binary).unwrap();
        let lt = draft.constant(symbol).unwrap();
        let [a, b] = ["a", "b"].map(|name| {
            let symbol = draft.symbol(name, item).unwrap();
            draft.constant(symbol).unwrap()
        });
        let survey = draft.scope("survey").unwrap();
        for stated in [[b, a], [a, b]] {
            let atom = Literal::positive(draft.apply(lt, &stated).unwrap());
            draft
                .claim(atom, survey, Force::Asserted, SourceRef::new("survey-1"))
                .unwrap();
        }
        let twice = draft.apply(lt, &[a, a]).unwrap();
        draft.query(twice).unwrap();

        let contract = Selection::signed_rules().resolve().unwrap();
        let ceilings = ResourceEnvelope {
            source_units: 64,
            expanded_occurrences: 16,
            steps: 64,
            ..ResourceEnvelope::UNBOUNDED
        };
        let theory = compile(&draft, &contract, &ceilings, &mut Free).unwrap();
        assert_eq!(operands(&theory, Site::Claim(0)), ["b", "a"]);
        assert_eq!(operands(&theory, Site::Claim(1)), ["a", "b"]);
        assert_eq!(operands(&theory, Site::Query(0)), ["a", "a"]);
        assert_eq!(theory.expanded_occurrences(), 12);
        assert_eq!(theory.occurrences().count(), 12);
    }
}
