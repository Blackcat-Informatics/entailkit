// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A theory read for evaluation: its strata, its rules as patterns of ids
//! and its asserted claims as rows of ids.
//!
//! The arms share one program. Reading it is no part of a phase, so its
//! work is in the count of no arm.

use std::collections::BTreeMap;

use entailkit::{
    Claim, Digest, Force, Operand, PreparedTheory, Rule, ScopeId, Sign, SignedAtom, SymbolId,
    TermId,
};
use entailkit_relations::Slot;

use crate::tally::{Spent, text};

/// The rules by the relation of their head, each under its identity and
/// its position.
type Heads<'a> = BTreeMap<SymbolId, BTreeMap<(Digest, u32), &'a Rule>>;
/// The asserted claims by relation, each under its identity and its
/// position.
type Listed<'a> = BTreeMap<SymbolId, BTreeMap<(Digest, u32), &'a Claim>>;

/// What a body literal reads.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Subgoal {
    /// The number of the relation.
    pub(crate) source: usize,
    /// Whether the relation is of the stratum of the rule.
    pub(crate) inside: bool,
}

/// A rule read for evaluation.
#[derive(Debug)]
pub(crate) struct Plan {
    /// The position of the rule in the theory.
    pub(crate) rule: u32,
    /// The number of the relation of the head.
    pub(crate) head: usize,
    /// The number of variables.
    pub(crate) width: usize,
    /// The body literals in order.
    pub(crate) body: Vec<Subgoal>,
    /// The pattern of each body literal.
    pub(crate) patterns: Vec<Vec<Slot<u32>>>,
    /// The places of the literals that read a relation of the stratum.
    pub(crate) deltas: Vec<usize>,
    /// The pattern of the head.
    pub(crate) pattern: Vec<Slot<u32>>,
    /// The variables the head does not hold, in the order the body first
    /// names them.
    pub(crate) rest: Vec<u32>,
}

impl Plan {
    /// The row of the head under the value of each variable.
    pub(crate) fn head_row(
        &self,
        mut value: impl FnMut(u32) -> Spent<Option<u32>>,
    ) -> Spent<Vec<u32>> {
        row(&self.pattern, &mut value)
    }
}

/// The row a pattern makes of the value of each variable.
pub(crate) fn row(
    pattern: &[Slot<u32>],
    value: &mut impl FnMut(u32) -> Spent<Option<u32>>,
) -> Spent<Vec<u32>> {
    let mut row = Vec::with_capacity(pattern.len());
    for slot in pattern {
        row.push(match *slot {
            Slot::Constant(id) => id,
            Slot::Variable(variable) => value(variable)?.ok_or("a variable without a value")?,
        });
    }
    Ok(row)
}

/// Relations that depend on each other, with the rules that conclude them.
#[derive(Debug)]
pub(crate) struct Stratum {
    /// The numbers of the relations, ascending.
    pub(crate) nodes: Vec<usize>,
    /// The rules, by relation and then by identity.
    pub(crate) plans: Vec<Plan>,
    /// Whether a rule of the stratum reads a relation of the stratum.
    pub(crate) recursive: bool,
}

/// An asserted claim as a row.
#[derive(Debug)]
pub(crate) struct Stating {
    /// The position of the claim in the theory.
    pub(crate) claim: u32,
    pub(crate) scope: ScopeId,
    pub(crate) row: Vec<u32>,
}

/// The constants by id. The id of a constant is its rank among the
/// constants in the order of their digests.
#[derive(Debug, Default)]
struct Dictionary {
    constants: Vec<TermId>,
    ranks: BTreeMap<TermId, u32>,
}

/// A theory read for evaluation.
#[derive(Debug)]
pub(crate) struct Program {
    /// The number of each relation.
    numbers: BTreeMap<SymbolId, usize>,
    /// The arity of each relation.
    pub(crate) arities: Vec<usize>,
    /// The asserted claims about each relation, by identity.
    pub(crate) claims: Vec<Vec<Stating>>,
    /// The strata. A stratum comes after every stratum its rules read.
    pub(crate) strata: Vec<Stratum>,
    /// The stratum of each rule and its place there, by position.
    places: Vec<(usize, usize)>,
    dictionary: Dictionary,
    /// The bits the greatest rule position needs.
    pub(crate) bits: u32,
}

/// The walk that numbers the relations and groups those that depend on
/// each other.
struct Graph<'a> {
    heads: &'a Heads<'a>,
    numbers: BTreeMap<SymbolId, usize>,
    /// The lowest number each relation reaches through open relations.
    low: Vec<usize>,
    /// Whether each relation is in no group yet.
    open: Vec<bool>,
    stack: Vec<usize>,
    /// The groups. A group comes after every group it reads.
    parts: Vec<Vec<usize>>,
}

impl Graph<'_> {
    /// Numbers a relation and every relation it depends on.
    fn walk(&mut self, relation: SymbolId) -> usize {
        let number = self.low.len();
        self.numbers.insert(relation, number);
        self.low.push(number);
        self.open.push(true);
        self.stack.push(number);
        let heads = self.heads;
        let rules = heads.get(&relation).into_iter().flat_map(BTreeMap::values);
        for literal in rules.flat_map(|rule| &rule.body) {
            let reached = if let Some(&seen) = self.numbers.get(&literal.relation) {
                seen
            } else {
                let below = self.walk(literal.relation);
                if self.open[below] {
                    self.low[below]
                } else {
                    below
                }
            };
            if self.open[reached] {
                self.low[number] = self.low[number].min(reached);
            }
        }
        if self.low[number] == number {
            let mut part = Vec::new();
            while let Some(member) = self.stack.pop() {
                self.open[member] = false;
                part.push(member);
                if member == number {
                    break;
                }
            }
            part.sort_unstable();
            self.parts.push(part);
        }
        number
    }
}

impl Dictionary {
    /// Gives each constant the rules and the claims name an id.
    fn read(theory: &PreparedTheory, claims: &[(u32, &Claim)]) -> Spent<Self> {
        let mut named = BTreeMap::new();
        let rules = theory.rules().iter();
        let atoms = rules.flat_map(|rule| rule.body.iter().chain(&rule.head));
        for atom in atoms.chain(claims.iter().map(|(_, claim)| &claim.content)) {
            for &argument in theory.arguments(atom.term).map_err(text)? {
                if let Some(Operand::Constant(term)) = theory.operand(argument, 0).map_err(text)? {
                    named.insert(theory.terms().digest(term).map_err(text)?, term);
                }
            }
        }
        let constants: Vec<TermId> = named.into_values().collect();
        let ranks = constants.iter().copied().zip(0..).collect();
        Ok(Self { constants, ranks })
    }
}

/// Requires a rule with one head atom and no existential variable. No input
/// holds another.
pub(crate) fn definite(rule: &Rule) -> Spent<&SignedAtom> {
    let head = rule.definite_head();
    head.ok_or_else(|| "a rule with no one head".to_string())
}

/// Requires a positive literal. No input holds another.
fn positive(atom: &SignedAtom) -> Spent<SymbolId> {
    match atom.sign {
        Sign::Positive => Ok(atom.relation),
        Sign::Negative => Err("a negative literal".to_string()),
    }
}

impl Program {
    /// Reads the rules and the asserted claims of a theory. `single` puts
    /// every relation in one stratum.
    pub(crate) fn read(theory: &PreparedTheory, single: bool) -> Spent<Self> {
        let mut heads = Heads::new();
        for (position, rule) in (0_u32..).zip(theory.rules()) {
            for literal in &rule.body {
                positive(literal)?;
            }
            let about = heads.entry(positive(definite(rule)?)?).or_default();
            about.insert((rule.identity, position), rule);
        }
        let asserted = (0_u32..).zip(theory.claims());
        let asserted: Vec<(u32, &Claim)> = asserted
            .filter(|(_, claim)| claim.force == Force::Asserted)
            .collect();
        let mut listed = Listed::new();
        for &(position, claim) in &asserted {
            let about = listed.entry(positive(&claim.content)?).or_default();
            about.insert((claim.identity, position), claim);
        }
        let mut graph = Graph {
            heads: &heads,
            numbers: BTreeMap::new(),
            low: Vec::new(),
            open: Vec::new(),
            stack: Vec::new(),
            parts: Vec::new(),
        };
        let heads_of = theory.rules().iter().flat_map(|rule| &rule.head);
        let concluded = heads_of.map(|head| head.relation);
        let claimed = asserted.iter().map(|(_, claim)| claim.content.relation);
        for relation in concluded.chain(claimed) {
            if !graph.numbers.contains_key(&relation) {
                graph.walk(relation);
            }
        }
        let greatest = theory.rules().len().saturating_sub(1) as u64;
        let mut program = Self {
            arities: vec![0; graph.numbers.len()],
            claims: Vec::new(),
            strata: Vec::new(),
            places: vec![(0, 0); theory.rules().len()],
            dictionary: Dictionary::read(theory, &asserted)?,
            bits: greatest.bit_width(),
            numbers: graph.numbers,
        };
        program.claims.resize_with(program.arities.len(), Vec::new);
        for (relation, claims) in listed {
            program.list(theory, relation, &claims)?;
        }
        let mut parts = graph.parts;
        if single {
            parts = vec![(0..program.arities.len()).collect()];
        }
        for part in parts {
            program.group(theory, part, &heads)?;
        }
        Ok(program)
    }

    /// Reads the claims about one relation as rows.
    fn list(
        &mut self,
        theory: &PreparedTheory,
        relation: SymbolId,
        claims: &BTreeMap<(Digest, u32), &Claim>,
    ) -> Spent<()> {
        let node = self.node(relation)?;
        for (&(_, position), claim) in claims {
            let arguments = theory.arguments(claim.content.term).map_err(text)?;
            let row = self.row(arguments).ok_or("a claim without constants")?;
            self.arities[node] = row.len();
            self.claims[node].push(Stating {
                claim: position,
                scope: claim.scope,
                row,
            });
        }
        Ok(())
    }

    /// Reads the rules of one group of relations as a stratum.
    fn group(
        &mut self,
        theory: &PreparedTheory,
        nodes: Vec<usize>,
        heads: &Heads<'_>,
    ) -> Spent<()> {
        let mut plans = Vec::new();
        for &node in &nodes {
            let named = self.numbers.iter().find(|(_, number)| **number == node);
            let rules = named.and_then(|(relation, _)| heads.get(relation));
            for (&(_, position), rule) in rules.into_iter().flatten() {
                self.places[position as usize] = (self.strata.len(), plans.len());
                plans.push(self.plan(theory, position, rule, &nodes)?);
            }
        }
        self.strata.push(Stratum {
            recursive: plans.iter().any(|plan| !plan.deltas.is_empty()),
            nodes,
            plans,
        });
        Ok(())
    }

    /// Reads one rule.
    fn plan(
        &mut self,
        theory: &PreparedTheory,
        position: u32,
        rule: &Rule,
        group: &[usize],
    ) -> Spent<Plan> {
        let width = rule.variables.len();
        let mut body = Vec::new();
        let mut patterns = Vec::new();
        for literal in &rule.body {
            let source = self.node(literal.relation)?;
            let pattern = self.pattern(theory, literal, width)?;
            self.arities[source] = pattern.len();
            patterns.push(pattern);
            let inside = group.contains(&source);
            body.push(Subgoal { source, inside });
        }
        let concluded = definite(rule)?;
        let pattern = self.pattern(theory, concluded, width)?;
        let head = self.node(concluded.relation)?;
        self.arities[head] = pattern.len();
        let mut bound = Vec::new();
        for slot in patterns.iter().flatten() {
            if let Slot::Variable(variable) = *slot
                && !bound.contains(&variable)
            {
                bound.push(variable);
            }
        }
        if bound.len() != width {
            return Err("a body that leaves a variable free".to_string());
        }
        bound.retain(|&variable| !pattern.contains(&Slot::Variable(variable)));
        let places = body.iter().enumerate();
        let deltas = places.filter(|(_, subgoal)| subgoal.inside);
        Ok(Plan {
            rule: position,
            head,
            width,
            deltas: deltas.map(|(place, _)| place).collect(),
            body,
            patterns,
            pattern,
            rest: bound,
        })
    }

    /// The arguments of an atom of a rule with an id for each constant.
    fn pattern(
        &self,
        theory: &PreparedTheory,
        atom: &SignedAtom,
        width: usize,
    ) -> Spent<Vec<Slot<u32>>> {
        let width = u32::try_from(width).map_err(text)?;
        let mut pattern = Vec::new();
        for &argument in theory.arguments(atom.term).map_err(text)? {
            pattern.push(match theory.operand(argument, width).map_err(text)? {
                Some(Operand::Variable(variable)) => Slot::Variable(variable),
                Some(Operand::Constant(term)) => {
                    let id = self.dictionary.ranks.get(&term);
                    Slot::Constant(*id.ok_or("a constant without an id")?)
                }
                None => return Err("an argument that is no constant or variable".to_string()),
            });
        }
        Ok(pattern)
    }

    /// The number of a relation.
    pub(crate) fn node(&self, relation: SymbolId) -> Spent<usize> {
        let number = self.numbers.get(&relation).copied();
        number.ok_or_else(|| "an unknown relation".to_string())
    }

    /// The ids of some constants, or `None` when a term has none.
    pub(crate) fn row(&self, terms: &[TermId]) -> Option<Vec<u32>> {
        let ranks = &self.dictionary.ranks;
        terms.iter().map(|term| ranks.get(term).copied()).collect()
    }

    /// The constants with some ids.
    pub(crate) fn terms(&self, ids: &[u32]) -> Box<[TermId]> {
        let constants = &self.dictionary.constants;
        ids.iter().map(|&id| constants[id as usize]).collect()
    }

    /// The relations.
    pub(crate) fn relations(&self) -> impl Iterator<Item = (SymbolId, usize)> {
        self.numbers
            .iter()
            .map(|(&relation, &node)| (relation, node))
    }

    /// The relations the rules of a relation read.
    pub(crate) fn reads(&self, node: usize) -> impl Iterator<Item = usize> {
        let plans = self.strata.iter().flat_map(|stratum| &stratum.plans);
        let plans = plans.filter(move |plan| plan.head == node);
        plans.flat_map(|plan| plan.body.iter().map(|subgoal| subgoal.source))
    }

    /// The number of rules.
    pub(crate) fn rules(&self) -> usize {
        self.places.len()
    }

    /// The height of a row and the rule that concludes it, in one number.
    pub(crate) fn pack(&self, height: u32, rule: u32) -> u64 {
        (u64::from(height) << self.bits) | u64::from(rule)
    }

    /// The rule at a position of the theory.
    pub(crate) fn rule(&self, position: u32) -> &Plan {
        let (stratum, place) = self.places[position as usize];
        &self.strata[stratum].plans[place]
    }

    /// The place of a rule in the order of its stratum.
    pub(crate) fn order(&self, position: u32) -> usize {
        self.places[position as usize].1
    }
}
