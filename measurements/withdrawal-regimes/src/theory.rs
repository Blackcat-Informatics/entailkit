// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A source stated through the facade, with its two scopes.

use std::collections::{BTreeMap, BTreeSet};

use entailkit::{
    Engine, Envelopes, EpistemicEnvelope, Force, HandleError, Literal, QueryRef, Rejection,
    Request, ResourceEnvelope, Selection, SourceRef, TermRef, TheoryDraft, TypeRef, ValueEnvelope,
};

use crate::source::{Atom, KEPT, Source, WITHDRAWN};

/// The declarations of one theory and the query they ask.
#[derive(Debug)]
pub(crate) struct Stated {
    draft: TheoryDraft,
    question: QueryRef,
}

/// The symbols of a draft. A relation and a constant of one name are two
/// symbols, told apart by a prefix that no name of a source can hold.
struct Symbols<'text> {
    relations: BTreeMap<&'text str, TermRef>,
    constants: BTreeMap<&'text str, TermRef>,
    /// The type of every constant and variable.
    thing: TypeRef,
}

impl<'text> Symbols<'text> {
    /// Declares each relation with its type.
    fn new(
        draft: &mut TheoryDraft,
        unary: &BTreeMap<&'text str, bool>,
    ) -> Result<Self, HandleError> {
        let sort = draft.sort("thing")?;
        let thing = draft.base(sort)?;
        let prop = draft.prop()?;
        let predicate = draft.arrow(thing, prop)?;
        let mut relations = BTreeMap::new();
        for (&relation, &takes) in unary {
            let ty = if takes { predicate } else { prop };
            let symbol = draft.symbol(&format!("r:{relation}"), ty)?;
            relations.insert(relation, draft.constant(symbol)?);
        }
        Ok(Self {
            relations,
            constants: BTreeMap::new(),
            thing,
        })
    }

    /// The constant of a name.
    fn constant(
        &mut self,
        draft: &mut TheoryDraft,
        name: &'text str,
    ) -> Result<TermRef, HandleError> {
        if let Some(&term) = self.constants.get(name) {
            return Ok(term);
        }
        let symbol = draft.symbol(&format!("c:{name}"), self.thing)?;
        let term = draft.constant(symbol)?;
        self.constants.insert(name, term);
        Ok(term)
    }

    /// A relation applied to an argument, or to none.
    fn applied(
        &self,
        draft: &mut TheoryDraft,
        relation: &str,
        argument: Option<TermRef>,
    ) -> Result<TermRef, String> {
        let head = *self
            .relations
            .get(relation)
            .ok_or_else(|| format!("`{relation}` is not declared"))?;
        match argument {
            Some(argument) => draft.apply(head, &[argument]).map_err(fault),
            None => Ok(head),
        }
    }

    /// An atom of a claim or of the question.
    fn atom(&mut self, draft: &mut TheoryDraft, atom: &Atom<'text>) -> Result<TermRef, String> {
        let argument = match atom.constant {
            Some(name) => Some(self.constant(draft, name).map_err(fault)?),
            None => None,
        };
        self.applied(draft, atom.relation, argument)
    }
}

/// A fault of the draft as a message.
fn fault(error: HandleError) -> String {
    format!("draft: {error:?}")
}

/// States the rules, each with its own variable.
fn rules(
    draft: &mut TheoryDraft,
    symbols: &Symbols<'_>,
    source: &Source<'_>,
) -> Result<(), String> {
    for rule in &source.rules {
        let takes = source.unary.get(rule.head).copied().unwrap_or(false);
        let (variables, argument) = if takes {
            let variable = draft.variable("x", symbols.thing).map_err(fault)?;
            let reference = draft.reference(variable).map_err(fault)?;
            (vec![variable], Some(reference))
        } else {
            (Vec::new(), None)
        };
        let mut body = Vec::with_capacity(rule.body.len());
        for relation in &rule.body {
            body.push(Literal::positive(
                symbols.applied(draft, relation, argument)?,
            ));
        }
        let head = Literal::positive(symbols.applied(draft, rule.head, argument)?);
        draft.rule(&variables, &body, head).map_err(fault)?;
    }
    Ok(())
}

impl Stated {
    /// A theory that is stated already, and its question.
    pub(crate) const fn of(draft: TheoryDraft, question: QueryRef) -> Self {
        Self { draft, question }
    }

    /// States the theory of a source.
    pub(crate) fn new(source: &Source<'_>) -> Result<Self, String> {
        let mut draft = TheoryDraft::new();
        let mut symbols = Symbols::new(&mut draft, &source.unary).map_err(fault)?;
        rules(&mut draft, &symbols, source)?;
        let kept = draft.scope(KEPT).map_err(fault)?;
        let withdrawn = draft.scope(WITHDRAWN).map_err(fault)?;
        for claim in &source.claims {
            let content = Literal::positive(symbols.atom(&mut draft, &claim.atom)?);
            let scope = if claim.scope == KEPT { kept } else { withdrawn };
            let origin = SourceRef::new(claim.scope);
            draft
                .claim(content, scope, Force::Asserted, origin)
                .map_err(fault)?;
        }
        let goal = symbols.atom(&mut draft, &source.question)?;
        let question = draft.query(goal).map_err(fault)?;
        Ok(Self { draft, question })
    }

    /// The theory as the engine admits it.
    pub(crate) fn prepare(&self, engine: &Engine) -> Result<entailkit::PreparedTheory, Rejection> {
        engine.prepare(&self.draft, &Selection::signed_rules())
    }

    /// The question asked while reading these scopes under a step ceiling.
    /// The first of them is the scope of the request.
    pub(crate) fn request(&self, scopes: &[&str], steps: u64) -> Request {
        Request {
            question: self.question,
            scope: scopes.first().copied().unwrap_or_default().into(),
            contract: Selection::signed_rules(),
            envelopes: Envelopes {
                resource: resource(steps),
                epistemic: EpistemicEnvelope {
                    scopes: scopes
                        .iter()
                        .map(|&scope| scope.into())
                        .collect::<BTreeSet<_>>(),
                },
                value: ValueEnvelope::default(),
            },
        }
    }
}

/// The ceilings with this step ceiling. No input reaches the others.
pub(crate) const fn resource(steps: u64) -> ResourceEnvelope {
    ResourceEnvelope {
        source_units: u64::MAX,
        expanded_occurrences: u64::MAX,
        steps,
    }
}
