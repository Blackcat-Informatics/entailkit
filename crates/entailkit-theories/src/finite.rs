// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The evaluation of a closed first-order sentence in a finite structure.

use alloc::vec::Vec;

use entailkit_core::{Quantity, Scratch, bytes_of};
use entailkit_evidence::{Charge, Meter, SATISFACTION, Stop, Strategy};
use entailkit_ir::finite::{Argument, Formula, Structure};

/// The choices that fill one line of 64 bytes.
const LINE: usize = 16;

/// Evaluates a sentence of a structure and proposes the strategy that shows
/// its value.
///
/// The evaluation visits parts and elements in order and leaves a formula at
/// the first that settles its value, so the element it chooses is the least
/// one. Its time is at most the product of the sizes of the domains of the
/// nested quantifiers times the size of the sentence. It takes a step for
/// each formula it enters, for each value that a part returns, for each
/// argument and for each line of 64 bytes of the elements of the variables
/// and of the choices it moves, attributed to [`Charge::Search`]. The size of the
/// strategy is held as [`Quantity::ProofBytes`], and its choices as memory.
///
/// # Errors
///
/// Returns the stop of the meter. A stopped evaluation says nothing about
/// the sentence.
///
/// # Panics
///
/// Panics for a position that is not one of a sentence of the structure.
pub fn evaluate(
    structure: &Structure<'_>,
    sentence: u32,
    meter: &mut dyn Meter,
) -> Result<Strategy, Stop> {
    meter.attribute(Charge::Search);
    let root = structure.input().sentences[sentence as usize];
    let variables = structure.input().variables.len();
    let mut memory = Scratch::default();
    let table = bytes_of::<Option<u32>>(variables);
    meter.reserve(table.div_ceil(64))?;
    memory.hold(table, meter)?;
    let mut evaluator = Evaluator {
        structure,
        assigned: alloc::vec![None; variables],
        tuple: Vec::new(),
        choices: Vec::new(),
        frames: Vec::new(),
        meter,
        memory,
    };
    let holds = evaluator.run(root)?;
    let Evaluator {
        choices,
        meter,
        memory,
        ..
    } = evaluator;
    meter.attribute(Charge::Evidence);
    meter.reserve(choices.len().div_ceil(LINE) as u64)?;
    meter.hold(Quantity::ProofBytes, Strategy::size(choices.len()))?;
    meter.hold(Quantity::Memory, bytes_of::<u32>(choices.len()))?;
    let strategy = Strategy {
        law: SATISFACTION,
        structure: structure.identity(),
        sentence: structure.sentences()[sentence as usize],
        holds,
        choices: choices.as_slice().into(),
    };
    drop(choices);
    memory.end(meter);
    Ok(strategy)
}

/// A formula that waits for the value of a part.
#[derive(Debug, Clone, Copy)]
struct Frame {
    formula: u32,
    /// The number of choices when the formula was entered.
    start: usize,
    /// The number of choices when its present part was entered.
    part: usize,
    /// The position of the present part, or the present element.
    at: u32,
    /// The value of the first part of an `Iff`.
    first: bool,
    /// The element of the variable outside a quantifier.
    outer: Option<u32>,
}

/// What a frame does with the value of its part.
enum Next {
    /// The formula has a value.
    Value(bool),
    /// The formula has a value by the choice of this part alone.
    Chosen(bool, u32),
    /// The part after this one is needed.
    More(u32),
}

/// Where an evaluation goes next.
enum Go {
    /// Into a formula.
    Down(u32),
    /// Out of a formula with its value.
    Up(bool),
}

struct Evaluator<'e, 'a> {
    structure: &'e Structure<'a>,
    assigned: Vec<Option<u32>>,
    tuple: Vec<u32>,
    choices: Vec<u32>,
    frames: Vec<Frame>,
    meter: &'e mut dyn Meter,
    memory: Scratch,
}

impl Evaluator<'_, '_> {
    fn run(&mut self, root: u32) -> Result<bool, Stop> {
        let mut go = Go::Down(root);
        loop {
            let value = match go {
                Go::Down(formula) => {
                    go = self.enter(formula)?;
                    continue;
                }
                Go::Up(value) => value,
            };
            let Some(mut frame) = self.frames.pop() else {
                return Ok(value);
            };
            self.meter.reserve(1)?;
            go = match self.step(&mut frame, value) {
                Next::More(at) => {
                    frame.at = at;
                    frame.part = self.choices.len();
                    self.assign(&frame);
                    // The frame returns to the room it left.
                    self.frames.push(frame);
                    Go::Down(self.part(frame.formula, at))
                }
                Next::Value(value) => {
                    self.leave(&frame);
                    Go::Up(value)
                }
                Next::Chosen(value, choice) => {
                    self.leave(&frame);
                    self.keep(&frame)?;
                    self.choose(choice)?;
                    Go::Up(value)
                }
            };
        }
    }

    /// Goes up with the value of a formula that needs no part, or down to the
    /// first part of one whose frame then waits.
    fn enter(&mut self, at: u32) -> Result<Go, Stop> {
        self.meter.reserve(1)?;
        let mut outer = None;
        match self.structure.formula(at) {
            Formula::Atom {
                relation,
                arguments,
            } => {
                self.meter.reserve(arguments.len() as u64)?;
                self.tuple.clear();
                self.memory
                    .grow(&mut self.tuple, arguments.len(), self.meter)?;
                for &argument in arguments {
                    // An admitted argument always denotes an element.
                    self.tuple.extend(self.element(argument));
                }
                return Ok(Go::Up(self.structure.holds(relation, &self.tuple)));
            }
            Formula::Equal(first, second) => {
                self.meter.reserve(2)?;
                return Ok(Go::Up(self.element(first) == self.element(second)));
            }
            Formula::And([]) => return Ok(Go::Up(true)),
            Formula::Or([]) => return Ok(Go::Up(false)),
            Formula::ForAll { variable, .. } | Formula::Exists { variable, .. } => {
                outer = self.assigned[variable as usize];
            }
            Formula::Not(_)
            | Formula::And(_)
            | Formula::Or(_)
            | Formula::Implies(..)
            | Formula::Iff(..) => {}
        }
        let start = self.choices.len();
        let frame = Frame {
            formula: at,
            start,
            part: start,
            at: 0,
            first: false,
            outer,
        };
        self.assign(&frame);
        self.memory.grow(&mut self.frames, 1, self.meter)?;
        self.frames.push(frame);
        Ok(Go::Down(self.part(at, 0)))
    }

    /// The part of a formula at a position. A quantifier has one part.
    fn part(&self, formula: u32, at: u32) -> u32 {
        match self.structure.formula(formula) {
            Formula::And(parts) | Formula::Or(parts) => parts[at as usize],
            Formula::Implies(first, second) | Formula::Iff(first, second) => {
                if at == 0 {
                    first
                } else {
                    second
                }
            }
            Formula::Not(part)
            | Formula::ForAll { body: part, .. }
            | Formula::Exists { body: part, .. } => part,
            // Neither waits for a part.
            Formula::Atom { .. } | Formula::Equal(..) => formula,
        }
    }

    fn step(&self, frame: &mut Frame, value: bool) -> Next {
        let at = frame.at;
        // A formula that is `all` exactly when each of its parts is.
        let each = |parts: usize, all: bool| {
            if value != all {
                Next::Chosen(value, at)
            } else if at as usize + 1 < parts {
                Next::More(at + 1)
            } else {
                Next::Value(all)
            }
        };
        match self.structure.formula(frame.formula) {
            Formula::And(parts) => each(parts.len(), true),
            Formula::Or(parts) => each(parts.len(), false),
            Formula::ForAll { variable, .. } => each(self.structure.range(variable) as usize, true),
            Formula::Exists { variable, .. } => {
                each(self.structure.range(variable) as usize, false)
            }
            Formula::Not(_) => Next::Value(!value),
            Formula::Implies(..) => match (at, value) {
                (0, false) => Next::Chosen(true, 0),
                (0, true) => Next::More(1),
                (_, true) => Next::Chosen(true, 1),
                (_, false) => Next::Value(false),
            },
            Formula::Iff(..) if at == 0 => {
                frame.first = value;
                Next::More(1)
            }
            Formula::Iff(..) => {
                // Both parts keep their choices, and the case is one more.
                frame.part = frame.start;
                Next::Chosen(frame.first == value, u32::from(!frame.first))
            }
            Formula::Atom { .. } | Formula::Equal(..) => Next::Value(value),
        }
    }

    /// Gives the variable of a quantifier its present element.
    fn assign(&mut self, frame: &Frame) {
        if let Formula::ForAll { variable, .. } | Formula::Exists { variable, .. } =
            self.structure.formula(frame.formula)
        {
            self.assigned[variable as usize] = Some(frame.at);
        }
    }

    /// Ends the scope of a quantifier.
    fn leave(&mut self, frame: &Frame) {
        if let Formula::ForAll { variable, .. } | Formula::Exists { variable, .. } =
            self.structure.formula(frame.formula)
        {
            self.assigned[variable as usize] = frame.outer;
        }
    }

    /// Drops the choices of the parts before the present one.
    fn keep(&mut self, frame: &Frame) -> Result<(), Stop> {
        if frame.part > frame.start {
            let moved = self.choices.len() - frame.part;
            self.meter.reserve(moved.div_ceil(LINE) as u64)?;
            self.choices.drain(frame.start..frame.part);
        }
        Ok(())
    }

    fn choose(&mut self, choice: u32) -> Result<(), Stop> {
        self.memory.grow(&mut self.choices, 1, self.meter)?;
        self.choices.push(choice);
        Ok(())
    }

    fn element(&self, argument: Argument) -> Option<u32> {
        match argument {
            Argument::Variable(at) => self.assigned[at as usize],
            Argument::Name(at) => self.structure.input().names[at as usize].denotes,
        }
    }
}
