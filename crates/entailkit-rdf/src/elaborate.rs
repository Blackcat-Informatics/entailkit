// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Reading a graph into a draft.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_core::{Diagnostic, HandleError, SourcePath};
use entailkit_ir::{
    Force, Literal as Signed, QueryRef, ScopeRef, SymbolRef, TermRef, TheoryDraft, TypeRef,
};

use crate::binding::{Binding, Relation};
use crate::error::GraphError;
use crate::view::{Term, Triple};

/// The fields that lead from a triple to the part of it at fault.
type Part = &'static [&'static str];

/// An error with the part of the triple it is found in.
type Fault = (GraphError, Part);

/// The triple as a whole.
const WHOLE: Part = &[];
/// The subject of a triple.
const SUBJECT: Part = &["subject"];
/// The object of a triple.
const OBJECT: Part = &["object"];
/// The subject and the object of a triple of the graph.
const STATED: [Part; 2] = [SUBJECT, OBJECT];
/// The subject and the object of a triple term that is the object of its
/// triple.
const QUOTED: [Part; 2] = [&["object", "subject"], &["object", "object"]];

/// A subject that can be a reifier: a blank node or an identifier. The two
/// are apart even under one text.
type Node<'a> = (bool, &'a str);

/// What a predicate is bound to.
#[derive(Clone, Copy)]
enum Role<'a> {
    /// The predicate states a relation.
    Relation(Relation<'a>),
    /// The predicate links a reifier to its triple term.
    Reifies,
    /// The predicate annotates a reifier with a scope.
    Scope,
}

/// The reifiers of a graph and the scopes their annotations name.
#[derive(Default)]
struct Noted<'a> {
    reifiers: BTreeSet<Node<'a>>,
    scopes: BTreeMap<Node<'a>, BTreeSet<ScopeRef>>,
}

/// A draft that is being read into, under one binding.
struct Reader<'a, 'd> {
    draft: &'d mut TheoryDraft,
    binding: &'d Binding<'a>,
    /// What each predicate is bound to, or `None` for a predicate with
    /// more than one binding.
    roles: BTreeMap<&'a str, Option<Role<'a>>>,
    /// The scope each identifier names, or `None` for an identifier that
    /// names more than one.
    scopes: BTreeMap<&'a str, Option<ScopeRef>>,
    /// The term of each relation symbol stated so far.
    heads: BTreeMap<SymbolRef, TermRef>,
    /// The constant of each individual stated so far, by its identifier
    /// and its type.
    individuals: BTreeMap<(&'a str, TypeRef), TermRef>,
}

/// Reads a graph into a draft.
///
/// The draft already declares the relation symbols, the types and the
/// scopes that the binding names, and the rules of the theory. Reading adds
/// constants and claims:
///
/// - A triple whose predicate states a relation is a claim asserted in the
///   scope of the graph. Its subject and its object are constants, each
///   named by its identifier.
/// - A reifying triple is a claim about the content of its triple term. The
///   claim is asserted in each scope that an annotation of the reifier
///   names, and in no other scope. A reifier with no scope annotation gives
///   a claim that is quoted in the scope of the graph and is not asserted.
/// - A scope annotation adds no claim of its own.
///
/// A triple term asserts nothing by being a term. Every claim cites the
/// source of the binding. The order of the triples does not change the
/// theory that the draft states. Each reifier of a triple term states a
/// claim, so two reifiers of one triple term state that claim twice.
///
/// An identifier that is read at two types is declared at both. Admission
/// then rejects the draft at that symbol, and its diagnostic names no
/// triple.
///
/// # Errors
///
/// Returns one diagnostic for each triple that is not read, in the order
/// of the graph. Its path is `triples[i]` for the triple at position `i`,
/// with the subject or the object appended when that part is at fault. The
/// causes are the cases of [`GraphError`]. No triple is dropped without a
/// diagnostic. After an error the draft holds the declarations of the
/// triples that were read, and it does not state the graph. A triple at
/// fault adds nothing to the draft, unless its fault is a draft that is
/// full.
pub fn elaborate<'a>(
    draft: &mut TheoryDraft,
    binding: &Binding<'a>,
    triples: &[Triple<'a>],
) -> Result<(), Vec<Diagnostic<GraphError>>> {
    let mut reader = Reader::new(draft, binding);
    let noted = reader.note(triples);
    let mut faults = Vec::new();
    for (index, triple) in triples.iter().enumerate() {
        if let Err(fault) = reader.read(triple, &noted) {
            let position = u32::try_from(index).unwrap_or(u32::MAX);
            let path = SourcePath::root().field("triples").index(position);
            faults.push(report(fault, path));
        }
    }
    if faults.is_empty() {
        Ok(())
    } else {
        Err(faults)
    }
}

/// States the question whether a triple holds.
///
/// The predicate of the triple states a relation, and its subject and its
/// object are identifiers. The query is the one a native caller states for
/// the same atom.
///
/// # Errors
///
/// Returns a diagnostic with the path `question`, with the subject or the
/// object appended when that part is at fault. A question at fault adds
/// nothing to the draft, unless its fault is a draft that is full.
pub fn question<'a>(
    draft: &mut TheoryDraft,
    binding: &Binding<'a>,
    triple: &Triple<'a>,
) -> Result<QueryRef, Diagnostic<GraphError>> {
    let mut reader = Reader::new(draft, binding);
    let path = SourcePath::root().field("question");
    reader.ask(triple).map_err(|fault| report(fault, path))
}

impl<'a, 'd> Reader<'a, 'd> {
    fn new(draft: &'d mut TheoryDraft, binding: &'d Binding<'a>) -> Self {
        let mut roles = BTreeMap::new();
        for &relation in binding.relations {
            bind(&mut roles, relation.predicate, Role::Relation(relation));
        }
        bind(&mut roles, binding.reifies, Role::Reifies);
        bind(&mut roles, binding.scope, Role::Scope);
        let mut scopes = BTreeMap::new();
        for &(name, scope) in binding.scopes {
            bind(&mut scopes, name, scope);
        }
        Self {
            draft,
            binding,
            roles,
            scopes,
            heads: BTreeMap::new(),
            individuals: BTreeMap::new(),
        }
    }

    /// What a predicate is bound to.
    fn role(&self, predicate: &str) -> Result<Role<'a>, GraphError> {
        let (none, several) = (GraphError::Unbound, GraphError::Ambiguous);
        bound(&self.roles, predicate, none, several)
    }

    /// The relation that the predicate of a triple term or of a question
    /// states.
    fn relation(&self, predicate: &str) -> Result<Relation<'a>, GraphError> {
        match self.role(predicate)? {
            Role::Relation(relation) => Ok(relation),
            Role::Reifies | Role::Scope => Err(GraphError::Unbound),
        }
    }

    /// The scope that the object of a scope annotation names.
    fn scope(&self, object: Term<'a>) -> Result<ScopeRef, GraphError> {
        let (none, several) = (GraphError::UnboundScope, GraphError::AmbiguousScope);
        match object {
            Term::Iri(name) => bound(&self.scopes, name, none, several),
            Term::Blank(_) | Term::Literal(_) | Term::Triple(_) => Err(none),
        }
    }

    /// Lists the reifiers of a graph and the scopes of their annotations.
    /// A triple at fault is left for `read` to report.
    fn note(&self, triples: &[Triple<'a>]) -> Noted<'a> {
        let mut noted = Noted::default();
        for triple in triples {
            let Some(reifier) = node(triple.subject) else {
                continue;
            };
            match self.role(triple.predicate) {
                Ok(Role::Reifies) => {
                    noted.reifiers.insert(reifier);
                }
                Ok(Role::Scope) => {
                    if let Ok(scope) = self.scope(triple.object) {
                        noted.scopes.entry(reifier).or_default().insert(scope);
                    }
                }
                Ok(Role::Relation(_)) | Err(_) => {}
            }
        }
        noted
    }

    /// Reads one triple of the graph.
    fn read(&mut self, triple: &Triple<'a>, noted: &Noted<'a>) -> Result<(), Fault> {
        let role = self.role(triple.predicate);
        match role.map_err(|error| (error, WHOLE))? {
            Role::Relation(relation) => {
                let atom = self.atom(relation, triple, STATED)?;
                self.claim(atom, self.binding.graph, Force::Asserted)
            }
            Role::Reifies => {
                let reifier = node(triple.subject).ok_or((GraphError::Term, SUBJECT))?;
                let Term::Triple(stated) = triple.object else {
                    return Err((GraphError::NotTripleTerm, OBJECT));
                };
                let relation = self.relation(stated.predicate);
                let relation = relation.map_err(|error| (error, OBJECT))?;
                let atom = self.atom(relation, stated, QUOTED)?;
                let Some(scopes) = noted.scopes.get(&reifier) else {
                    return self.claim(atom, self.binding.graph, Force::Quoted);
                };
                for &scope in scopes {
                    self.claim(atom, scope, Force::Asserted)?;
                }
                Ok(())
            }
            Role::Scope => {
                let reifier = node(triple.subject).ok_or((GraphError::Term, SUBJECT))?;
                self.scope(triple.object).map_err(|error| (error, OBJECT))?;
                if noted.reifiers.contains(&reifier) {
                    Ok(())
                } else {
                    Err((GraphError::NotReifier, SUBJECT))
                }
            }
        }
    }

    /// States the query for the atom of a triple.
    fn ask(&mut self, triple: &Triple<'a>) -> Result<QueryRef, Fault> {
        let relation = self.relation(triple.predicate);
        let relation = relation.map_err(|error| (error, WHOLE))?;
        let atom = self.atom(relation, triple, STATED)?;
        self.draft.query(atom).map_err(full)
    }

    /// The atom that a triple states under a relation. A fault of the
    /// subject or of the object is found in the matching part, and it is
    /// found before the draft gains a declaration.
    fn atom(
        &mut self,
        relation: Relation<'a>,
        triple: &Triple<'a>,
        [subject, object]: [Part; 2],
    ) -> Result<TermRef, Fault> {
        let left = named(triple.subject).ok_or((GraphError::Term, subject))?;
        let right = named(triple.object).ok_or((GraphError::Term, object))?;
        let left = self.individual(left, relation.subject)?;
        let right = self.individual(right, relation.object)?;
        let head = self.head(relation.symbol)?;
        self.draft.apply(head, &[left, right]).map_err(full)
    }

    /// The term of a relation symbol. It is stated once.
    fn head(&mut self, symbol: SymbolRef) -> Result<TermRef, Fault> {
        if let Some(&known) = self.heads.get(&symbol) {
            return Ok(known);
        }
        let head = self.draft.constant(symbol).map_err(full)?;
        self.heads.insert(symbol, head);
        Ok(head)
    }

    /// The constant of the individual that an identifier names. It is
    /// stated once for each type it is read at.
    fn individual(&mut self, name: &'a str, ty: TypeRef) -> Result<TermRef, Fault> {
        if let Some(&known) = self.individuals.get(&(name, ty)) {
            return Ok(known);
        }
        let symbol = self.draft.symbol(name, ty).map_err(full)?;
        let constant = self.draft.constant(symbol).map_err(full)?;
        self.individuals.insert((name, ty), constant);
        Ok(constant)
    }

    /// States a claim that supports an atom and cites the source of the
    /// binding.
    fn claim(&mut self, atom: TermRef, scope: ScopeRef, force: Force) -> Result<(), Fault> {
        let source = self.binding.source.clone();
        let content = Signed::positive(atom);
        self.draft
            .claim(content, scope, force, source)
            .map_err(full)
    }
}

/// The diagnostic of a fault of the part of the input at `path`.
fn report((error, part): Fault, path: SourcePath) -> Diagnostic<GraphError> {
    let path = part.iter().fold(path, |path, &field| path.field(field));
    Diagnostic::new(error.kind(), path, error)
}

/// The fault of a draft that is full.
fn full(error: HandleError) -> Fault {
    (GraphError::Draft(error), WHOLE)
}

/// Binds a name to a value. A name bound twice is bound to nothing.
fn bind<'a, V>(bindings: &mut BTreeMap<&'a str, Option<V>>, name: &'a str, value: V) {
    bindings
        .entry(name)
        .and_modify(|slot| *slot = None)
        .or_insert(Some(value));
}

/// The one value a name is bound to. Returns `none` for a name with no
/// binding and `several` for a name with more than one.
fn bound<V: Copy>(
    bindings: &BTreeMap<&str, Option<V>>,
    name: &str,
    none: GraphError,
    several: GraphError,
) -> Result<V, GraphError> {
    match bindings.get(name) {
        None => Err(none),
        Some(None) => Err(several),
        Some(Some(value)) => Ok(*value),
    }
}

/// The identifier of a term that names an individual.
const fn named(term: Term<'_>) -> Option<&str> {
    match term {
        Term::Iri(name) => Some(name),
        Term::Blank(_) | Term::Literal(_) | Term::Triple(_) => None,
    }
}

/// The node of a term that can be a reifier.
const fn node(term: Term<'_>) -> Option<Node<'_>> {
    match term {
        Term::Iri(name) => Some((false, name)),
        Term::Blank(label) => Some((true, label)),
        Term::Literal(_) | Term::Triple(_) => None,
    }
}
