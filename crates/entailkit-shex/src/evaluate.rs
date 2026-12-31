// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Validation of nodes against the shapes of a plan.
//!
//! The evaluation of nested shapes keeps its own list of frames, so the depth
//! of a schema or of a graph takes no host stack. A shape expression that is
//! met again at the node where it is being checked is assumed to hold there.
//! Such a shape is a declared shape, or a shape expression on a cycle of
//! references and nested shapes, so that every cycle of checks has a state.
//!
//! Admission refuses a negated reference or constraint within a cycle, so an
//! assumption can only help what rests on it. A failure is therefore final. A
//! success that rests on a check under way is itself assumed until that check
//! ends. It
//! becomes final with the success of the first check of its cycle, and is
//! forgotten when a check that it may rest on fails. Each check of a shape at
//! a node thus ends in a final result or waits for one, and a cycle is not
//! walked once for each path through it.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::bytes_of;
use entailkit_evidence::{Charge, Meter};
use entailkit_rdf::Term;

use crate::compile::{Body, arc};
use crate::graph::{Graph, NodeId, Terms, range};
use crate::matcher::{Assignment, Choices, LEFT, Matcher};
use crate::node::Unanswered;
use crate::report::{Finding, Reason, ReasonId, Report, Selector, SlotCount};
use crate::syntax::{Action, Definition, ExprId, Schema, ShapeExpr, ShapeId, TripleExpr, TripleId};
use crate::work::Work;
use crate::{Fault, Plan};

/// Where an action runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occasion<'a> {
    /// Once in a validation, before any node is checked.
    Start,
    /// A shape or a group of triple expressions matched at the node.
    Matched {
        /// The node.
        node: Term<'a>,
    },
    /// A constraint matched one triple at the node.
    Triple {
        /// The node.
        node: Term<'a>,
        /// The predicate of the triple.
        predicate: &'a str,
        /// The node at the other end of the triple.
        value: Term<'a>,
    },
}

/// That a host could not run an action. It ends the validation and is no
/// verdict on a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Interrupted;

/// The semantic actions of a host.
///
/// The start actions run once in each validation, in order. The actions of a
/// shape run each time its triple expression matches: those of each
/// constraint once for each triple that it matched, by the order of the
/// constraints and then of the triples, then those of each group in which a
/// triple took part, a whole before its parts, and then those of the shape.
///
/// When an action of a constraint fails, the triple is matched in another way,
/// and when one of a group fails, no triple takes part in that group. The
/// actions of the next match then run from the first, so an action can run
/// again on the same occasion, and it has to give the same result.
///
/// A triple satisfies a constraint only if the actions of the constraint
/// succeed for it, and `EXTRA` lets a triple stay that satisfies none. When no
/// match is left, the actions of the constraints that admit the value of such
/// a triple therefore run for it, also where no match chose them.
pub trait Actions {
    /// Runs an action and returns whether it succeeds. An action that fails
    /// makes what it belongs to fail. A host returns `true` for a name that
    /// it does not know.
    ///
    /// # Errors
    ///
    /// Returns [`Interrupted`] when the host cannot run the action.
    fn run(&mut self, action: &Action, occasion: &Occasion<'_>) -> Result<bool, Interrupted>;
}

/// A host that knows no action, so that each succeeds.
#[derive(Debug, Clone, Copy, Default)]
pub struct Inert;

impl Actions for Inert {
    fn run(&mut self, _: &Action, _: &Occasion<'_>) -> Result<bool, Interrupted> {
        Ok(true)
    }
}

/// That something holds, or why it does not.
type Outcome = Result<(), ReasonId>;

/// What is known of a shape at a node.
#[derive(Clone, Copy)]
enum State {
    /// It is being checked, or it holds if one that is being checked does. The
    /// number counts the checks that began before its own.
    Assumed(usize),
    Settled(Outcome),
}

/// What an evaluation still has to do. Every frame but the first kind waits
/// for the outcome of the one above it.
#[derive(Clone, Copy)]
enum Frame<'p> {
    Expr(NodeId, ExprId),
    /// The parts that follow.
    And(NodeId, &'p [ExprId]),
    /// The parts that follow, and the reasons gathered before the first.
    Or(NodeId, &'p [ExprId], usize),
    Not(ExprId),
    /// A shape expression at a node, with its number and the lowest number
    /// that the frame below relies on.
    Checked(NodeId, ExprId, usize, usize),
    /// The last of the neighbourhoods under way.
    Match,
}

/// A triple at a node, by its group and the node at its other end. A loop
/// at the node is one triple, and it has a second group when an inverse
/// constraint names its predicate too. `may_leave` says whether the triple
/// may stay when it satisfies no constraint, and `freed` whether the actions
/// showed that it satisfies none.
#[derive(Clone, Copy)]
struct Arc {
    group: u32,
    twin: Option<u32>,
    value: NodeId,
    may_leave: bool,
    freed: bool,
}

/// A neighbourhood under way.
struct Matching<'p> {
    node: NodeId,
    expr: ExprId,
    body: &'p Body,
    /// The triples that leave the node, and then those that enter it.
    arcs: Vec<Arc>,
    leaving: usize,
    /// The triple in question and the place of the slot in its group.
    at: usize,
    place: usize,
    slots: Vec<u32>,
    ends: Vec<u32>,
    /// Why the last value failed.
    failure: Option<ReasonId>,
    /// What the parts under way held before this one.
    mark: u64,
}

impl Matching<'_> {
    /// The slot in question for the triple in question, if one is left.
    fn slot(&self) -> Option<u32> {
        let arc = self.arcs.get(self.at)?;
        let group = self.body.groups.get(arc.group as usize)?;
        let own = group.end.saturating_sub(group.first) as usize;
        if self.place < own {
            let run = self.body.grouped.get(range(group.first, group.end))?;
            return run.get(self.place).copied();
        }
        let twin = self.body.groups.get(arc.twin? as usize)?;
        let run = self.body.grouped.get(range(twin.first, twin.end))?;
        run.get(self.place - own).copied()
    }

    fn choices(&self) -> Choices<'_> {
        Choices {
            slots: &self.slots,
            ends: &self.ends,
            leaving: self.leaving,
        }
    }

    /// Whether a triple that has to be matched has no slot any more. `whole`
    /// holds the ends of the runs before any slot was taken away.
    fn stuck(&self, whole: &[u32]) -> bool {
        let (mut had, mut has) = (0, 0);
        let runs = self.arcs.iter().zip(whole).zip(&self.ends);
        runs.take(self.leaving).any(|((arc, &before), &after)| {
            let lost = before > had && after == has;
            (had, has) = (before, after);
            lost && !arc.freed
        })
    }

    /// Takes away the slots that a failed action rules out.
    fn rule_out(&mut self, ruled: Ruled) {
        if let Ruled::Triple(triple) = ruled
            && let Some(arc) = self.arcs.get_mut(triple)
        {
            arc.freed = true;
        }
        let (mut from, mut kept, mut gone) = (0_usize, 0_usize, 0_u32);
        for (triple, end) in self.ends.iter_mut().enumerate() {
            let run = from..*end as usize;
            from = run.end;
            for at in run {
                let Some(&slot) = self.slots.get(at) else {
                    return;
                };
                let out = match ruled {
                    Ruled::Constraint(of, constraint) => {
                        of == triple && self.body.slots.get(slot as usize) == Some(&constraint)
                    }
                    Ruled::Group(first, end) => (first..end).contains(&slot),
                    Ruled::Triple(of) => of == triple,
                    Ruled::Shape => true,
                };
                if out {
                    gone += 1;
                } else {
                    if let Some(place) = self.slots.get_mut(kept) {
                        *place = slot;
                    }
                    kept += 1;
                }
            }
            *end -= gone;
        }
        self.slots.truncate(kept);
    }
}

/// What a failed action rules out. An action depends on its occasion alone, so
/// it fails in every assignment that runs it on the same one.
#[derive(Clone, Copy)]
enum Ruled {
    /// The triple at the constraint.
    Constraint(usize, TripleId),
    /// The triple at every constraint, so that it is left under `EXTRA`.
    Triple(usize),
    /// Every triple at the slots from the first up to the second.
    Group(u32, u32),
    /// Every assignment.
    Shape,
}

struct Evaluation<'p, 'g, 'm> {
    plan: &'p Plan<'p>,
    schema: &'p Schema,
    graph: &'p Graph<'g>,
    actions: &'m mut dyn Actions,
    work: Work<'m>,
    /// The nodes asked about that the graph does not hold, with their parts.
    /// Their numbers follow those of the graph. A node keeps its number for the
    /// whole call, so its settled checks serve when it is named again.
    absent: Terms<'g>,
    states: BTreeMap<(NodeId, ExprId), State>,
    /// The most states held at one time.
    states_held: usize,
    /// How many checks of a shape began.
    begun: usize,
    /// The lowest number that the shape being checked relies on.
    low: usize,
    /// The shapes that hold on an assumption, by the end of their checks.
    assumed: Vec<(NodeId, ExprId, usize)>,
    frames: Vec<Frame<'p>>,
    gathered: Vec<ReasonId>,
    matchings: Vec<Matching<'p>>,
    reasons: Vec<Reason<'g>>,
    /// The bytes that the reasons request beside their list.
    boxed: u64,
}

/// Validates each node of a map against its shape.
pub(crate) fn validate<'g>(
    plan: &Plan<'_>,
    graph: &Graph<'g>,
    map: &[(Term<'g>, Selector<'g>)],
    actions: &mut dyn Actions,
    meter: &mut dyn Meter,
) -> Result<Report<'g>, Fault> {
    meter.attribute(Charge::Search);
    let mut work = Work::new(meter);
    let listed = bytes_of::<Finding<'g>>(map.len());
    work.hold(listed)?;
    let mut evaluation = Evaluation {
        plan,
        schema: plan.schema(),
        graph,
        actions,
        work,
        absent: Terms::new(graph.len()),
        states: BTreeMap::new(),
        states_held: 0,
        begun: 0,
        low: usize::MAX,
        assumed: Vec::new(),
        frames: Vec::new(),
        gathered: Vec::new(),
        matchings: Vec::new(),
        reasons: Vec::new(),
        boxed: 0,
    };
    let started = evaluation.start()?;
    let mut findings = Vec::with_capacity(map.len());
    for &(node, shape) in map {
        evaluation.work.step()?;
        let outcome = match started {
            Ok(()) => evaluation.select(node, shape)?,
            failed => failed,
        };
        findings.push(Finding {
            node,
            shape,
            reason: outcome.err(),
        });
    }
    let Evaluation {
        reasons,
        boxed,
        work,
        ..
    } = evaluation;
    let bytes = bytes_of::<Reason<'g>>(reasons.capacity());
    let memory = work.end(listed.saturating_add(bytes).saturating_add(boxed));
    Ok(Report {
        findings,
        reasons,
        memory,
    })
}

impl<'p, 'g> Evaluation<'p, 'g, '_> {
    /// Runs the start actions.
    fn start(&mut self) -> Result<Outcome, Fault> {
        for action in &self.schema.start_actions {
            if !self.run(action, &Occasion::Start)? {
                return self.fail(Reason::Start).map(Err);
            }
        }
        Ok(Ok(()))
    }

    fn run(&mut self, action: &Action, occasion: &Occasion<'_>) -> Result<bool, Fault> {
        self.work.step()?;
        let ran = self.actions.run(action, occasion);
        ran.map_err(|Interrupted| Fault::Interrupted(action.name.clone()))
    }

    fn fail(&mut self, reason: Reason<'g>) -> Result<ReasonId, Fault> {
        let id = ReasonId(self.reasons.len());
        self.work.push(&mut self.reasons, reason)?;
        Ok(id)
    }

    /// Checks one node of the map.
    fn select(&mut self, node: Term<'g>, shape: Selector<'g>) -> Result<Outcome, Fault> {
        let present = self.graph.terms();
        let id = self.absent.enter(node, Some(present), &mut self.work)?;
        let first = match shape {
            Selector::Start => self.schema.start.map(|start| self.expr(id, start)),
            Selector::Shape(label) => self.plan.shape(label).map(|shape| self.shape(id, shape)),
        };
        let Some(first) = first else {
            return self.fail(Reason::Unselected).map(Err);
        };
        let mut outcome = first?;
        loop {
            if let Some(settled) = outcome {
                let Some(frame) = self.frames.pop() else {
                    return Ok(settled);
                };
                self.work.step()?;
                outcome = self.resume(frame, settled)?;
            } else {
                // A part that waits is always above what waits for it.
                let Some(Frame::Expr(node, expr)) = self.frames.pop() else {
                    return Err(Fault::Invariant);
                };
                self.work.step()?;
                outcome = self.expr(node, expr)?;
            }
        }
    }

    fn term(&self, node: NodeId) -> Term<'g> {
        let present = self.graph.terms().get(node);
        present
            .or_else(|| self.absent.get(node))
            .unwrap_or(Term::Iri(""))
    }

    /// Puts a frame below the check of a part. `None` states that the part
    /// is next.
    fn wait(
        &mut self,
        frame: Frame<'p>,
        node: NodeId,
        part: ExprId,
    ) -> Result<Option<Outcome>, Fault> {
        self.work.push(&mut self.frames, frame)?;
        self.work.push(&mut self.frames, Frame::Expr(node, part))?;
        Ok(None)
    }

    /// Begins the check of an expression at a node.
    fn expr(&mut self, node: NodeId, expr: ExprId) -> Result<Option<Outcome>, Fault> {
        let schema = self.schema;
        match schema.exprs.get(expr.0) {
            Some(ShapeExpr::And(parts)) => match parts.split_first() {
                Some((&first, rest)) => self.wait(Frame::And(node, rest), node, first),
                None => Ok(Some(Ok(()))),
            },
            Some(ShapeExpr::Or(parts)) => {
                let base = self.gathered.len();
                match parts.split_first() {
                    Some((&first, rest)) => self.wait(Frame::Or(node, rest, base), node, first),
                    None => self.alternatives(base).map(|reason| Some(Err(reason))),
                }
            }
            Some(&ShapeExpr::Not(part)) => self.wait(Frame::Not(expr), node, part),
            Some(&ShapeExpr::Ref(shape)) => self.shape(node, shape),
            Some(ShapeExpr::Node(constraint)) => {
                let term = self.term(node);
                self.work.steps(constraint.members())?;
                let broken = constraint.broken(&term, self.plan.pattern(expr));
                let facet = broken.map_err(|unanswered| match unanswered {
                    Unanswered::Pattern(fault) => Fault::Pattern { expr, fault },
                    Unanswered::Value => Fault::Value(expr),
                })?;
                let Some(facet) = facet else {
                    return Ok(Some(Ok(())));
                };
                let reason = Reason::Node {
                    node: term,
                    expr,
                    facet,
                };
                self.fail(reason).map(|reason| Some(Err(reason)))
            }
            Some(ShapeExpr::Shape(_)) if self.plan.cyclic(expr) => self.check(node, expr),
            Some(ShapeExpr::Shape(shape)) => self.gather(node, expr, shape.closed),
            None => Err(Fault::Invariant),
        }
    }

    /// Goes on with a frame whose part has an outcome.
    fn resume(&mut self, frame: Frame<'p>, outcome: Outcome) -> Result<Option<Outcome>, Fault> {
        match frame {
            Frame::Expr(node, expr) => self.expr(node, expr),
            Frame::And(node, rest) => match (outcome, rest.split_first()) {
                (Ok(()), Some((&next, rest))) => self.wait(Frame::And(node, rest), node, next),
                (outcome, _) => Ok(Some(outcome)),
            },
            Frame::Or(node, rest, base) => {
                let Err(reason) = outcome else {
                    self.gathered.truncate(base);
                    return Ok(Some(Ok(())));
                };
                self.work.push(&mut self.gathered, reason)?;
                match rest.split_first() {
                    Some((&next, rest)) => self.wait(Frame::Or(node, rest, base), node, next),
                    None => self.alternatives(base).map(|reason| Some(Err(reason))),
                }
            }
            Frame::Not(expr) => match outcome {
                Ok(()) => self
                    .fail(Reason::Negated(expr))
                    .map(|reason| Some(Err(reason))),
                Err(_) => Ok(Some(Ok(()))),
            },
            Frame::Checked(node, expr, number, below) => {
                self.settle((node, expr, number), below, outcome)?;
                Ok(Some(outcome))
            }
            Frame::Match => self.value(outcome),
        }
    }

    /// The reason that no part of a disjunction holds: those gathered after
    /// `base`, in the order of the parts.
    fn alternatives(&mut self, base: usize) -> Result<ReasonId, Fault> {
        let parts = self.gathered.get(base..).unwrap_or_default();
        let bytes = bytes_of::<ReasonId>(parts.len());
        self.work.hold(bytes)?;
        self.boxed = self.boxed.saturating_add(bytes);
        let parts = parts.into();
        self.gathered.truncate(base);
        self.fail(Reason::Alternatives(parts))
    }

    /// Begins the check of a declared shape at a node. See [`Self::check`].
    fn shape(&mut self, node: NodeId, shape: ShapeId) -> Result<Option<Outcome>, Fault> {
        let Some(&Definition::Expr(expr)) = self.schema.definitions.get(shape.0) else {
            // Admission refuses a shape without a definition.
            return Err(Fault::Invariant);
        };
        self.check(node, expr)
    }

    /// Begins the check of a shape expression at a node, unless its result is
    /// known or it is already under way.
    fn check(&mut self, node: NodeId, expr: ExprId) -> Result<Option<Outcome>, Fault> {
        match self.states.get(&(node, expr)) {
            Some(&State::Settled(outcome)) => return Ok(Some(outcome)),
            Some(&State::Assumed(number)) => {
                self.low = self.low.min(number);
                return Ok(Some(Ok(())));
            }
            None => {}
        }
        if self.states.len() >= self.states_held {
            let held = self.states_held;
            self.work.enter::<((NodeId, ExprId), State)>(held)?;
            self.states_held = held.saturating_add(1);
        }
        let number = self.begun;
        self.begun += 1;
        self.states.insert((node, expr), State::Assumed(number));
        let below = core::mem::replace(&mut self.low, usize::MAX);
        let frame = Frame::Checked(node, expr, number, below);
        let schema = self.schema;
        match schema.exprs.get(expr.0) {
            // The neighbourhood of a shape expression is gathered here, not by
            // `expr`, which would begin this check again.
            Some(ShapeExpr::Shape(shape)) => {
                self.work.push(&mut self.frames, frame)?;
                self.gather(node, expr, shape.closed)
            }
            _ => self.wait(frame, node, expr),
        }
    }

    /// Ends the check of a shape expression. The checks that began after it
    /// and are only assumed end their list, and share in its result.
    fn settle(
        &mut self,
        (node, expr, number): (NodeId, ExprId, usize),
        below: usize,
        outcome: Outcome,
    ) -> Result<(), Fault> {
        let low = core::mem::replace(&mut self.low, below);
        if outcome.is_ok() && low < number {
            self.work.push(&mut self.assumed, (node, expr, number))?;
            self.low = below.min(low);
            return Ok(());
        }
        while let Some((node, expr, _)) = self.assumed.pop_if(|(_, _, later)| *later > number) {
            self.work.step()?;
            if outcome.is_ok() {
                self.states.insert((node, expr), State::Settled(Ok(())));
            } else {
                self.states.remove(&(node, expr));
            }
        }
        self.states.insert((node, expr), State::Settled(outcome));
        Ok(())
    }

    /// Lists the triples at a node that a shape names, and begins their
    /// values. A triple that leaves the node and that a closed shape does not
    /// name fails it.
    fn gather(
        &mut self,
        node: NodeId,
        expr: ExprId,
        closed: bool,
    ) -> Result<Option<Outcome>, Fault> {
        let (schema, graph) = (self.schema, self.graph);
        let Some(body) = self.plan.body(expr) else {
            return Err(Fault::Invariant);
        };
        let mark = self.work.nested();
        let mut arcs = Vec::new();
        let forward = body.groups.partition_point(|group| !group.inverse);
        let (named, inverse) = body.groups.split_at(forward);
        for &(predicate, value) in graph.leaving(node) {
            self.work.step()?;
            let name = graph.name(predicate);
            let looped = value == node;
            let forward_found = named
                .binary_search_by(|group| arc(schema, group.triple).1.cmp(name))
                .ok();
            let inverse_found = inverse
                .binary_search_by(|group| arc(schema, group.triple).1.cmp(name))
                .ok()
                .map(|at| forward + at);
            // Only a predicate that a constraint names asks for EXTRA.
            let may_leave =
                (forward_found.is_some() || inverse_found.is_some()) && self.extra(expr, name)?;
            let (group, twin) = match (forward_found, inverse_found) {
                (Some(group), inverse) => (Some(group), if looped { inverse } else { None }),
                (None, inverse) if looped => (inverse, None),
                _ => (None, None),
            };
            let Some(group) = group else {
                // Nothing here takes the triple. It may stay only where the
                // shape does not close, or where EXTRA names its predicate.
                let blocked = if inverse_found.is_some() {
                    !may_leave
                } else {
                    closed
                };
                if blocked {
                    self.work.rewind_nested(mark);
                    let reason = Reason::Closed {
                        node: self.term(node),
                        predicate: name,
                    };
                    return self.fail(reason).map(|reason| Some(Err(reason)));
                }
                continue;
            };
            let to_u32 = |at: usize| u32::try_from(at).map_err(|_width| Fault::Width);
            let found = Arc {
                group: to_u32(group)?,
                twin: twin.map(to_u32).transpose()?,
                value,
                may_leave,
                freed: false,
            };
            self.work.push_nested(&mut arcs, found)?;
        }
        let leaving = arcs.len();
        self.gather_entering(node, body, forward, &mut arcs)?;
        let matching = Matching {
            node,
            expr,
            body,
            arcs,
            leaving,
            at: 0,
            place: 0,
            slots: Vec::new(),
            ends: Vec::new(),
            failure: None,
            mark,
        };
        self.proceed(matching)
    }

    /// Whether a shape lists a predicate as `EXTRA`.
    fn extra(&mut self, expr: ExprId, name: &str) -> Result<bool, Fault> {
        let Some(ShapeExpr::Shape(shape)) = self.schema.exprs.get(expr.0) else {
            return Err(Fault::Invariant);
        };
        self.work.steps(shape.extra.len())?;
        Ok(shape.extra.iter().any(|extra| **extra == *name))
    }

    /// Adds the triples that enter the node. A loop at the node is a leaving
    /// triple already, so it is skipped here.
    fn gather_entering(
        &mut self,
        node: NodeId,
        body: &Body,
        forward: usize,
        arcs: &mut Vec<Arc>,
    ) -> Result<(), Fault> {
        let (schema, graph) = (self.schema, self.graph);
        for (at, group) in (0_u32..).zip(&body.groups).skip(forward) {
            self.work.step()?;
            let Some(predicate) = graph.predicate(arc(schema, group.triple).1) else {
                continue;
            };
            for &[_, _, value] in graph.entering(node, predicate) {
                // A loop has been taken as a leaving triple already.
                if value == node {
                    continue;
                }
                self.work.step()?;
                let found = Arc {
                    group: at,
                    twin: None,
                    value,
                    may_leave: true,
                    freed: false,
                };
                self.work.push_nested(arcs, found)?;
            }
        }
        Ok(())
    }

    /// Takes the outcome of the value of a triple.
    fn value(&mut self, outcome: Outcome) -> Result<Option<Outcome>, Fault> {
        let Some(mut matching) = self.matchings.pop() else {
            return Err(Fault::Invariant);
        };
        match outcome {
            Ok(()) => {
                if let Some(slot) = matching.slot() {
                    self.work.push_nested(&mut matching.slots, slot)?;
                }
            }
            Err(reason) => matching.failure = Some(reason),
        }
        matching.place += 1;
        self.proceed(matching)
    }

    /// Finds the slots that each triple may take, up to the next value that
    /// has to be checked, and matches when all are known.
    fn proceed(&mut self, mut matching: Matching<'p>) -> Result<Option<Outcome>, Fault> {
        let schema = self.schema;
        while let Some(&Arc {
            group,
            value,
            may_leave,
            ..
        }) = matching.arcs.get(matching.at)
        {
            self.work.step()?;
            if let Some(slot) = matching.slot() {
                let constraint = matching.body.slots.get(slot as usize);
                let triple = constraint.and_then(|triple| schema.triples.get(triple.0));
                if let Some((
                    _,
                    TripleExpr::Constraint {
                        value: Some(part), ..
                    },
                )) = triple
                {
                    self.work.push(&mut self.matchings, matching)?;
                    return self.wait(Frame::Match, value, *part);
                }
                self.work.push_nested(&mut matching.slots, slot)?;
                matching.place += 1;
                continue;
            }
            let end = u32::try_from(matching.slots.len()).map_err(|_width| Fault::Width)?;
            let taken = end > matching.ends.last().copied().unwrap_or(0);
            let group = matching.body.groups.get(group as usize);
            if let Some(group) = group
                && !taken
                && !may_leave
            {
                let reason = Reason::Unmatched {
                    node: self.term(matching.node),
                    constraint: group.triple,
                    value: self.term(value),
                    because: matching.failure,
                };
                self.work.rewind_nested(matching.mark);
                return self.fail(reason).map(|reason| Some(Err(reason)));
            }
            self.work.push_nested(&mut matching.ends, end)?;
            matching.at += 1;
            matching.place = 0;
        }
        let outcome = self.conclude(&mut matching)?;
        self.work.rewind_nested(matching.mark);
        Ok(Some(outcome))
    }

    /// Matches a neighbourhood whose choices are known, and runs its actions.
    /// Where one fails, matches again without what it rules out. Where nothing
    /// matches, a triple under `EXTRA` whose every constraint has an action
    /// that fails for it is left, because it matches none of them.
    fn conclude(&mut self, matching: &mut Matching<'p>) -> Result<Outcome, Fault> {
        let mut matcher = Matcher::new(self.schema, matching.body, &mut self.work)?;
        let mut mark = self.work.nested();
        let mut first = None;
        // The choices before any was ruled out, and the next triple to ask
        // whether it can be left.
        let mut whole: Option<(Vec<u32>, Vec<u32>)> = None;
        let mut next = 0;
        // Each turn takes a slot from some triple or goes on to a later
        // triple, so the turns end.
        loop {
            let stuck = whole.as_ref().is_some_and(|(_, ends)| matching.stuck(ends));
            let found = if stuck {
                None
            } else {
                let choices = matching.choices();
                matcher.assign(&choices, self.plan.states(), &mut self.work)?
            };
            let refused = if let Some(found) = &found {
                let refused = self.act(matching, found)?;
                if refused.is_none() {
                    return Ok(Ok(()));
                }
                refused
            } else {
                let (slots, ends) = match &whole {
                    Some((slots, ends)) => (slots, ends),
                    None => (&matching.slots, &matching.ends),
                };
                let leaving = matching.leaving;
                let choices = Choices {
                    slots,
                    ends,
                    leaving,
                };
                self.freed(matching, &choices, &mut next)?
            };
            let ran = found.is_some();
            drop(found);
            self.work.rewind_nested(mark);
            let Some((action, ruled)) = refused else {
                break;
            };
            // An action that no match ran does not say why there is none.
            if ran {
                first.get_or_insert(action);
            }
            if matches!(ruled, Ruled::Shape) {
                break;
            }
            let entries = matching.slots.len().saturating_add(matching.ends.len());
            self.work.steps(entries.saturating_mul(2))?;
            if whole.is_none() {
                self.work.hold_nested(bytes_of::<u32>(entries))?;
                mark = self.work.nested();
                whole = Some((matching.slots.clone(), matching.ends.clone()));
            }
            matching.rule_out(ruled);
        }
        match first {
            Some(action) => self.refuse(self.term(matching.node), action),
            None => self.cardinality(matching),
        }
        .map(Err)
    }

    /// The next triple under `EXTRA` that satisfies no constraint, because an
    /// action of each one that admits its value fails, with the first of those
    /// actions. `choices` are the slots whose constraints admit the values.
    fn freed(
        &mut self,
        matching: &Matching<'p>,
        choices: &Choices<'_>,
        next: &mut usize,
    ) -> Result<Option<(&'p Action, Ruled)>, Fault> {
        let leaving = matching.arcs.get(..matching.leaving).unwrap_or_default();
        for (triple, taken) in leaving.iter().enumerate().skip(*next) {
            self.work.step()?;
            *next = triple + 1;
            let run = choices.of(triple);
            if !taken.may_leave || run.is_empty() {
                continue;
            }
            self.work.steps(run.len())?;
            let constraint = |slot: &u32| matching.body.slots.get(*slot as usize).copied();
            let mut constraints = run.iter().filter_map(constraint);
            if constraints.any(|constraint| self.triple_actions(constraint).is_empty()) {
                continue;
            }
            let mut first = None;
            let mut every = true;
            for constraint in run.iter().filter_map(constraint) {
                let Some(action) = self.act_triple(matching.node, constraint, *taken)? else {
                    every = false;
                    break;
                };
                first.get_or_insert(action);
            }
            if let (true, Some(action)) = (every, first) {
                return Ok(Some((action, Ruled::Triple(triple))));
            }
        }
        Ok(None)
    }

    /// The actions of a triple expression.
    fn triple_actions(&self, triple: TripleId) -> &'p [Action] {
        let schema = self.schema;
        let triple = schema.triples.get(triple.0);
        triple.map_or(&[], |(_, triple)| triple.actions())
    }

    /// Runs the actions of a constraint for a triple, up to the first that
    /// fails.
    fn act_triple(
        &mut self,
        node: NodeId,
        constraint: TripleId,
        taken: Arc,
    ) -> Result<Option<&'p Action>, Fault> {
        let occasion = Occasion::Triple {
            node: self.term(node),
            predicate: arc(self.schema, constraint).1,
            value: self.term(taken.value),
        };
        self.run_all(self.triple_actions(constraint), &occasion)
    }

    /// The reason that no assignment matches: the triples that each slot
    /// could be asked to take, by predicate and direction.
    fn cardinality(&mut self, matching: &Matching<'p>) -> Result<ReasonId, Fault> {
        let body = matching.body;
        let bytes = bytes_of::<SlotCount>(body.slots.len());
        self.work.steps(body.slots.len() + matching.arcs.len())?;
        self.work.hold(bytes)?;
        self.boxed = self.boxed.saturating_add(bytes);
        let mut slots: Box<[SlotCount]> = body
            .slots
            .iter()
            .map(|&constraint| SlotCount {
                constraint,
                triples: 0,
            })
            .collect();
        self.work.hold_nested(bytes_of::<u64>(body.groups.len()))?;
        let mut counts = vec![0_u64; body.groups.len()];
        for arc in &matching.arcs {
            for group in [Some(arc.group), arc.twin].into_iter().flatten() {
                if let Some(count) = counts.get_mut(group as usize) {
                    *count += 1;
                }
            }
        }
        for (group, count) in body.groups.iter().zip(counts) {
            let run = body.grouped.get(range(group.first, group.end));
            for &slot in run.unwrap_or_default() {
                if let Some(slot) = slots.get_mut(slot as usize) {
                    slot.triples = count;
                }
            }
        }
        self.fail(Reason::Cardinality {
            node: self.term(matching.node),
            shape: matching.expr,
            slots,
            because: matching.failure,
        })
    }

    /// Runs the actions of an assignment, up to the first that fails, and
    /// returns that one with what it rules out.
    fn act(
        &mut self,
        matching: &Matching<'p>,
        found: &Assignment,
    ) -> Result<Option<(&'p Action, Ruled)>, Fault> {
        let (schema, body) = (self.schema, matching.body);
        let node = self.term(matching.node);
        // The triples by slot, and those of one slot in their own order.
        self.work.steps(found.slots.len())?;
        self.work
            .hold_nested(bytes_of::<(u32, usize)>(found.slots.len()))?;
        let mut taken = Vec::with_capacity(found.slots.len());
        taken.extend(found.slots.iter().copied().zip(0_usize..));
        taken.retain(|&(slot, _)| slot != LEFT);
        taken.sort_unstable();
        for (slot, triple) in taken {
            let constraint = body.slots.get(slot as usize);
            let (Some(&constraint), Some(taken)) = (constraint, matching.arcs.get(triple)) else {
                return Err(Fault::Invariant);
            };
            if let Some(action) = self.act_triple(matching.node, constraint, *taken)? {
                return Ok(Some((action, Ruled::Constraint(triple, constraint))));
            }
        }
        if let Some(refused) = self.act_groups(body, node, &found.counts)? {
            return Ok(Some(refused));
        }
        let Some(ShapeExpr::Shape(shape)) = schema.exprs.get(matching.expr.0) else {
            return Err(Fault::Invariant);
        };
        let refused = self.run_all(&shape.actions, &Occasion::Matched { node })?;
        Ok(refused.map(|action| (action, Ruled::Shape)))
    }

    /// Runs the actions of each group in which a triple took part.
    fn act_groups(
        &mut self,
        body: &'p Body,
        node: Term<'g>,
        counts: &[(u64, u64)],
    ) -> Result<Option<(&'p Action, Ruled)>, Fault> {
        let schema = self.schema;
        // The triples at the slots before each one, so that the triples under
        // a group are one difference.
        self.work
            .steps(counts.len().saturating_add(body.occurrences.len()))?;
        self.work
            .hold_nested(bytes_of::<u64>(counts.len().saturating_add(1)))?;
        let mut before = Vec::with_capacity(counts.len().saturating_add(1));
        before.push(0_u64);
        let mut sum = 0_u64;
        before.extend(counts.iter().map(|&(count, _)| {
            sum = sum.saturating_add(count);
            sum
        }));
        let occasion = Occasion::Matched { node };
        for occurrence in &body.occurrences {
            let group = match schema.triples.get(occurrence.triple.0) {
                Some((_, TripleExpr::Constraint { .. })) | None => continue,
                Some((_, group)) => group.actions(),
            };
            let until = |slot: u32| before.get(slot as usize).copied().unwrap_or_default();
            if !group.is_empty()
                && until(occurrence.end) > until(occurrence.first)
                && let Some(action) = self.run_all(group, &occasion)?
            {
                let ruled = Ruled::Group(occurrence.first, occurrence.end);
                return Ok(Some((action, ruled)));
            }
        }
        Ok(None)
    }

    /// Runs some actions in order, up to the first that fails.
    fn run_all<'a>(
        &mut self,
        actions: &'a [Action],
        occasion: &Occasion<'_>,
    ) -> Result<Option<&'a Action>, Fault> {
        for action in actions {
            if !self.run(action, occasion)? {
                return Ok(Some(action));
            }
        }
        Ok(None)
    }

    /// The reason that an action failed at a node.
    fn refuse(&mut self, node: Term<'g>, action: &Action) -> Result<ReasonId, Fault> {
        let bytes = action.name.len() as u64;
        self.work.hold(bytes)?;
        self.boxed = self.boxed.saturating_add(bytes);
        let name = action.name.clone();
        self.fail(Reason::Action { node, name })
    }
}
