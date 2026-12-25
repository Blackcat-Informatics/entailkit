// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The two families of the tuning split, stated through the facade.

use std::collections::BTreeSet;

use entailkit::{
    Engine, Envelopes, EpistemicEnvelope, Force, HandleError, Literal, QueryRef, Rejection,
    Request, ResourceEnvelope, Selection, SourceRef, TermRef, TheoryDraft, ValueEnvelope,
};

/// The scope that holds the claim.
pub(crate) const CLAIMED: &str = "a";
/// The empty scope read after the withdrawal.
pub(crate) const EMPTY: &str = "c";

/// A family of the tuning split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Family {
    /// One claim and a chain of rules of one body atom.
    Chain,
    /// One claim, rules that fan out from it and one rule that joins them.
    Fanout,
}

impl Family {
    /// The name on the command line and in the output.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Chain => "chain",
            Self::Fanout => "fanout",
        }
    }
}

/// The declarations of one theory and the query they ask.
#[derive(Debug)]
pub(crate) struct Stated {
    draft: TheoryDraft,
    question: QueryRef,
}

/// A proposition of the draft.
fn proposition(draft: &mut TheoryDraft, name: &str) -> Result<TermRef, HandleError> {
    let ty = draft.prop()?;
    let symbol = draft.symbol(name, ty)?;
    draft.constant(symbol)
}

/// States that `head` holds when every atom of `body` does.
fn law(draft: &mut TheoryDraft, body: &[TermRef], head: TermRef) -> Result<(), HandleError> {
    let body: Vec<Literal> = body.iter().copied().map(Literal::positive).collect();
    draft.rule(&[], &body, Literal::positive(head))?;
    Ok(())
}

impl Stated {
    /// States the theory of a family at a size.
    pub(crate) fn new(family: Family, size: u32) -> Result<Self, HandleError> {
        let mut draft = TheoryDraft::new();
        let (claimed, goal) = match family {
            Family::Chain => {
                let first = proposition(&mut draft, "p0")?;
                let mut last = first;
                for number in 1..=size {
                    let next = proposition(&mut draft, &format!("p{number}"))?;
                    law(&mut draft, &[last], next)?;
                    last = next;
                }
                (first, last)
            }
            Family::Fanout => {
                let source = proposition(&mut draft, "p")?;
                let mut branches = Vec::new();
                for number in 1..=size {
                    let branch = proposition(&mut draft, &format!("q{number}"))?;
                    law(&mut draft, &[source], branch)?;
                    branches.push(branch);
                }
                let goal = proposition(&mut draft, "r")?;
                law(&mut draft, &branches, goal)?;
                (source, goal)
            }
        };
        let scope = draft.scope(CLAIMED)?;
        draft.scope(EMPTY)?;
        let source = SourceRef::new(CLAIMED);
        draft.claim(Literal::positive(claimed), scope, Force::Asserted, source)?;
        let question = draft.query(goal)?;
        Ok(Self { draft, question })
    }

    /// The theory as the engine admits it.
    pub(crate) fn prepare(&self, engine: &Engine) -> Result<entailkit::PreparedTheory, Rejection> {
        engine.prepare(&self.draft, &Selection::signed_rules())
    }

    /// The question asked while reading one scope under a step ceiling.
    pub(crate) fn request(&self, scope: &str, steps: u64) -> Request {
        Request {
            question: self.question,
            scope: scope.into(),
            contract: Selection::signed_rules(),
            envelopes: Envelopes {
                resource: resource(steps),
                epistemic: EpistemicEnvelope {
                    scopes: BTreeSet::from([scope.into()]),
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
