// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The part of a theory that one question depends on, or the whole theory,
//! read for evaluation.
//!
//! Rules and claims are read in the order of their identities, and the
//! signed relations are numbered in the order a walk from the question
//! finds them. Every list of a [`Program`] therefore follows the content
//! of the theory and not the order in which it was declared.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;
use core::mem;

use entailkit_core::{Digest, Quantity, Scratch, bytes_of, grow, lists_bytes};
use entailkit_evidence::{Meter, Mismatch, Stop, Unsupported, proof_size};
use entailkit_ir::{Claim, Force, Operand, PreparedTheory, Query, Rule, ScopeId, Sign, SignedAtom};
use entailkit_relations::{Batch, Key, Relation, Slot, Weight, key, lines};
use entailkit_terms::{SymbolId, TermId};

use crate::Halt;
use crate::state::Dictionary;

/// A relation read with one sign. Support and opposition of one relation
/// are derived apart.
pub(crate) type Node = (Sign, SymbolId);

/// The rules by the signed relation of their head, each under its identity
/// and its position.
type Heads<'a> = BTreeMap<Node, BTreeMap<(Digest, u32), &'a Rule>>;

/// The asserted claims by signed relation, each under its identity and its
/// position.
type Stated<'a> = BTreeMap<Node, BTreeMap<(Digest, u32), &'a Claim>>;

/// The asserted claims about each signed relation, each with its position.
type Claims<'a> = Vec<Vec<(u32, &'a Claim)>>;

/// The signed relations by their content.
type Contents = BTreeMap<(Sign, Digest), Node>;

/// A relation whose rules are being walked: its number, the relations
/// those rules read and how many of them the walk has taken.
type Frame = (usize, Vec<Node>, usize);

/// An asserted claim read as a row: its position in the theory, the weight
/// of its scope, and the key and the terms of the row.
pub(crate) type Stating = (u32, Weight, Key, Box<[TermId]>);

/// The bytes that a list of claims requests.
pub(crate) fn listed(read: &Vec<Stating>) -> u64 {
    let rows = read.iter();
    rows.fold(bytes_of::<Stating>(read.capacity()), |sum, (.., row)| {
        sum + bytes_of::<(Digest, TermId)>(row.len())
    })
}

/// The subject, the predicate and the object of a triple term that the head
/// of a rule builds.
pub(crate) type Parts = [Slot<TermId>; 3];

/// A literal of a rule body, read for evaluation.
#[derive(Clone)]
pub(crate) struct Subgoal {
    /// The number of the signed relation the literal reads.
    pub(crate) source: usize,
    /// The pattern of the arguments.
    pub(crate) pattern: Vec<Slot<TermId>>,
    /// Whether the relation is of the stratum of the rule.
    pub(crate) inside: bool,
}

/// A rule read for evaluation.
#[derive(Clone)]
pub(crate) struct Plan {
    /// The position of the rule in the theory.
    pub(crate) rule: u32,
    /// The number of the signed relation of the head.
    pub(crate) head: usize,
    /// The number of variables.
    pub(crate) width: usize,
    /// The body literals in order.
    pub(crate) body: Vec<Subgoal>,
    /// The positions of the body literals that read a relation of the
    /// stratum of the rule, ascending.
    pub(crate) deltas: Vec<usize>,
    /// The pattern of the head.
    pub(crate) pattern: Vec<Slot<TermId>>,
    /// The first position of the head that holds each variable, or `None`
    /// for a variable the head does not hold.
    pub(crate) held: Vec<Option<usize>>,
    /// The variables the head does not hold, in the order the body first
    /// names them.
    pub(crate) rest: Vec<u32>,
}

/// The bytes that a list of patterns or of numbers requests.
const fn sized<T>(list: &Vec<T>) -> u64 {
    bytes_of::<T>(list.capacity())
}

impl Plan {
    /// The bytes the plan requests besides itself.
    pub(crate) fn memory(&self) -> u64 {
        let body = self.body.iter().map(|subgoal| sized(&subgoal.pattern));
        body.sum::<u64>()
            + sized(&self.body)
            + sized(&self.deltas)
            + sized(&self.pattern)
            + sized(&self.held)
            + sized(&self.rest)
    }
}

/// Signed relations that depend on each other, with the rules that
/// conclude them.
pub(crate) struct Stratum {
    /// The numbers of the relations, ascending.
    pub(crate) nodes: Vec<usize>,
    /// The rules, by relation and then by identity.
    pub(crate) plans: Vec<Plan>,
    /// Whether a rule of the stratum reads a relation of the stratum.
    pub(crate) recursive: bool,
}

/// The signed relations a question depends on and the rules and claims
/// about them.
pub(crate) struct Program<'a> {
    /// The signed relations, in the order the walk found them.
    pub(crate) nodes: Vec<Node>,
    /// The relations the rules of each relation read.
    pub(crate) reads: Vec<Vec<usize>>,
    /// The strata. A stratum comes after every stratum its rules read.
    pub(crate) strata: Vec<Stratum>,
    /// The stratum of each relation.
    pub(crate) home: Vec<usize>,
    /// The asserted claims about each relation, each with its position.
    pub(crate) claims: Claims<'a>,
    /// The relation of the question with the positive and with the
    /// negative sign.
    pub(crate) sides: [usize; 2],
}

impl Program<'_> {
    /// The bytes the program requests besides itself.
    fn memory(&self) -> u64 {
        let strata = self.strata.iter().map(|stratum| {
            let plans = stratum.plans.iter().map(Plan::memory);
            sized(&stratum.nodes) + sized(&stratum.plans) + plans.sum::<u64>()
        });
        strata.sum::<u64>()
            + sized(&self.nodes)
            + sized(&self.strata)
            + sized(&self.home)
            + sized(&self.reads)
            + self.reads.iter().map(sized).sum::<u64>()
            + sized(&self.claims)
            + self.claims.iter().map(sized).sum::<u64>()
    }
}

/// The walk that numbers the signed relations and groups those that depend
/// on each other.
#[derive(Default)]
struct Graph {
    nodes: Vec<Node>,
    index: BTreeMap<Node, usize>,
    reads: Vec<Vec<usize>>,
    /// The lowest number a relation reaches through relations still open.
    low: Vec<usize>,
    /// Whether a relation is not yet in a group.
    open: Vec<bool>,
    stack: Vec<usize>,
    /// The groups. A group comes after every group it reads.
    parts: Vec<Vec<usize>>,
}

impl Graph {
    /// Numbers a relation and opens it.
    fn enter(&mut self, node: Node, reads: Vec<Node>) -> Frame {
        let number = self.nodes.len();
        self.nodes.push(node);
        self.index.insert(node, number);
        self.reads.push(Vec::new());
        self.low.push(number);
        self.open.push(true);
        self.stack.push(number);
        (number, reads, 0)
    }

    /// Records that the rules of one relation read another.
    fn link(&mut self, node: usize, target: usize) {
        if let Some(reads) = self.reads.get_mut(node) {
            reads.push(target);
        }
        if self.open.get(target) == Some(&true) {
            self.lower(node, target);
        }
    }

    /// Records that a relation reaches a number.
    fn lower(&mut self, node: usize, bound: usize) {
        if let Some(low) = self.low.get_mut(node) {
            *low = (*low).min(bound);
        }
    }

    /// Ends the walk of a relation. A relation that reaches no lower
    /// number closes a group: itself and every relation opened after it
    /// that is still open.
    fn close(&mut self, node: usize) {
        if self.low.get(node) != Some(&node) {
            return;
        }
        let mut part = Vec::new();
        while let Some(member) = self.stack.pop() {
            if let Some(flag) = self.open.get_mut(member) {
                *flag = false;
            }
            part.push(member);
            if member == node {
                break;
            }
        }
        part.sort_unstable();
        self.parts.push(part);
    }
}

/// The theory an evaluation reads and the meter it charges.
///
/// `memory` is what the call requests for itself: the program, what it is
/// read from and what evidence is built from. The call gives it back when it
/// ends.
pub(crate) struct Reader<'a, 'm> {
    pub(crate) theory: &'a PreparedTheory,
    pub(crate) meter: &'m mut dyn Meter,
    pub(crate) memory: Scratch,
}

impl<'a, 'm> Reader<'a, 'm> {
    pub(crate) fn new(theory: &'a PreparedTheory, meter: &'m mut dyn Meter) -> Self {
        Self {
            theory,
            meter,
            memory: Scratch::default(),
        }
    }

    /// Gives back the memory of the call.
    pub(crate) fn end(self) {
        self.memory.end(self.meter);
    }
}

impl<'a> Reader<'a, '_> {
    /// The arguments of the atom of a question.
    pub(crate) fn goal(&mut self, question: &Query) -> Result<Box<[TermId]>, Halt> {
        let asked = SignedAtom {
            sign: Sign::Positive,
            term: question.goal,
            relation: question.relation,
            occurrence: question.occurrence,
        };
        self.ground(&asked)
    }

    /// Reads the part of the theory that both signs of a relation depend
    /// on.
    pub(crate) fn program(&mut self, relation: SymbolId) -> Result<Program<'a>, Halt> {
        let mark = self.memory.held();
        let heads = self.heads()?;
        let stated = self.stated()?;
        let mut graph = Graph::default();
        let positive = self.explore(&mut graph, &heads, (Sign::Positive, relation))?;
        let negative = self.explore(&mut graph, &heads, (Sign::Negative, relation))?;
        let listed = bytes_of::<usize>(graph.nodes.len());
        let listed = listed.saturating_add(bytes_of::<Stratum>(graph.parts.len()));
        self.memory.hold(listed, self.meter)?;
        let mut home = vec![0; graph.nodes.len()];
        for (place, part) in graph.parts.iter().enumerate() {
            for &node in part {
                if let Some(slot) = home.get_mut(node) {
                    *slot = place;
                }
            }
        }
        let mut strata = Vec::with_capacity(graph.parts.len());
        for part in &graph.parts {
            strata.push(self.stratum(&graph, &heads, part, &home)?);
        }
        let program = Program {
            claims: self.about(&graph.nodes, &stated)?,
            nodes: graph.nodes,
            reads: graph.reads,
            strata,
            home,
            sides: [positive, negative],
        };
        let kept = mark.saturating_add(program.memory());
        self.memory.rewind(kept, self.meter);
        Ok(program)
    }

    /// Reads every rule with no existential variable and every asserted
    /// claim of the theory, with every signed relation in one stratum, and
    /// the constants that the existential rules name.
    ///
    /// The relations are numbered in the order of their content. The
    /// existential rules conclude rows of any of them, so no relation is
    /// complete before another. The constants are held last, after the
    /// program.
    pub(crate) fn whole(&mut self) -> Result<(Program<'a>, Vec<TermId>), Halt> {
        let theory = self.theory;
        let mark = self.memory.held();
        let stated = self.stated()?;
        let mut heads = Heads::new();
        let mut named = Vec::new();
        let mut content = Contents::new();
        for &node in stated.keys() {
            self.place(&mut content, node)?;
        }
        for (position, rule) in (0_u32..).zip(theory.rules()) {
            let atoms = rule.body.iter().chain(&rule.head);
            let read = 1 + rule.body.len() + rule.head.len();
            self.meter.reserve(read as u64)?;
            for atom in atoms.clone() {
                self.place(&mut content, (atom.sign, atom.relation))?;
            }
            if let Some(head) = self.theory.definite_head(rule) {
                let node = (head.sign, head.relation);
                self.list(&mut heads, node, (rule.identity, position), rule)?;
                continue;
            }
            self.meter.reserve(rule.variables.len() as u64)?;
            let mark = self.memory.held();
            let flags = bytes_of::<bool>(rule.variables.len());
            self.memory.hold(flags, self.meter)?;
            let mut bound = vec![false; rule.variables.len()];
            let mut listed = Vec::new();
            let builds = self.theory.constructions(rule)? > 0;
            for atom in atoms {
                let operands = self.mentioned(builds, atom, &mut bound)?;
                grow(&mut listed, operands.len(), self.meter)?;
                listed.extend(operands.iter().filter_map(constant));
            }
            drop(bound);
            self.memory.rewind(mark, self.meter);
            self.memory.grow(&mut named, listed.len(), self.meter)?;
            named.append(&mut listed);
            let left = bytes_of::<TermId>(listed.capacity());
            drop(listed);
            self.meter.release(Quantity::Memory, left);
        }
        self.structures(&mut named)?;
        let mut graph = Graph::default();
        for node in content.into_values() {
            self.widen(&mut graph)?;
            graph.index.insert(node, graph.nodes.len());
            graph.nodes.push(node);
        }
        let number = graph.nodes.len();
        let listed = bytes_of::<(usize, usize, Vec<usize>)>(number);
        let listed = listed.saturating_add(bytes_of::<Stratum>(1));
        self.memory.hold(listed, self.meter)?;
        let part: Vec<usize> = (0..number).collect();
        let home = vec![0; part.len()];
        let strata = vec![self.stratum(&graph, &heads, &part, &home)?];
        let program = Program {
            claims: self.about(&graph.nodes, &stated)?,
            reads: vec![Vec::new(); part.len()],
            nodes: graph.nodes,
            strata,
            home,
            sides: [0; 2],
        };
        let kept = program.memory().saturating_add(sized(&named));
        let kept = mark.saturating_add(kept);
        self.memory.rewind(kept, self.meter);
        Ok((program, named))
    }

    /// The arguments of an atom of a rule that a chase fires, with the parts
    /// of the triple terms it builds when the rule `builds` any.
    fn mentioned(
        &mut self,
        builds: bool,
        atom: &SignedAtom,
        bound: &mut [bool],
    ) -> Result<Vec<Slot<TermId>>, Halt> {
        if !builds {
            return self.operands(atom, bound);
        }
        let mut built = Vec::new();
        let mut slots = self.head(atom, bound, 0, &mut built)?;
        let parts = built.len().saturating_mul(3);
        self.memory.grow(&mut slots, parts, self.meter)?;
        slots.extend(built.into_iter().flatten());
        Ok(slots)
    }

    /// Lists the constants that name a triple term and those it is made of.
    fn structures(&mut self, named: &mut Vec<TermId>) -> Result<(), Halt> {
        let structures = named_terms(self.theory);
        let parts = structures.len().saturating_mul(4);
        self.meter.reserve(parts as u64)?;
        self.memory.grow(named, parts, self.meter)?;
        for (name, parts) in structures {
            named.push(name);
            named.extend(parts);
        }
        Ok(())
    }

    /// Notes a signed relation by its content.
    fn place(&mut self, content: &mut Contents, node: Node) -> Result<(), Halt> {
        let relation = self.theory.terms().symbol_digest(node.1)?;
        let place = (node.0, relation);
        if !content.contains_key(&place) {
            let entries = content.len();
            self.memory
                .enter::<((Sign, Digest), Node), _>(entries, self.meter)?;
            content.insert(place, node);
        }
        Ok(())
    }

    /// Lists a rule or a claim by its signed relation.
    fn list<T>(
        &mut self,
        lists: &mut BTreeMap<Node, BTreeMap<(Digest, u32), T>>,
        node: Node,
        place: (Digest, u32),
        item: T,
    ) -> Result<(), Stop> {
        let listed = lists.get(&node).map_or(0, BTreeMap::len);
        if listed == 0 {
            self.memory
                .enter::<(Node, BTreeMap<(Digest, u32), T>), _>(lists.len(), self.meter)?;
        }
        self.memory
            .enter::<((Digest, u32), T), _>(listed, self.meter)?;
        lists.entry(node).or_default().insert(place, item);
        Ok(())
    }

    /// Makes room in the walk for one relation more.
    fn widen(&mut self, graph: &mut Graph) -> Result<(), Stop> {
        let meter = &mut *self.meter;
        let entries = graph.index.len();
        self.memory.enter::<(Node, usize), _>(entries, meter)?;
        self.memory.grow(&mut graph.nodes, 1, meter)?;
        self.memory.grow(&mut graph.reads, 1, meter)?;
        self.memory.grow(&mut graph.low, 1, meter)?;
        self.memory.grow(&mut graph.open, 1, meter)?;
        self.memory.grow(&mut graph.stack, 1, meter)?;
        self.memory.grow(&mut graph.parts, 1, meter)?;
        // A relation is in one group, and there are at most as many groups.
        self.memory.hold(lists_bytes::<usize>(1, 1), meter)
    }

    /// The asserted claims about each of some signed relations, each with
    /// its position.
    fn about(&mut self, nodes: &[Node], stated: &Stated<'a>) -> Result<Claims<'a>, Stop> {
        let listed = bytes_of::<Vec<(u32, &Claim)>>(nodes.len());
        self.memory.hold(listed, self.meter)?;
        let mut claims = Claims::with_capacity(nodes.len());
        for node in nodes {
            let listed = stated.get(node);
            let number = listed.map_or(0, BTreeMap::len);
            let size = bytes_of::<(u32, &Claim)>(number);
            self.memory.hold(size, self.meter)?;
            let mut about = Vec::with_capacity(number);
            let listed = listed.into_iter().flatten();
            about.extend(listed.map(|(&(_, place), &claim)| (place, claim)));
            claims.push(about);
        }
        Ok(claims)
    }

    /// The key of a row.
    pub(crate) fn key(&self, row: &[TermId]) -> Result<Key, Halt> {
        Ok(key(self.theory.terms(), row)?)
    }

    /// The arguments of an atom that has no variable.
    pub(crate) fn ground(&mut self, atom: &SignedAtom) -> Result<Box<[TermId]>, Halt> {
        let mark = self.memory.held();
        let slots = self.operands(atom, &mut [])?;
        let boxed = bytes_of::<TermId>(slots.len());
        self.memory.hold(boxed, self.meter)?;
        let mut row = Vec::with_capacity(slots.len());
        row.extend(slots.iter().filter_map(constant));
        let kept = mark.saturating_add(boxed);
        self.memory.rewind(kept, self.meter);
        Ok(row.into())
    }

    /// Reads the asserted claims about one relation whose scope has a
    /// weight, in the order of their identities. The list is held as memory
    /// at [`listed`].
    pub(crate) fn stating(
        &mut self,
        program: &Program<'_>,
        node: usize,
        weight: &dyn Fn(ScopeId) -> Weight,
    ) -> Result<Vec<Stating>, Halt> {
        let mut read = Vec::new();
        for &(position, claim) in program.claims.get(node).into_iter().flatten() {
            self.meter.reserve(1)?;
            let weight = weight(claim.scope);
            if weight != 0 {
                let mark = self.memory.held();
                let row = self.ground(&claim.content)?;
                self.meter.reserve(row.len() as u64)?;
                grow(&mut read, 1, self.meter)?;
                let boxed = bytes_of::<(Digest, TermId)>(row.len());
                self.meter.hold(Quantity::Memory, boxed)?;
                read.push((position, weight, self.key(&row)?, row));
                self.memory.rewind(mark, self.meter);
            }
        }
        Ok(read)
    }

    /// The asserted claims about one relation as a batch: each row with
    /// the weights of the scopes that state it. The batch is held as memory
    /// at [`Batch::memory`].
    pub(crate) fn weigh(
        &mut self,
        program: &Program<'_>,
        node: usize,
        weight: &dyn Fn(ScopeId) -> Weight,
    ) -> Result<Batch, Halt> {
        let read = self.stating(program, node, weight)?;
        let arity = read.first().map_or(0, |(_, _, key, _)| key.len());
        let most = Relation::<Weight>::most(read.len(), arity);
        self.meter.hold(Quantity::Memory, most)?;
        let listed = listed(&read);
        let mut batch = Batch::new();
        for (_, weight, key, row) in read {
            batch.add(key, row, weight);
        }
        let spare = most.saturating_sub(batch.memory());
        self.meter
            .release(Quantity::Memory, listed.saturating_add(spare));
        Ok(batch)
    }

    /// The arguments of an atom of a rule. Marks in `bound` each variable
    /// of the rule that the atom reads.
    pub(crate) fn operands(
        &mut self,
        atom: &SignedAtom,
        bound: &mut [bool],
    ) -> Result<Vec<Slot<TermId>>, Halt> {
        let arguments = self.theory.arguments(atom.term)?;
        self.meter.reserve(arguments.len() as u64)?;
        let size = bytes_of::<Slot<TermId>>(arguments.len());
        self.memory.hold(size, self.meter)?;
        let width = u32::try_from(bound.len()).unwrap_or(u32::MAX);
        let read = |(position, &argument): (usize, &TermId)| {
            let operand = self.theory.operand(argument, width)?;
            match operand {
                Some(Operand::Constant(term)) => Ok(Slot::Constant(term)),
                Some(Operand::Variable(variable)) => {
                    let place = usize::try_from(variable).ok();
                    if let Some(flag) = place.and_then(|at| bound.get_mut(at)) {
                        *flag = true;
                    }
                    Ok(Slot::Variable(variable))
                }
                None => {
                    let atom = atom.occurrence;
                    let position = u32::try_from(position).unwrap_or(u32::MAX);
                    Err(Halt::Unsupported(Unsupported::Operand { atom, position }))
                }
            }
        };
        entailkit_core::listed(arguments.iter().enumerate().map(read))
    }

    /// The arguments of an atom of the head of a rule, as
    /// [`Reader::operands`] reads them. An argument that builds a triple term
    /// is read as a variable after those of the rule, the `before` triple
    /// terms of the atoms before and those of `built`, and its parts are
    /// added there.
    pub(crate) fn head(
        &mut self,
        atom: &SignedAtom,
        bound: &mut [bool],
        before: usize,
        built: &mut Vec<Parts>,
    ) -> Result<Vec<Slot<TermId>>, Halt> {
        let arguments = self.theory.arguments(atom.term)?;
        let width = u32::try_from(bound.len()).unwrap_or(u32::MAX);
        self.meter.reserve(arguments.len() as u64)?;
        self.memory
            .hold(bytes_of::<Slot<TermId>>(arguments.len()), self.meter)?;
        let mut slots = Vec::with_capacity(arguments.len());
        for (position, &argument) in (0_u32..).zip(arguments) {
            if let Some(parts) = self.theory.construction(argument, width)? {
                let number = before.saturating_add(built.len());
                let number = u32::try_from(number).unwrap_or(u32::MAX);
                slots.push(Slot::Variable(width.saturating_add(number)));
                self.memory.grow(built, 1, self.meter)?;
                built.push(parts.map(|part| slot(part, bound)));
                continue;
            }
            let operand = self.theory.operand(argument, width)?;
            let atom = atom.occurrence;
            let operand = operand.ok_or(Unsupported::Operand { atom, position })?;
            slots.push(slot(operand, bound));
        }
        Ok(slots)
    }

    /// Lists the rules by the signed relation of their head.
    fn heads(&mut self) -> Result<Heads<'a>, Halt> {
        let theory = self.theory;
        let mut heads = Heads::new();
        for (position, rule) in (0_u32..).zip(theory.rules()) {
            self.meter.reserve(1)?;
            let head = definite(self.theory, rule, position)?;
            let node = (head.sign, head.relation);
            self.list(&mut heads, node, (rule.identity, position), rule)?;
        }
        Ok(heads)
    }

    /// Lists the asserted claims by signed relation.
    fn stated(&mut self) -> Result<Stated<'a>, Halt> {
        let theory = self.theory;
        let mut stated = Stated::new();
        for (position, claim) in (0_u32..).zip(theory.claims()) {
            self.meter.reserve(1)?;
            if claim.force == Force::Asserted {
                let node = (claim.content.sign, claim.content.relation);
                self.list(&mut stated, node, (claim.identity, position), claim)?;
            }
        }
        Ok(stated)
    }

    /// Numbers a signed relation and every relation it depends on, and
    /// groups those that depend on each other. Returns the number of the
    /// relation.
    fn explore(&mut self, graph: &mut Graph, heads: &Heads<'a>, root: Node) -> Result<usize, Halt> {
        if let Some(&known) = graph.index.get(&root) {
            return Ok(known);
        }
        let reads = self.reads(heads, root)?;
        self.widen(graph)?;
        let first = graph.enter(root, reads);
        let number = first.0;
        let mut frames = Vec::new();
        self.memory.grow(&mut frames, 1, self.meter)?;
        frames.push(first);
        while let Some((node, pending, taken)) = frames.last_mut() {
            let node = *node;
            let target = pending.get(*taken).copied();
            *taken += 1;
            let target = target.map(|target| (target, graph.index.get(&target).copied()));
            match target {
                Some((_, Some(seen))) => graph.link(node, seen),
                Some((target, None)) => {
                    let reads = self.reads(heads, target)?;
                    self.widen(graph)?;
                    self.memory.grow(&mut frames, 1, self.meter)?;
                    let frame = graph.enter(target, reads);
                    graph.link(node, frame.0);
                    frames.push(frame);
                }
                None => {
                    frames.pop();
                    let low = graph.low.get(node).copied().unwrap_or(node);
                    if let Some((parent, _, _)) = frames.last() {
                        graph.lower(*parent, low);
                    }
                    graph.close(node);
                }
            }
        }
        Ok(number)
    }

    /// The signed relations the rules of one signed relation read, by rule
    /// identity and then in body order.
    fn reads(&mut self, heads: &Heads<'a>, node: Node) -> Result<Vec<Node>, Halt> {
        self.meter.reserve(1)?;
        let rules = heads.get(&node).into_iter().flatten();
        let number = rules.clone().map(|(_, rule)| rule.body.len()).sum();
        // The numbers of these relations are listed too, one at a time.
        let listed = bytes_of::<Node>(number);
        let listed = listed.saturating_add(lists_bytes::<usize>(1, number));
        self.memory.hold(listed, self.meter)?;
        let mut reads = Vec::with_capacity(number);
        for (_, rule) in rules {
            self.meter
                .reserve(1_u64.saturating_add(rule.body.len() as u64))?;
            let literals = rule.body.iter();
            reads.extend(literals.map(|literal| (literal.sign, literal.relation)));
        }
        Ok(reads)
    }

    /// Reads the rules that conclude the relations of one group.
    fn stratum(
        &mut self,
        graph: &Graph,
        heads: &Heads<'a>,
        part: &[usize],
        home: &[usize],
    ) -> Result<Stratum, Halt> {
        let mut plans = Vec::new();
        self.memory
            .hold(bytes_of::<usize>(part.len()), self.meter)?;
        for &head in part {
            let rules = graph.nodes.get(head).and_then(|node| heads.get(node));
            for (&(_, rule), &law) in rules.into_iter().flatten() {
                self.memory.grow(&mut plans, 1, self.meter)?;
                plans.push(self.plan(rule, law, head, graph, home)?);
            }
        }
        Ok(Stratum {
            nodes: part.into(),
            recursive: plans.iter().any(|plan| !plan.deltas.is_empty()),
            plans,
        })
    }

    /// Reads a rule and checks that its body binds every variable.
    fn plan(
        &mut self,
        rule: u32,
        law: &Rule,
        head: usize,
        graph: &Graph,
        home: &[usize],
    ) -> Result<Plan, Halt> {
        let width = law.variables.len();
        self.meter
            .reserve((width as u64).saturating_add(law.body.len() as u64))?;
        let read = bytes_of::<(Subgoal, usize)>(law.body.len());
        let named = bytes_of::<(bool, Option<usize>, u32)>(width);
        self.memory.hold(read.saturating_add(named), self.meter)?;
        let mut bound = vec![false; width];
        let mut body = Vec::with_capacity(law.body.len());
        let mut deltas = Vec::with_capacity(law.body.len());
        for (place, literal) in law.body.iter().enumerate() {
            let pattern = self.operands(literal, &mut bound)?;
            let source = graph.index.get(&(literal.sign, literal.relation));
            let source = *source.ok_or(Halt::Failed(Mismatch::Foreign))?;
            let inside = home.get(source) == home.get(head);
            if inside {
                deltas.push(place);
            }
            body.push(Subgoal {
                source,
                pattern,
                inside,
            });
        }
        if let Some(free) = bound.iter().position(|flag| !flag) {
            let variable = u32::try_from(free).unwrap_or(u32::MAX);
            return Err(Unsupported::Variable { rule, variable }.into());
        }
        let pattern = self.operands(definite(self.theory, law, rule)?, &mut bound)?;
        let holders = held(width, &pattern);
        let unheld = |variable: &u32| {
            let place = usize::try_from(*variable).ok();
            place.and_then(|at| holders.get(at)) == Some(&None)
        };
        let named = body.iter().flat_map(|subgoal| &subgoal.pattern);
        let mut rest = Vec::with_capacity(width);
        for variable in named.filter_map(variable).filter(unheld) {
            if !rest.contains(&variable) {
                rest.push(variable);
            }
        }
        Ok(Plan {
            rule,
            head,
            width,
            body,
            deltas,
            pattern,
            held: holders,
            rest,
        })
    }

    /// The constants that the rules and the asserted claims of a program
    /// name, each with an id in the order of their digests.
    ///
    /// The claims of every scope are read, so a later selection of scopes
    /// names no other constant. An argument of a claim that is no constant
    /// is passed over: the claim is refused when it comes into force. The
    /// constants in `named` get an id too. That list is dropped, and the
    /// memory after it is given back.
    pub(crate) fn constants(
        &mut self,
        program: &Program<'_>,
        mut named: Vec<TermId>,
    ) -> Result<Dictionary, Halt> {
        let theory = self.theory;
        let mark = self.memory.held().saturating_sub(sized(&named));
        for plan in program.strata.iter().flat_map(|stratum| &stratum.plans) {
            let body = plan.body.iter().map(|subgoal| &subgoal.pattern);
            for pattern in body.chain([&plan.pattern]) {
                self.meter.reserve(pattern.len() as u64)?;
                self.memory.grow(&mut named, pattern.len(), self.meter)?;
                named.extend(pattern.iter().filter_map(constant));
            }
        }
        for &(_, claim) in program.claims.iter().flatten() {
            let arguments = theory.arguments(claim.content.term)?;
            self.meter
                .reserve(1_u64.saturating_add(arguments.len() as u64))?;
            self.memory.grow(&mut named, arguments.len(), self.meter)?;
            for &argument in arguments {
                if let Some(Operand::Constant(term)) = theory.operand(argument, 0)? {
                    named.push(term);
                }
            }
        }
        let dictionary = self.number(&named)?;
        drop(named);
        self.memory.rewind(mark, self.meter);
        Ok(dictionary)
    }

    /// Gives each named term an id in the order of the digests. Terms of
    /// one digest share an id. The dictionary is held as memory.
    ///
    /// The numbering spends the lines of the table of ids and a step for
    /// each name, a step for the digest of each term, and for each term a
    /// line in each pass of the sort and a step to store its id.
    fn number(&mut self, named: &[TermId]) -> Result<Dictionary, Halt> {
        let fault = Halt::Failed(Mismatch::Length);
        let place = |term: TermId| usize::try_from(term.index()).map_err(|_overflow| fault);
        let mut size = 0_usize;
        for &term in named {
            size = size.max(place(term)?.saturating_add(1));
        }
        self.meter
            .reserve(lines(4 * size as u64).saturating_add(named.len() as u64))?;
        let mut scratch = Scratch::default();
        self.meter.hold(Quantity::Memory, bytes_of::<u32>(size))?;
        let mut ranks = vec![u32::MAX; size];
        let mut terms = Vec::new();
        for &term in named {
            let seen = ranks.get_mut(place(term)?).ok_or(fault)?;
            if mem::replace(seen, 0) == u32::MAX {
                self.meter.reserve(1)?;
                scratch.grow(&mut terms, 1, self.meter)?;
                terms.push((self.theory.terms().digest(term)?, term.index(), term));
            }
        }
        let count = terms.len() as u64;
        let passes = u64::from(count.bit_width());
        self.meter
            .reserve(count.saturating_mul(passes.saturating_add(1)))?;
        terms.sort_unstable_by_key(|&(digest, index, _)| (digest, index));
        self.meter
            .hold(Quantity::Memory, bytes_of::<TermId>(terms.len()))?;
        let mut constants: Vec<TermId> = Vec::with_capacity(terms.len());
        let mut before = None;
        for (digest, _, term) in terms {
            if before.replace(digest) != Some(digest) {
                constants.push(term);
            }
            let rank = constants.len().checked_sub(1);
            let rank = rank.and_then(|rank| u32::try_from(rank).ok());
            let rank = rank.filter(|&rank| rank != u32::MAX).ok_or(fault)?;
            *ranks.get_mut(place(term)?).ok_or(fault)? = rank;
        }
        scratch.end(self.meter);
        Ok(Dictionary {
            constants,
            ranks,
            witnesses: Vec::new(),
            quoted: Vec::new(),
        })
    }

    /// Holds the size of some entries and digests of the evidence before
    /// they are built.
    pub(crate) fn prove(&mut self, entries: u64, digests: u64) -> Result<(), Stop> {
        let size = proof_size(entries, digests);
        self.meter.hold(Quantity::ProofBytes, size)
    }
}

/// Reads an operand of a rule and marks the variable it is.
fn slot(operand: Operand, bound: &mut [bool]) -> Slot<TermId> {
    match operand {
        Operand::Constant(term) => Slot::Constant(term),
        Operand::Variable(variable) => {
            let place = usize::try_from(variable).ok();
            if let Some(flag) = place.and_then(|at| bound.get_mut(at)) {
                *flag = true;
            }
            Slot::Variable(variable)
        }
    }
}

/// The constants that name a triple term, each with the parts of the term.
#[cfg(feature = "construction-exercise")]
pub(crate) fn named_terms(
    theory: &PreparedTheory,
) -> impl ExactSizeIterator<Item = (TermId, [TermId; 3])> {
    let structures = theory.structures().iter();
    structures.map(|named| (named.name, named.parts))
}

/// A theory names no triple term without the `construction-exercise` feature.
#[cfg(not(feature = "construction-exercise"))]
pub(crate) fn named_terms(
    _theory: &PreparedTheory,
) -> impl ExactSizeIterator<Item = (TermId, [TermId; 3])> {
    core::iter::empty()
}

/// The head of the rule at a position. Evaluation covers no existential
/// rule, and the list of every rule refuses a theory that holds one.
fn definite<'r>(
    theory: &PreparedTheory,
    rule: &'r Rule,
    position: u32,
) -> Result<&'r SignedAtom, Halt> {
    let part = Unsupported::Existential { rule: position };
    theory.definite_head(rule).ok_or(Halt::Unsupported(part))
}

/// The constant of a position of a pattern.
fn constant(slot: &Slot<TermId>) -> Option<TermId> {
    match *slot {
        Slot::Constant(term) => Some(term),
        Slot::Variable(_) => None,
    }
}

/// The variable of a position of a pattern.
fn variable(slot: &Slot<TermId>) -> Option<u32> {
    match *slot {
        Slot::Constant(_) => None,
        Slot::Variable(variable) => Some(variable),
    }
}

/// The first position of a head pattern that holds each of a number of
/// variables.
fn held(width: usize, pattern: &[Slot<TermId>]) -> Vec<Option<usize>> {
    let mut held = vec![None; width];
    for (position, variable) in pattern.iter().map(variable).enumerate() {
        let place = variable.and_then(|variable| usize::try_from(variable).ok());
        if let Some(slot) = place.and_then(|at| held.get_mut(at)) {
            slot.get_or_insert(position);
        }
    }
    held
}
