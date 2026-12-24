// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Admission of a draft.
//!
//! A draft arena is append-only, so a declaration only refers to earlier
//! declarations of its own arena. Each arena is lowered in order with a memo
//! and nothing recurses over the depth of a term or a type.
//!
//! Admission is bounded before it works. The entries of the draft are
//! counted first. Only the terms that a rule, a claim or a query reaches are
//! lowered, and each store operation reserves its steps before it runs. The
//! occurrences of an atom are counted from the size the store already holds
//! before any is recorded.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_contract::{Contract, Negation, ResourceEnvelope};
use entailkit_core::{
    Arena, Bound, Diagnostic, Digest, Domain, HandleError, KeyWriter, Kind, SourcePath,
};
use entailkit_terms::{
    SortId, SymbolId, Term, TermError, TermId, TermStore, Type, TypeId, VariableId,
};

use crate::draft::{
    Force, Literal, Sign, TermDecl, TermRef, TheoryDraft, TypeDecl, TypeRef, VariableRef,
};
use crate::error::{Fragment, TheoryError};
use crate::recursion::recursive_rules;
use crate::theory::{
    Claim, Occurrence, OccurrenceId, Port, PreparedTheory, Query, Rule, Scope, ScopeId, SignedAtom,
    Site,
};

/// The layout version of rule, claim and theory keys.
const VERSION: u8 = 1;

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
    fn extend(self, path: SourcePath) -> SourcePath {
        match self {
            Self::Whole => path,
            Self::Head => path.field("head"),
            Self::Argument(position) => path.field("arguments").index(position),
            Self::Variable => path.field("variable"),
            Self::Body => path.field("body"),
        }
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
/// Admission counts every entry of the draft against
/// `ceilings.source_units` before it reads one. It lowers the signature and
/// the terms that a rule, a claim or a query reaches, and closes each rule
/// over its variables. Each of those operations reserves its steps against
/// `ceilings.steps` first: a symbol or a variable takes one step, an
/// application one more for each argument of the resulting term, a binder
/// one more for each node of its body, and a literal one more for each
/// variable of its rule and each node of its atom. The term occurrences of
/// the rules, claims and queries are counted against
/// `ceilings.expanded_occurrences` before any is recorded.
///
/// A type that no symbol or variable uses and a term that no rule, claim or
/// query reaches are counted as entries, are not checked and are not part
/// of the theory.
///
/// # Errors
///
/// Returns one diagnostic for each faulty part of a declaration, with its
/// path: a handle of another draft, an ill-sorted argument, a wrong arity,
/// a free or repeated variable, a type above the highest order, a symbol
/// declared with two types, a literal the contract does not admit, a
/// recursive rule set, or a ceiling that was reached. An application
/// reports the first of its arguments at fault.
pub fn compile(
    draft: &TheoryDraft,
    contract: &Contract,
    ceilings: &ResourceEnvelope,
) -> Result<PreparedTheory, Vec<Diagnostic<TheoryError>>> {
    let counts = [
        draft.sorts.len(),
        draft.types.len(),
        draft.symbols.len(),
        draft.variables.len(),
        draft.terms.len(),
        draft.scopes.len(),
        draft.rules.len(),
        draft.claims.len(),
        draft.queries.len(),
    ];
    let source_units = counts
        .into_iter()
        .fold(0_u64, |total, count| total.saturating_add(count as u64));
    if source_units > ceilings.source_units {
        return Err(alloc::vec![ceiling(
            "source_units",
            ceilings.source_units,
            source_units
        )]);
    }
    let mut store = TermStore::new();
    let prop = store
        .prop()
        .map_err(|error| alloc::vec![diagnostic(SourcePath::root(), error.into())])?;
    let mut compiler = Compiler {
        draft,
        explicit_negation: contract.selection().negation.contains(&Negation::Explicit),
        ceilings: *ceilings,
        store,
        prop,
        sorts: Vec::new(),
        types: Vec::new(),
        symbols: Vec::new(),
        variables: Vec::new(),
        terms: Vec::new(),
        occurrences: Arena::new(),
        expanded: 0,
        steps: 0,
        diagnostics: Vec::new(),
    };
    compiler.lower_signature();
    compiler.lower_terms();
    let Scopes {
        table: scopes,
        names: scope_names,
        ids: scope_ids,
    } = compiler.lower_scopes();
    let rules = compiler.lower_rules();
    let claims = compiler.lower_claims(&scopes, &scope_ids);
    let queries = compiler.lower_queries();
    compiler.check_whole(&rules);
    if !compiler.diagnostics.is_empty() {
        return Err(compiler.diagnostics);
    }
    let snapshot = compiler
        .snapshot(&scope_names, &rules, &claims)
        .map_err(|error| alloc::vec![diagnostic(SourcePath::root(), error)])?;
    Ok(PreparedTheory {
        terms: compiler.store,
        scopes,
        scope_names,
        rules,
        claims,
        queries,
        query_generation: draft.query_generation(),
        occurrences: compiler.occurrences,
        snapshot,
        contract: contract.identity(),
        source_units,
        expanded_occurrences: compiler.expanded,
    })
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

/// The memo entry at a draft index.
fn slot<T>(memo: &[T], index: u32) -> Option<&T> {
    memo.get(usize::try_from(index).ok()?)
}

/// Marks the draft terms that a rule, a claim or a query reaches.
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
        for literal in rule.body.iter().chain([&rule.head]) {
            mark(&mut reached, literal.atom);
        }
    }
    for (_, claim) in draft.claims.iter() {
        mark(&mut reached, claim.content.atom);
    }
    for (_, query) in draft.queries.iter() {
        mark(&mut reached, query.goal);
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
struct Compiler<'draft> {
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
    occurrences: Arena<Occurrence>,
    /// The occurrences counted against the ceiling.
    expanded: u64,
    /// The steps reserved against the ceiling.
    steps: u64,
    diagnostics: Diagnostics,
}

impl Compiler<'_> {
    fn report(&mut self, path: SourcePath, error: TheoryError) {
        self.diagnostics.push(diagnostic(path, error));
    }

    /// Reserves steps for work about to be done. Once the ceiling is passed
    /// nothing more is reserved, and the caller does none of that work.
    fn reserve(&mut self, cost: u64) -> Result<(), Fault> {
        if self.steps > self.ceilings.steps {
            return Err(Fault::Reported);
        }
        self.steps = self.steps.saturating_add(cost);
        if self.steps > self.ceilings.steps {
            return Err(Fault::Reported);
        }
        Ok(())
    }

    /// Lowers sorts, types, symbols and variables.
    fn lower_signature(&mut self) {
        let draft = self.draft;
        for (_, sort) in draft.sorts.iter() {
            let lowered = self.store.sort(&sort.name).map_err(TheoryError::from);
            self.sorts.push(lowered);
        }
        for (_, ty) in draft.types.iter() {
            let lowered = self.lower_type(ty);
            self.types.push(lowered);
        }
        for (position, (_, symbol)) in (0_u32..).zip(draft.symbols.iter()) {
            let path = SourcePath::root().field("symbols").index(position);
            let lowered = self.declare(path, &symbol.name, symbol.ty, TermStore::symbol);
            self.symbols.push(lowered);
        }
        for (position, (_, variable)) in (0_u32..).zip(draft.variables.iter()) {
            let path = SourcePath::root().field("variables").index(position);
            let lowered = self.declare(path, &variable.name, variable.ty, TermStore::variable);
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
        declare: fn(&mut TermStore, &str, TypeId) -> Result<T, TermError>,
    ) -> Option<T> {
        let ty = match self.resolve_type(ty) {
            Ok(ty) => ty,
            Err(error) => {
                self.report(path.field("type"), error);
                return None;
            }
        };
        match declare(&mut self.store, name, ty) {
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
                self.store
                    .constant(symbol.ok_or(Fault::Reported)?)
                    .map_err(whole)
            }
            TermDecl::Variable(variable) => {
                self.reserve(1)?;
                let variable = self.variable(*variable, Step::Whole)?;
                self.store.free(variable).map_err(whole)
            }
            TermDecl::Apply { head, arguments } => {
                let head = self.part(*head, Step::Head)?;
                let earlier = match self.store.term(head) {
                    Ok(Term::App { arguments, .. }) => arguments.len(),
                    _ => 0,
                };
                let spine = earlier.saturating_add(arguments.len()) as u64;
                self.reserve(spine.saturating_add(1))?;
                let mut lowered = Vec::with_capacity(arguments.len());
                for (position, argument) in (0_u32..).zip(arguments) {
                    lowered.push(self.part(*argument, Step::Argument(position))?);
                }
                self.store
                    .apply(head, &lowered)
                    .map_err(|error| match error {
                        TermError::IllSorted { position, .. } => {
                            Fault::Here(Step::Argument(position), TheoryError::IllSorted)
                        }
                        other => whole(other),
                    })
            }
            TermDecl::Lambda { variable, body } => {
                let variable = self.variable(*variable, Step::Variable)?;
                let body = self.part(*body, Step::Body)?;
                let size = self.store.expanded_size(body).unwrap_or(u64::MAX);
                self.reserve(size.saturating_add(1))?;
                self.store.lambda(variable, body).map_err(whole)
            }
        }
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
        let mut path = path.clone();
        loop {
            match slot(&self.terms, index).cloned().flatten() {
                Some(Ok(term)) => return Some(term),
                Some(Err(Fault::Part(step, part))) => {
                    path = step.extend(path);
                    index = part;
                }
                Some(Err(Fault::Here(step, error))) => {
                    self.report(step.extend(path), error);
                    return None;
                }
                Some(Err(Fault::Reported)) => return None,
                None => {
                    self.report(path, missing(index, self.terms.len()));
                    return None;
                }
            }
        }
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
        let closed = self.close_atom(open, telescope).and_then(|atom| {
            if literal.sign == Sign::Negative && !self.explicit_negation {
                return Err(TheoryError::NegationNotSelected);
            }
            Ok(atom)
        });
        let (term, relation) = match closed {
            Ok(atom) => atom,
            Err(error) => {
                self.report(path, error);
                return None;
            }
        };
        let added = self.store.expanded_size(term).unwrap_or(u64::MAX);
        self.expanded = self.expanded.saturating_add(added);
        if self.over_occurrences() || !self.diagnostics.is_empty() {
            return None;
        }
        match materialize(&self.store, &mut self.occurrences, term, site) {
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

    /// Whether the occurrences counted so far are above the ceiling. A count
    /// that saturated is above every ceiling.
    const fn over_occurrences(&self) -> bool {
        self.expanded > self.ceilings.expanded_occurrences || self.expanded == u64::MAX
    }

    /// Closes an atom over a telescope and returns it with its relation.
    fn close_atom(
        &mut self,
        open: TermId,
        telescope: &[VariableId],
    ) -> Result<(TermId, SymbolId), TheoryError> {
        let term = self.store.close(open, telescope)?;
        if let Some(variable) = self.store.free_variable(term)? {
            let name = self.store.variable_name(variable)?.into();
            return Err(TheoryError::FreeVariable { name });
        }
        let (head, given) = match self.store.term(term)? {
            Term::App { head, arguments } => {
                (*head, u32::try_from(arguments.len()).unwrap_or(u32::MAX))
            }
            _ => (term, 0),
        };
        let ty = self.store.type_of(term)?;
        if ty != self.prop {
            return Err(self.shortfall(ty, given));
        }
        match self.store.term(head)? {
            Term::Const(relation) => Ok((term, *relation)),
            _ => Err(TheoryError::OutsideFragment(Fragment::VariableHead)),
        }
    }

    /// Why a term of this type, with this many arguments given, is not an
    /// atom.
    fn shortfall(&self, ty: TypeId, given: u32) -> TheoryError {
        let mut remaining = 0_u32;
        let mut ty = ty;
        while let Ok(Type::Arrow { result, .. }) = self.store.ty(ty) {
            remaining = remaining.saturating_add(1);
            ty = result;
        }
        if ty == self.prop {
            TheoryError::WrongArity {
                accepted: given.saturating_add(remaining),
                given,
            }
        } else {
            TheoryError::NotProposition
        }
    }

    /// Lowers the draft's scopes. Declarations with one name are one scope.
    fn lower_scopes(&mut self) -> Scopes {
        let draft = self.draft;
        let mut scopes = Arena::new();
        let mut names: BTreeMap<Box<str>, ScopeId> = BTreeMap::new();
        let mut ids = Vec::new();
        for (position, (_, scope)) in (0_u32..).zip(draft.scopes.iter()) {
            let known = names.get(&scope.name).copied();
            let id = known.or_else(|| {
                match scopes.push(Scope {
                    name: scope.name.clone(),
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
        Scopes {
            table: scopes,
            names,
            ids,
        }
    }

    fn lower_rules(&mut self) -> Vec<Rule> {
        let draft = self.draft;
        let mut rules = Vec::new();
        for (position, (_, rule)) in (0_u32..).zip(draft.rules.iter()) {
            let path = SourcePath::root().field("rules").index(position);
            let Some(telescope) = self.telescope(&rule.variables, &path) else {
                continue;
            };
            let mut body = Vec::with_capacity(rule.body.len());
            for (index, literal) in (0_u32..).zip(&rule.body) {
                let site = Site::RuleBody {
                    rule: position,
                    literal: index,
                };
                let at = path.clone().field("body").index(index);
                body.push(self.atom(*literal, &telescope, at, site));
            }
            let site = Site::RuleHead { rule: position };
            let head = self.atom(rule.head, &telescope, path.clone().field("head"), site);
            let body: Option<Vec<SignedAtom>> = body.into_iter().collect();
            let (Some(body), Some(head)) = (body, head) else {
                continue;
            };
            match self.rule(&telescope, body, head) {
                Ok(rule) => rules.push(rule),
                Err(error) => self.report(path, error),
            }
        }
        rules
    }

    /// The store variables of a rule's variable list.
    fn telescope(
        &mut self,
        variables: &[VariableRef],
        path: &SourcePath,
    ) -> Option<Vec<VariableId>> {
        let mut telescope = Vec::with_capacity(variables.len());
        let mut complete = true;
        for (position, reference) in (0_u32..).zip(variables) {
            let at = path.clone().field("variables").index(position);
            match self.variable(*reference, Step::Whole) {
                Ok(variable) if telescope.contains(&variable) => {
                    let name = self
                        .store
                        .variable_name(variable)
                        .unwrap_or_default()
                        .into();
                    self.report(at, TheoryError::RepeatedVariable { name });
                    complete = false;
                }
                Ok(variable) => telescope.push(variable),
                Err(Fault::Here(_, error)) => {
                    self.report(at, error);
                    complete = false;
                }
                Err(Fault::Part(..) | Fault::Reported) => complete = false,
            }
        }
        complete.then_some(telescope)
    }

    /// Assembles a rule and its identity.
    fn rule(
        &self,
        telescope: &[VariableId],
        body: Vec<SignedAtom>,
        head: SignedAtom,
    ) -> Result<Rule, TheoryError> {
        let mut key = KeyWriter::new(Domain::Rule, VERSION);
        let mut variables = Vec::with_capacity(telescope.len());
        key.uint(telescope.len() as u64);
        for variable in telescope {
            let ty = self.store.variable_type(*variable)?;
            key.digest(&self.store.type_digest(ty)?);
            variables.push(ty);
        }
        key.uint(body.len() as u64);
        for literal in body.iter().chain([&head]) {
            key.uint(u64::from(literal.sign == Sign::Negative));
            key.digest(&self.store.digest(literal.term)?);
        }
        Ok(Rule {
            variables: variables.into(),
            body: body.into(),
            head,
            identity: key.finish().digest(),
        })
    }

    fn lower_claims(&mut self, scopes: &Arena<Scope>, ids: &[Option<ScopeId>]) -> Vec<Claim> {
        let draft = self.draft;
        let mut claims = Vec::new();
        for (position, (_, claim)) in (0_u32..).zip(draft.claims.iter()) {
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
            let identity = scopes
                .get(scope)
                .map_err(TheoryError::from)
                .and_then(|scope| {
                    let mut key = KeyWriter::new(Domain::Claim, VERSION);
                    key.uint(u64::from(content.sign == Sign::Negative));
                    key.digest(&self.store.digest(content.term)?);
                    key.text(&scope.name);
                    key.uint(u64::from(claim.force == Force::Quoted));
                    key.text(claim.source.as_str());
                    Ok(key.finish().digest())
                });
            match identity {
                Ok(identity) => claims.push(Claim {
                    content,
                    scope,
                    force: claim.force,
                    source: claim.source.clone(),
                    identity,
                }),
                Err(error) => self.report(path, error),
            }
        }
        claims
    }

    fn lower_queries(&mut self) -> Vec<Query> {
        let draft = self.draft;
        let mut queries = Vec::new();
        for (position, (_, query)) in (0_u32..).zip(draft.queries.iter()) {
            let path = SourcePath::root()
                .field("queries")
                .index(position)
                .field("goal");
            let goal = Literal::positive(query.goal);
            if let Some(atom) = self.atom(goal, &[], path, Site::Query(position)) {
                queries.push(Query {
                    goal: atom.term,
                    relation: atom.relation,
                    occurrence: atom.occurrence,
                });
            }
        }
        queries
    }

    /// Checks that concern the theory as a whole: the step and occurrence
    /// ceilings and recursion.
    fn check_whole(&mut self, rules: &[Rule]) {
        let ceilings = self.ceilings;
        if self.steps > ceilings.steps {
            self.diagnostics
                .push(ceiling("steps", ceilings.steps, self.steps));
        }
        if self.over_occurrences() {
            let limit = ceilings.expanded_occurrences;
            self.diagnostics
                .push(ceiling("expanded_occurrences", limit, self.expanded));
        }
        if !self.diagnostics.is_empty() {
            return;
        }
        for (rule, relation) in recursive_rules(rules) {
            let relation = self.store.symbol_name(relation).unwrap_or_default().into();
            let path = SourcePath::root().field("rules").index(rule);
            self.report(
                path,
                TheoryError::OutsideFragment(Fragment::Recursion { relation }),
            );
        }
    }

    /// The identity of the theory's content: its sorts, symbols, scopes,
    /// rules and claims, each as a sorted set.
    fn snapshot(
        &self,
        scopes: &BTreeMap<Box<str>, ScopeId>,
        rules: &[Rule],
        claims: &[Claim],
    ) -> Result<Digest, TheoryError> {
        let mut sorts = BTreeSet::new();
        for sort in self.sorts.iter().flatten() {
            sorts.insert(self.store.sort_digest(*sort)?);
        }
        let mut symbols = BTreeSet::new();
        for symbol in self.symbols.iter().flatten() {
            symbols.insert(self.store.symbol_digest(*symbol)?);
        }
        let rules: BTreeSet<Digest> = rules.iter().map(|rule| rule.identity).collect();
        let claims: BTreeSet<Digest> = claims.iter().map(|claim| claim.identity).collect();
        let mut key = KeyWriter::new(Domain::Theory, VERSION);
        for section in [&sorts, &symbols, &rules, &claims] {
            key.uint(section.len() as u64);
            for digest in section {
                key.digest(digest);
            }
        }
        key.uint(scopes.len() as u64);
        for name in scopes.keys() {
            key.text(name);
        }
        Ok(key.finish().digest())
    }
}

#[cfg(test)]
mod tests {
    use alloc::string::String;
    use alloc::vec::Vec;

    use entailkit_contract::{ResourceEnvelope, Selection};
    use entailkit_core::SourceRef;
    use entailkit_terms::Term;

    use super::compile;
    use crate::draft::{Force, Literal, TheoryDraft};
    use crate::theory::{Port, PreparedTheory, Site};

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
            source_units: 32,
            expanded_occurrences: 16,
            steps: 64,
        };
        let theory = compile(&draft, &contract, &ceilings).unwrap();
        assert_eq!(operands(&theory, Site::Claim(0)), ["b", "a"]);
        assert_eq!(operands(&theory, Site::Claim(1)), ["a", "b"]);
        assert_eq!(operands(&theory, Site::Query(0)), ["a", "a"]);
        assert_eq!(theory.expanded_occurrences(), 12);
        assert_eq!(theory.occurrences().count(), 12);
    }
}
