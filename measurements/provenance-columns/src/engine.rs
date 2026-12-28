// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The shipped engine on one input, through the facade, and the kernel.

use std::collections::{BTreeMap, BTreeSet};

use entailkit::{
    Body, Cancellation, Continuation, Engine, Envelopes, EpistemicEnvelope, Evidence, Explanation,
    Force, HostGrant, Literal, Mismatch, PreparedTheory, QueryRef, Report, Request,
    ResourceEnvelope, ScopeGrant, ScopeId, Selection, SourceRef, Stop, SymbolId, TermId, TermRef,
    TheoryDraft, TypeRef, ValueEnvelope,
};
use entailkit_core::Quantity;
use entailkit_evidence::Meter;
use entailkit_kernel::{Inputs, Refusal, check};

use crate::input::{Atom, Input};
use crate::program::{Program, definite};
use crate::tally::{Spent, text};

/// A step ceiling that no input reaches.
const OPEN: u64 = 1 << 60;

/// One input as the engine admitted it.
#[derive(Debug)]
pub(crate) struct Case {
    engine: Engine,
    pub(crate) theory: PreparedTheory,
    questions: BTreeMap<Atom, QueryRef>,
    /// The term of each constant that a claim names.
    constants: BTreeMap<usize, TermId>,
    relations: BTreeMap<&'static str, SymbolId>,
    scopes: [ScopeId; 2],
}

/// A meter that counts and refuses nothing.
#[derive(Debug, Default)]
struct Counter(u64);

impl Meter for Counter {
    fn reserve(&mut self, steps: u64) -> Result<(), Stop> {
        self.0 += steps;
        Ok(())
    }

    fn hold(&mut self, _: Quantity, _: u64) -> Result<(), Stop> {
        Ok(())
    }

    fn release(&mut self, _: Quantity, _: u64) {}
}

/// States the declarations of an input as a draft.
struct Statement {
    draft: TheoryDraft,
    /// The type of every constant and variable.
    node: TypeRef,
    relations: BTreeMap<&'static str, TermRef>,
}

impl Statement {
    /// Declares the relations of the rules and the constants.
    fn new(input: &Input) -> Spent<(Self, Vec<TermRef>)> {
        let mut draft = TheoryDraft::new();
        let sort = draft.sort("node").map_err(text)?;
        let node = draft.base(sort).map_err(text)?;
        let atoms = input
            .laws
            .iter()
            .flat_map(|law| law.body.iter().chain([&law.head]));
        let mut relations = BTreeMap::new();
        for atom in atoms {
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

    /// States that an atom holds. Its arguments are numbers of `terms`.
    fn literal(&mut self, atom: &Atom, terms: &[TermRef]) -> Spent<Literal> {
        let head = self.relations.get(atom.relation).ok_or("no relation")?;
        let arguments = atom.arguments.iter().map(|&at| terms[at]);
        let arguments: Vec<TermRef> = arguments.collect();
        let holds = self.draft.apply(*head, &arguments);
        holds.map(Literal::positive).map_err(text)
    }

    /// States the rules of an input.
    fn laws(&mut self, input: &Input) -> Spent<()> {
        for law in &input.laws {
            let (mut variables, mut terms) = (Vec::new(), Vec::new());
            for number in 0..law.variables {
                let name = format!("v{number}");
                let variable = self.draft.variable(&name, self.node).map_err(text)?;
                terms.push(self.draft.reference(variable).map_err(text)?);
                variables.push(variable);
            }
            let mut body = Vec::new();
            for literal in &law.body {
                body.push(self.literal(literal, &terms)?);
            }
            let head = self.literal(&law.head, &terms)?;
            self.draft.rule(&variables, &body, head).map_err(text)?;
        }
        Ok(())
    }
}

impl Case {
    /// Prepares the theory of an input with some questions.
    pub(crate) fn new(input: &Input, questions: &[Atom]) -> Spent<Self> {
        let (mut statement, constants) = Statement::new(input)?;
        statement.laws(input)?;
        let survey = statement.draft.scope("survey").map_err(text)?;
        let audit = statement.draft.scope("audit").map_err(text)?;
        for claim in &input.claims {
            let content = statement.literal(&claim.content, &constants)?;
            let scope = if claim.audit { audit } else { survey };
            let source = SourceRef::new("input");
            let draft = &mut statement.draft;
            draft
                .claim(content, scope, Force::Asserted, source)
                .map_err(text)?;
        }
        let mut asked = BTreeMap::new();
        for question in questions {
            let goal = statement.literal(question, &constants)?;
            asked.insert(
                question.clone(),
                statement.draft.query(goal.atom).map_err(text)?,
            );
        }
        let engine = Engine::new(HostGrant {
            resource: resource(),
            scopes: ScopeGrant::Any,
        });
        let prepared = engine.prepare(&statement.draft, &Selection::signed_rules());
        let theory = prepared.map_err(text)?;
        let mut constants = BTreeMap::new();
        for (stated, claim) in input.claims.iter().zip(theory.claims()) {
            let terms = theory.arguments(claim.content.term).map_err(text)?;
            let named = stated.content.arguments.iter().copied();
            constants.extend(named.zip(terms.iter().copied()));
        }
        let mut relations = BTreeMap::new();
        for (law, rule) in input.laws.iter().zip(theory.rules()) {
            let literals = law.body.iter().zip(&rule.body);
            for (atom, literal) in literals.chain([(&law.head, definite(rule)?)]) {
                relations.insert(atom.relation, literal.relation);
            }
        }
        let scope = |name| theory.scope(name).ok_or_else(|| "no scope".to_string());
        Ok(Self {
            scopes: [scope("survey")?, scope("audit")?],
            engine,
            questions: asked,
            constants,
            relations,
            theory,
        })
    }

    /// The scopes selected before the withdrawal, when `audit` holds, and
    /// after it.
    pub(crate) fn scopes(&self, audit: bool) -> &[ScopeId] {
        &self.scopes[..if audit { 2 } else { 1 }]
    }

    /// The relation and the row of an atom, or `None` when no claim names
    /// one of its constants, which leaves it without a derivation.
    pub(crate) fn row(&self, program: &Program, atom: &Atom) -> Spent<Option<(usize, Vec<u32>)>> {
        let relation = self.relations.get(atom.relation).ok_or("no relation")?;
        let node = program.node(*relation)?;
        let terms = atom
            .arguments
            .iter()
            .map(|at| self.constants.get(at).copied());
        let terms: Option<Vec<TermId>> = terms.collect();
        Ok(terms
            .and_then(|terms| program.row(&terms))
            .map(|row| (node, row)))
    }

    /// The constants the claims name.
    pub(crate) fn constants(&self) -> Vec<TermId> {
        self.constants.values().copied().collect()
    }

    /// The handle of a question.
    fn question(&self, atom: &Atom) -> Spent<QueryRef> {
        let question = self.questions.get(atom).copied();
        question.ok_or_else(|| format!("{atom} is no question"))
    }

    /// A question under the scopes before or after the withdrawal.
    fn request(&self, atom: &Atom, audit: bool) -> Spent<Request> {
        let names: &[&str] = if audit {
            &["survey", "audit"]
        } else {
            &["survey"]
        };
        Ok(Request {
            question: self.question(atom)?,
            scope: "survey".into(),
            contract: Selection::signed_rules(),
            envelopes: Envelopes {
                resource: resource(),
                epistemic: EpistemicEnvelope {
                    scopes: names
                        .iter()
                        .map(|&name| name.into())
                        .collect::<BTreeSet<_>>(),
                },
                value: ValueEnvelope::default(),
            },
        })
    }

    /// Runs one attempt that keeps its derivation.
    pub(crate) fn investigate(&self, atom: &Atom, audit: bool) -> Spent<Report> {
        let request = self.request(atom, audit)?;
        Ok(self
            .engine
            .investigate(&self.theory, &request, &Cancellation::new()))
    }

    /// Continues an attempt under the scopes after the withdrawal.
    pub(crate) fn resume(&self, atom: &Atom, held: Continuation) -> Spent<Report> {
        let request = self.request(atom, false)?;
        Ok(self
            .engine
            .resume(&self.theory, &request, held, &Cancellation::new()))
    }

    /// Asks the engine for a derivation of least height.
    pub(crate) fn explain(
        &self,
        atom: &Atom,
        audit: bool,
        held: Option<Continuation>,
    ) -> Spent<Report> {
        let request = self.request(atom, audit)?;
        Ok(self
            .engine
            .explain(&self.theory, &request, held, &Cancellation::new()))
    }

    /// Checks an explanation of a question with the kernel. The answer is
    /// the height the kernel establishes with the steps it takes, or the
    /// obligation the explanation fails.
    pub(crate) fn check(
        &self,
        atom: &Atom,
        audit: bool,
        explanation: Explanation,
    ) -> Spent<Result<(u32, u64), Mismatch>> {
        let inputs = Inputs {
            theory: &self.theory,
            question: *self.theory.query(self.question(atom)?).map_err(text)?,
            premises: self.scopes(audit),
        };
        let evidence = Evidence {
            snapshot: self.theory.snapshot(),
            body: Body::Explanation(explanation),
        };
        let mut counter = Counter::default();
        match check(&inputs, &evidence, &mut counter) {
            Ok(judgment) if judgment.supported() == Some(true) => {
                let height = judgment.height().ok_or("a judgment without a height")?;
                Ok(Ok((height, counter.0)))
            }
            Err(Refusal::Mismatch(mismatch)) => Ok(Err(mismatch)),
            other => Err(text(other)),
        }
    }
}

/// The explanation a report holds, or `None` when the question does not
/// follow.
pub(crate) fn explained(report: Report) -> Spent<Option<Explanation>> {
    match report.proof.map(|evidence| evidence.body) {
        Some(Body::Explanation(explanation)) => Ok(Some(explanation)),
        None if report.countermodel.is_some() => Ok(None),
        _ => Err(format!("no answer: {:?}", report.evaluation)),
    }
}

/// The resource envelope that no input exhausts.
const fn resource() -> ResourceEnvelope {
    ResourceEnvelope {
        source_units: OPEN,
        expanded_occurrences: OPEN,
        steps: OPEN,
        ..ResourceEnvelope::UNBOUNDED
    }
}
