// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Search for evidence about one question of signed rules.
//!
//! [`evaluate`] reads the selected asserted claims and the rules the
//! question depends on, and derives every literal of those relations that
//! follows. It proposes a derivation for each sign the question follows
//! with, and one interpretation for the signs it does not follow with. It
//! decides nothing: the engine reports only what the checker accepts.
//!
//! A prepared theory has no recursive rule set, so each signed relation is
//! derived once, after the relations its rules read. Every loop reserves
//! its steps before it takes them, or handles an entry that was charged
//! when it was built.
//!
//! Claims and rules are read in the order of their identities, and the
//! facts of a relation in the order of the digests of their terms. The
//! proposals, the order of their parts and the steps a completed attempt
//! takes therefore follow the content of the theory and not the order in
//! which it was declared.

use alloc::boxed::Box;
use alloc::collections::btree_map::Entry;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::Digest;
use entailkit_evidence::{
    Body, Derivation, Interpretation, Meter, Mismatch, Step, Stop, Table, Unsupported,
};
use entailkit_ir::{
    Claim, Force, OccurrenceId, Operand, PreparedTheory, Query, Rule, ScopeId, Sign, SignedAtom,
};
use entailkit_terms::{SymbolId, TermError, TermId};

/// A relation read with one sign. Support and opposition of one relation
/// are derived apart.
type Node = (Sign, SymbolId);

/// The rules by the signed relation of their head, each under its identity
/// and its position.
type Heads<'a> = BTreeMap<Node, BTreeMap<(Digest, u32), &'a Rule>>;

/// The selected asserted claims by signed relation, each under its identity
/// and its position.
type Stated<'a> = BTreeMap<Node, BTreeMap<(Digest, u32), &'a Claim>>;

/// The facts of one signed relation. A fact is kept under the digests of
/// its arguments, with the arguments and its position among the facts.
type Rows = BTreeMap<Box<[Digest]>, (Box<[TermId]>, usize)>;

/// A way some first literals of a rule body hold: the values of the
/// variables bound so far and the fact each literal reads.
type Partial = (Vec<Option<TermId>>, Vec<usize>);

/// The arguments of the head of a rule and the substitution that gives
/// them.
type Concluded = (Box<[TermId]>, Box<[TermId]>);

/// Why an evaluation proposes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Halt {
    /// The meter refused a reservation.
    Stopped(Stop),
    /// The question depends on a part of the theory that evaluation does
    /// not cover.
    Unsupported(Unsupported),
    /// The engine is at fault: it produced something the checker refuses.
    Failed(Mismatch),
}

impl From<Stop> for Halt {
    fn from(stop: Stop) -> Self {
        Self::Stopped(stop)
    }
}

impl From<Unsupported> for Halt {
    fn from(part: Unsupported) -> Self {
        Self::Unsupported(part)
    }
}

impl From<TermError> for Halt {
    /// A theory reads its own terms and symbols without error, so an error
    /// is a term or a symbol that another instance issued.
    fn from(_error: TermError) -> Self {
        Self::Failed(Mismatch::Foreign)
    }
}

/// How a fact was first derived.
enum Origin {
    /// The content of the claim at this position.
    Claim(u32),
    /// The head of a rule under a substitution, from earlier facts.
    Rule {
        rule: u32,
        substitution: Box<[TermId]>,
        premises: Box<[usize]>,
    },
}

/// A rule read for evaluation.
struct Plan {
    rule: u32,
    width: usize,
    body: Vec<(Node, Vec<Operand>)>,
    head: Vec<Operand>,
    atom: OccurrenceId,
}

/// The facts derived so far.
struct Search<'a> {
    theory: &'a PreparedTheory,
    meter: &'a mut dyn Meter,
    /// How each fact was derived, in the order of derivation. A fact is
    /// derived after its premises.
    origins: Vec<Origin>,
    /// The facts of each signed relation derived so far, each with its
    /// position in `origins`. A relation with a table is derived in full.
    tables: BTreeMap<Node, Rows>,
}

/// Proposes evidence about a question from the asserted claims of the
/// selected scopes.
///
/// The proposals are a derivation for each sign the question follows with,
/// positive first, and then one interpretation when it does not follow
/// with some sign.
pub(crate) fn evaluate(
    theory: &PreparedTheory,
    question: &Query,
    premises: &[ScopeId],
    meter: &mut dyn Meter,
) -> Result<Vec<Body>, Halt> {
    let mut search = Search {
        theory,
        meter,
        origins: Vec::new(),
        tables: BTreeMap::new(),
    };
    let asked = SignedAtom {
        sign: Sign::Positive,
        term: question.goal,
        relation: question.relation,
        occurrence: question.occurrence,
    };
    let goal = search.ground(&asked)?;
    let goal = search.key(&goal)?;
    let heads = search.heads()?;
    let stated = search.stated(premises)?;
    let mut proposals = Vec::new();
    let mut open = Vec::new();
    for sign in [Sign::Positive, Sign::Negative] {
        let side = (sign, question.relation);
        let reached = search.reach(&heads, side)?;
        for &node in &reached {
            search.saturate(node, &heads, &stated)?;
        }
        match search.tables.get(&side).and_then(|rows| rows.get(&goal)) {
            Some(&(_, fact)) => proposals.push(Body::Derivation(search.derivation(fact)?)),
            None => open.push(reached),
        }
    }
    if !open.is_empty() {
        proposals.push(Body::Interpretation(search.interpretation(&open)?));
    }
    Ok(proposals)
}

impl<'a> Search<'a> {
    /// The arguments of an atom that has no variable.
    fn ground(&mut self, atom: &SignedAtom) -> Result<Box<[TermId]>, Halt> {
        let arguments = self.theory.arguments(atom.term)?;
        self.meter.reserve(arguments.len() as u64)?;
        let read = |(position, &argument): (u32, &TermId)| {
            if let Some(Operand::Constant(term)) = self.theory.operand(argument, 0)? {
                return Ok(term);
            }
            let atom = atom.occurrence;
            Err(Halt::Unsupported(Unsupported::Operand { atom, position }))
        };
        (0_u32..).zip(arguments).map(read).collect()
    }

    /// The arguments of an atom of a rule. Marks in `bound` each variable
    /// of the rule that the atom reads.
    fn operands(&mut self, atom: &SignedAtom, bound: &mut [bool]) -> Result<Vec<Operand>, Halt> {
        let arguments = self.theory.arguments(atom.term)?;
        self.meter.reserve(arguments.len() as u64)?;
        let width = u32::try_from(bound.len()).unwrap_or(u32::MAX);
        let read = |(position, &argument): (u32, &TermId)| {
            let Some(operand) = self.theory.operand(argument, width)? else {
                let atom = atom.occurrence;
                return Err(Halt::Unsupported(Unsupported::Operand { atom, position }));
            };
            if let Operand::Variable(variable) = operand
                && let Some(flag) = usize::try_from(variable)
                    .ok()
                    .and_then(|at| bound.get_mut(at))
            {
                *flag = true;
            }
            Ok(operand)
        };
        (0_u32..).zip(arguments).map(read).collect()
    }

    /// Lists the rules by the signed relation of their head.
    fn heads(&mut self) -> Result<Heads<'a>, Halt> {
        let mut heads = Heads::new();
        for (position, rule) in (0_u32..).zip(self.theory.rules()) {
            self.meter.reserve(1)?;
            let node = (rule.head.sign, rule.head.relation);
            let place = (rule.identity, position);
            heads.entry(node).or_default().insert(place, rule);
        }
        Ok(heads)
    }

    /// Lists the asserted claims of the selected scopes by signed relation.
    fn stated(&mut self, selected: &[ScopeId]) -> Result<Stated<'a>, Halt> {
        self.meter.reserve(selected.len() as u64)?;
        let scopes: BTreeSet<ScopeId> = selected.iter().copied().collect();
        let mut stated = Stated::new();
        for (position, claim) in (0_u32..).zip(self.theory.claims()) {
            self.meter.reserve(1)?;
            if claim.force == Force::Asserted && scopes.contains(&claim.scope) {
                let node = (claim.content.sign, claim.content.relation);
                let place = (claim.identity, position);
                stated.entry(node).or_default().insert(place, claim);
            }
        }
        Ok(stated)
    }

    /// The signed relations a signed relation depends on, itself last. A
    /// relation comes after every relation its rules read.
    fn reach(&mut self, heads: &Heads<'a>, root: Node) -> Result<Vec<Node>, Halt> {
        let mut order = Vec::new();
        let mut seen = BTreeSet::from([root]);
        let mut stack = vec![(root, self.reads(heads, root)?)];
        while let Some((node, pending)) = stack.last_mut() {
            if let Some(next) = pending.pop() {
                if seen.insert(next) {
                    let reads = self.reads(heads, next)?;
                    stack.push((next, reads));
                }
            } else {
                order.push(*node);
                stack.pop();
            }
        }
        Ok(order)
    }

    /// The signed relations the rules of one signed relation read.
    fn reads(&mut self, heads: &Heads<'a>, node: Node) -> Result<Vec<Node>, Halt> {
        self.meter.reserve(1)?;
        let mut reads = Vec::new();
        for (_, rule) in heads.get(&node).into_iter().flatten() {
            self.meter
                .reserve(1_u64.saturating_add(rule.body.len() as u64))?;
            let literals = rule.body.iter();
            reads.extend(literals.map(|literal| (literal.sign, literal.relation)));
        }
        Ok(reads)
    }

    /// Derives every fact of one signed relation, unless it is derived
    /// already. The relations its rules read are derived before it.
    fn saturate(&mut self, node: Node, heads: &Heads<'a>, stated: &Stated<'a>) -> Result<(), Halt> {
        self.meter.reserve(1)?;
        if self.tables.contains_key(&node) {
            return Ok(());
        }
        self.tables.insert(node, Rows::new());
        for (&(_, position), &claim) in stated.get(&node).into_iter().flatten() {
            let arguments = self.ground(&claim.content)?;
            self.insert(node, arguments, Origin::Claim(position))?;
        }
        for (&(_, rule), &law) in heads.get(&node).into_iter().flatten() {
            let plan = self.plan(rule, law)?;
            let mut partial: Vec<Partial> = vec![(vec![None; plan.width], Vec::new())];
            for (source, pattern) in &plan.body {
                partial = self.join(&partial, pattern, *source)?;
            }
            for (binding, premises) in partial {
                let (arguments, substitution) = self.conclude(&plan, &binding)?;
                let premises = premises.into();
                let origin = Origin::Rule {
                    rule,
                    substitution,
                    premises,
                };
                self.insert(node, arguments, origin)?;
            }
        }
        Ok(())
    }

    /// Records a fact with the way it was derived, unless it is known.
    fn insert(&mut self, node: Node, arguments: Box<[TermId]>, origin: Origin) -> Result<(), Halt> {
        self.meter
            .reserve(1_u64.saturating_add(arguments.len() as u64))?;
        let key = self.key(&arguments)?;
        if let Entry::Vacant(slot) = self.tables.entry(node).or_default().entry(key) {
            slot.insert((arguments, self.origins.len()));
            self.origins.push(origin);
        }
        Ok(())
    }

    /// The digests of the terms of a row. Their order is the order facts
    /// are read in.
    fn key(&self, row: &[TermId]) -> Result<Box<[Digest]>, Halt> {
        let terms = self.theory.terms();
        row.iter().map(|&term| Ok(terms.digest(term)?)).collect()
    }

    /// Reads a rule and checks that its body binds every variable.
    fn plan(&mut self, rule: u32, law: &Rule) -> Result<Plan, Halt> {
        let width = law.variables.len();
        self.meter
            .reserve((width as u64).saturating_add(law.body.len() as u64))?;
        let mut bound = vec![false; width];
        let mut body = Vec::with_capacity(law.body.len());
        for literal in &law.body {
            let pattern = self.operands(literal, &mut bound)?;
            body.push(((literal.sign, literal.relation), pattern));
        }
        if let Some(free) = bound.iter().position(|flag| !flag) {
            let variable = u32::try_from(free).unwrap_or(u32::MAX);
            return Err(Unsupported::Variable { rule, variable }.into());
        }
        Ok(Plan {
            rule,
            width,
            body,
            head: self.operands(&law.head, &mut bound)?,
            atom: law.head.occurrence,
        })
    }

    /// Extends each way the earlier literals hold by each fact the next
    /// literal can read.
    fn join(
        &mut self,
        partial: &[Partial],
        pattern: &[Operand],
        source: Node,
    ) -> Result<Vec<Partial>, Halt> {
        let mut extended = Vec::new();
        for (binding, premises) in partial {
            let facts = self.tables.get(&source);
            for (row, fact) in facts.into_iter().flat_map(BTreeMap::values) {
                let read = (row.len() as u64).saturating_add(binding.len() as u64);
                self.meter.reserve(read.saturating_add(1))?;
                let mut binding = binding.clone();
                if unify(pattern, row, &mut binding) {
                    self.meter
                        .reserve(1_u64.saturating_add(premises.len() as u64))?;
                    let mut premises = premises.clone();
                    premises.push(*fact);
                    extended.push((binding, premises));
                }
            }
        }
        Ok(extended)
    }

    /// The head of a rule and its substitution for one way its body holds.
    fn conclude(&mut self, plan: &Plan, binding: &[Option<TermId>]) -> Result<Concluded, Halt> {
        let built = (plan.width as u64).saturating_add(plan.head.len() as u64);
        self.meter.reserve(built.saturating_add(1))?;
        let mut substitution = Vec::with_capacity(plan.width);
        for (variable, value) in (0_u32..).zip(binding) {
            let Some(value) = *value else {
                let rule = plan.rule;
                return Err(Unsupported::Variable { rule, variable }.into());
            };
            substitution.push(value);
        }
        let mut arguments = Vec::with_capacity(plan.head.len());
        for (position, operand) in (0_u32..).zip(&plan.head) {
            let value = match *operand {
                Operand::Constant(term) => Some(term),
                Operand::Variable(variable) => usize::try_from(variable)
                    .ok()
                    .and_then(|at| substitution.get(at))
                    .copied(),
            };
            let Some(value) = value else {
                let atom = plan.atom;
                return Err(Unsupported::Operand { atom, position }.into());
            };
            arguments.push(value);
        }
        Ok((arguments.into(), substitution.into()))
    }

    /// The derivation of one fact: the facts it rests on in the order they
    /// were derived, renumbered from zero.
    fn derivation(&mut self, target: usize) -> Result<Derivation, Halt> {
        let mut needed = BTreeSet::from([target]);
        let mut pending = vec![target];
        while let Some(fact) = pending.pop() {
            let premises = rests_on(&self.origins, fact);
            self.meter
                .reserve(1_u64.saturating_add(premises.len() as u64))?;
            for &premise in premises {
                if needed.insert(premise) {
                    pending.push(premise);
                }
            }
        }
        let mut places = BTreeMap::new();
        let mut steps = Vec::with_capacity(needed.len());
        for (place, &fact) in needed.iter().enumerate() {
            let place = u32::try_from(place).map_err(|_overflow| Halt::Failed(Mismatch::Length))?;
            places.insert(fact, place);
            steps.push(match self.origins.get(fact) {
                Some(Origin::Rule {
                    rule,
                    substitution,
                    premises,
                }) => {
                    let copied = (substitution.len() as u64).saturating_add(premises.len() as u64);
                    self.meter.reserve(copied.saturating_add(1))?;
                    let earlier = |premise: &usize| places.get(premise).copied();
                    Step::Rule {
                        rule: *rule,
                        substitution: substitution.clone(),
                        premises: premises.iter().filter_map(earlier).collect(),
                    }
                }
                Some(Origin::Claim(claim)) => {
                    self.meter.reserve(1)?;
                    Step::Claim(*claim)
                }
                None => return Err(Halt::Failed(Mismatch::Length)),
            });
        }
        Ok(Derivation {
            steps: steps.into(),
        })
    }

    /// The facts of every signed relation that some sign of the question
    /// depends on.
    fn interpretation(&mut self, sides: &[Vec<Node>]) -> Result<Interpretation, Halt> {
        let mut listed = BTreeSet::new();
        let mut tables = Vec::new();
        for &(sign, relation) in sides.iter().flatten() {
            self.meter.reserve(1)?;
            if !listed.insert((sign, relation)) {
                continue;
            }
            let mut rows = Vec::new();
            let facts = self.tables.get(&(sign, relation));
            for (arguments, _) in facts.into_iter().flat_map(BTreeMap::values) {
                self.meter
                    .reserve(1_u64.saturating_add(arguments.len() as u64))?;
                rows.push(arguments.clone());
            }
            tables.push(Table {
                sign,
                relation,
                rows: rows.into(),
            });
        }
        Ok(Interpretation {
            tables: tables.into(),
        })
    }
}

/// The facts a fact was derived from.
fn rests_on(origins: &[Origin], fact: usize) -> &[usize] {
    match origins.get(fact) {
        Some(Origin::Rule { premises, .. }) => premises,
        _ => &[],
    }
}

/// Extends a binding so that a body literal reads as a fact. Returns
/// whether the literal can read as the fact.
fn unify(pattern: &[Operand], row: &[TermId], binding: &mut [Option<TermId>]) -> bool {
    let agrees = |(operand, &value): (&Operand, &TermId)| match *operand {
        Operand::Constant(term) => term == value,
        Operand::Variable(variable) => usize::try_from(variable)
            .ok()
            .and_then(|at| binding.get_mut(at))
            .is_some_and(|slot| *slot.get_or_insert(value) == value),
    };
    pattern.len() == row.len() && pattern.iter().zip(row).all(agrees)
}
