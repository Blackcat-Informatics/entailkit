// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The shipped engine on one input, through the facade.

use std::any::type_name;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use entailkit::{
    Body, Cancellation, Derivation, Engine, Envelopes, EpistemicEnvelope, Evidence, Force,
    HostGrant, Literal, Mismatch, PreparedTheory, QueryRef, Report, Request, ResourceEnvelope,
    ScopeGrant, Selection, SourceRef, Step, Stop, TermId, TermRef, TheoryDraft, TypeRef,
    Unverified, ValueEnvelope,
};

use crate::input::{Atom, Input};

/// The scope that holds every claim and the question.
const SCOPE: &str = "input";
/// A step ceiling that no input reaches.
const OPEN: u64 = 1 << 60;

/// An unexpected failure as text, with the type that reports it.
pub(crate) fn text<E: Debug>(error: E) -> String {
    let source = type_name::<E>();
    format!("{source}: {error:?}")
}

/// One input as the engine admitted it.
#[derive(Debug)]
pub(crate) struct Case {
    engine: Engine,
    pub(crate) theory: PreparedTheory,
    question: QueryRef,
}

/// What an attempt that supports the question returned.
#[derive(Debug)]
pub(crate) struct Answer {
    /// The steps of the attempt without the steps of checking its own
    /// evidence.
    pub(crate) evaluation: u64,
    /// The steps of the derivation of the question.
    pub(crate) candidate: Vec<Step>,
}

/// States the declarations of an input as a draft.
struct Statement {
    draft: TheoryDraft,
    /// The type of every constant and variable.
    node: TypeRef,
    relations: BTreeMap<&'static str, TermRef>,
}

impl Statement {
    /// Declares each relation the claims and the rules use.
    fn new(input: &Input) -> Result<(Self, Vec<TermRef>), String> {
        let mut draft = TheoryDraft::new();
        let sort = draft.sort("node").map_err(text)?;
        let node = draft.base(sort).map_err(text)?;
        let used = input.laws.iter().flat_map(|law| &law.body);
        let heads = input.laws.iter().map(|law| &law.head);
        let mut relations = BTreeMap::new();
        for atom in used.chain(heads) {
            if !relations.contains_key(atom.relation) {
                let mut ty = draft.prop().map_err(text)?;
                for _ in &atom.arguments {
                    ty = draft.arrow(node, ty).map_err(text)?;
                }
                let symbol = draft.symbol(atom.relation, ty).map_err(text)?;
                relations.insert(atom.relation, draft.constant(symbol).map_err(text)?);
            }
        }
        let mut constants = Vec::with_capacity(input.constants);
        for number in 0..input.constants {
            let symbol = draft.symbol(&format!("c{number}"), node).map_err(text)?;
            constants.push(draft.constant(symbol).map_err(text)?);
        }
        let statement = Self {
            draft,
            node,
            relations,
        };
        Ok((statement, constants))
    }

    /// States an atom whose arguments are numbers of `terms`.
    fn atom(&mut self, atom: &Atom, terms: &[TermRef]) -> Result<TermRef, String> {
        let head = self.relations.get(atom.relation).ok_or("no relation")?;
        let arguments: Vec<TermRef> = atom.arguments.iter().map(|&at| terms[at]).collect();
        self.draft.apply(*head, &arguments).map_err(text)
    }

    /// States the rules of an input.
    fn laws(&mut self, input: &Input) -> Result<(), String> {
        for law in &input.laws {
            let mut variables = Vec::new();
            let mut terms = Vec::new();
            for number in 0..law.variables {
                let name = format!("v{number}");
                let variable = self.draft.variable(&name, self.node).map_err(text)?;
                terms.push(self.draft.reference(variable).map_err(text)?);
                variables.push(variable);
            }
            let mut body = Vec::new();
            for literal in &law.body {
                body.push(Literal::positive(self.atom(literal, &terms)?));
            }
            let head = Literal::positive(self.atom(&law.head, &terms)?);
            self.draft.rule(&variables, &body, head).map_err(text)?;
        }
        Ok(())
    }
}

impl Case {
    /// Prepares the theory of an input.
    pub(crate) fn new(input: &Input) -> Result<Self, String> {
        let (mut statement, constants) = Statement::new(input)?;
        statement.laws(input)?;
        let scope = statement.draft.scope(SCOPE).map_err(text)?;
        for claim in &input.claims {
            let content = Literal::positive(statement.atom(claim, &constants)?);
            let source = SourceRef::new("input");
            statement
                .draft
                .claim(content, scope, Force::Asserted, source)
                .map_err(text)?;
        }
        let goal = statement.atom(&input.question, &constants)?;
        let question = statement.draft.query(goal).map_err(text)?;
        let engine = Engine::new(HostGrant {
            resource: resource(OPEN),
            scopes: ScopeGrant::Any,
        });
        let theory = engine
            .prepare(&statement.draft, &Selection::signed_rules())
            .map_err(text)?;
        Ok(Self {
            engine,
            theory,
            question,
        })
    }

    /// The question under a step ceiling.
    fn asked(&self, steps: u64) -> Request {
        Request {
            question: self.question,
            scope: SCOPE.into(),
            contract: Selection::signed_rules(),
            envelopes: Envelopes {
                resource: resource(steps),
                epistemic: EpistemicEnvelope {
                    scopes: BTreeSet::from([SCOPE.into()]),
                },
                value: ValueEnvelope::default(),
            },
        }
    }

    /// Runs one attempt.
    pub(crate) fn attempt(&self) -> Report {
        self.engine
            .investigate(&self.theory, &self.asked(OPEN), &Cancellation::new())
    }

    /// Runs one attempt that must support the question with a derivation.
    pub(crate) fn answer(&self) -> Result<Answer, String> {
        let report = self.attempt();
        let mut evaluation = report.attempt.ok_or("no attempt ran")?.work.steps;
        let pieces = [&report.proof, &report.counterproof, &report.countermodel];
        for evidence in pieces.into_iter().flatten() {
            let own = self.checking_steps(evidence)?;
            evaluation = evaluation
                .checked_sub(own)
                .ok_or("a check above its attempt")?;
        }
        match report.proof.map(|evidence| evidence.body) {
            Some(Body::Derivation(derivation)) => Ok(Answer {
                evaluation,
                candidate: derivation.steps.into_vec(),
            }),
            _ => Err(format!("no derivation: {:?}", report.evaluation)),
        }
    }

    /// The evidence that proposes these steps.
    pub(crate) fn evidence(&self, steps: Vec<Step>) -> Evidence {
        Evidence {
            snapshot: self.theory.snapshot(),
            body: Body::Derivation(Derivation {
                steps: steps.into(),
            }),
        }
    }

    /// Checks a derivation with the kernel. `None` means that it concludes
    /// the question, and a mismatch is the obligation it fails.
    pub(crate) fn refusal(&self, evidence: &Evidence) -> Result<Option<Mismatch>, String> {
        match self
            .engine
            .verify(&self.theory, &self.asked(OPEN), evidence)
        {
            Ok(judgment) if judgment.supported() == Some(true) => Ok(None),
            Err(Unverified::Mismatch(mismatch)) => Ok(Some(mismatch)),
            other => Err(text(other)),
        }
    }

    /// The steps of checking evidence the kernel accepts: the least step
    /// ceiling under which the check passes. A check that stops names the
    /// total it asked for, which is at most that ceiling.
    pub(crate) fn checking_steps(&self, evidence: &Evidence) -> Result<u64, String> {
        let mut least = 1_u64;
        let mut passed = None;
        while passed != Some(least) {
            let ceiling = passed.map_or(least * 2, |passed| least.midpoint(passed));
            let request = self.asked(ceiling);
            match self.engine.verify(&self.theory, &request, evidence) {
                Ok(_) => passed = Some(ceiling),
                Err(Unverified::Stopped(Stop::BudgetExhausted(bound))) => least = bound.observed,
                Err(other) => return Err(text(other)),
            }
        }
        Ok(least)
    }

    /// The scope lookups of the kernel over these steps: one for each claim
    /// step that is in range and asserted.
    pub(crate) fn scope_lookups(&self, steps: &[Step]) -> u64 {
        let claims = self.theory.claims();
        let looked_up = steps.iter().filter(|step| match step {
            Step::Claim(claim) => claims
                .get(*claim as usize)
                .is_some_and(|claim| claim.force == Force::Asserted),
            Step::Rule { .. } => false,
        });
        looked_up.count() as u64
    }

    /// The atom asked about.
    pub(crate) fn goal(&self) -> Result<TermId, String> {
        let query = self.theory.query(self.question).map_err(text)?;
        Ok(query.goal)
    }

    /// The constants of the claims.
    pub(crate) fn constants(&self) -> Result<BTreeSet<TermId>, String> {
        let mut constants = BTreeSet::new();
        for claim in self.theory.claims() {
            constants.extend(self.theory.arguments(claim.content.term).map_err(text)?);
        }
        Ok(constants)
    }
}

/// The ceilings of a request with this step ceiling. No input reaches the
/// others.
const fn resource(steps: u64) -> ResourceEnvelope {
    ResourceEnvelope {
        source_units: OPEN,
        expanded_occurrences: OPEN,
        steps,
        ..ResourceEnvelope::UNBOUNDED
    }
}
