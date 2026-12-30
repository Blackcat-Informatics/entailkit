// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The check of the truth value of a sentence in a finite structure.
//!
//! The check plays the strategy against every move of the other side. It
//! reads one choice where the strategy has to choose and visits every part
//! and every element elsewhere. It compares the value of each atom that it
//! reaches with the value that is defended there, and it decides no value
//! itself.

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::fmt;

use entailkit_core::{Digest, Quantity, Scratch, bytes_of};
use entailkit_evidence::{Charge, Meter, SATISFACTION, Stop, Strategy, StrategyFault};
use entailkit_ir::finite::{Argument, Formula, Structure};
use thin_rust_error::StructuredError;

/// Why a check of a strategy returned no valuation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsettled {
    /// The strategy fails an obligation.
    Fault(StrategyFault),
    /// The check stopped before it finished. The strategy is neither
    /// accepted nor refuted.
    Stopped(Stop),
}

impl fmt::Display for Unsettled {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fault(fault) => fault.fmt(formatter),
            Self::Stopped(stop) => stop.fmt(formatter),
        }
    }
}

impl core::error::Error for Unsettled {}

impl StructuredError for Unsettled {
    thin_rust_error::error_visit! {
        Fault(fault) => "unsettled-fault" { "cause" => Cause(fault) },
        Stopped(stop) => "unsettled-stopped" { "cause" => Cause(stop) },
    }
}

impl From<StrategyFault> for Unsettled {
    fn from(fault: StrategyFault) -> Self {
        Self::Fault(fault)
    }
}

impl From<Stop> for Unsettled {
    fn from(stop: Stop) -> Self {
        Self::Stopped(stop)
    }
}

/// A variable with the element that a quantifier gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    /// The position of the variable.
    pub variable: u32,
    /// The element.
    pub element: u32,
}

/// The checked truth value of a sentence in one interpretation.
///
/// It says nothing about another interpretation, so it does not show that
/// the sentence follows from a theory or contradicts one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Valuation {
    structure: Digest,
    sentence: Digest,
    law: u32,
    holds: bool,
    decisive: u32,
    value: bool,
    assignment: Box<[Binding]>,
}

impl Valuation {
    /// The identity of the interpretation.
    #[must_use]
    pub const fn structure(&self) -> Digest {
        self.structure
    }

    /// The identity of the sentence.
    #[must_use]
    pub const fn sentence(&self) -> Digest {
        self.sentence
    }

    /// The version of the criterion.
    #[must_use]
    pub const fn law(&self) -> u32 {
        self.law
    }

    /// Whether the interpretation satisfies the sentence.
    #[must_use]
    pub const fn holds(&self) -> bool {
        self.holds
    }

    /// The position of the formula that decides the sentence.
    ///
    /// The value of the sentence follows from the value of this formula
    /// under [`Valuation::assignment`]. It is the first formula from the
    /// outside whose value rests on more than one choice: an atom, an
    /// equation, or a formula all of whose parts or elements count. The
    /// strategy holds the choices for those.
    #[must_use]
    pub const fn decisive(&self) -> u32 {
        self.decisive
    }

    /// The value of the decisive formula under the assignment.
    #[must_use]
    pub const fn value(&self) -> bool {
        self.value
    }

    /// The elements chosen for the variables of the quantifiers around the
    /// decisive formula, outermost first. A variable that an inner quantifier
    /// binds again is listed once, with its inner element.
    #[must_use]
    pub fn assignment(&self) -> &[Binding] {
        &self.assignment
    }

    /// The bytes the valuation requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        bytes_of::<Binding>(self.assignment.len())
    }
}

/// Checks that a strategy shows the truth value of a sentence.
///
/// `sentence` is a position among the sentences of the structure. The check
/// takes one step to begin and one for each line of 64 bytes of the elements
/// of the variables. It takes a step for each formula it visits, for each
/// argument, for each element a range is played for, for the end of each such
/// range and for the end of each quantifier. It takes one for each element
/// chosen before the decisive formula. All are attributed to
/// [`Charge::Checking`]. The valuation is held as memory at
/// [`Valuation::memory`].
///
/// # Errors
///
/// Returns [`Unsettled::Fault`] with the first obligation the strategy
/// fails, and [`Unsettled::Stopped`] when the meter refuses a reservation.
pub fn check_sentence(
    structure: &Structure<'_>,
    sentence: u32,
    strategy: &Strategy,
    meter: &mut dyn Meter,
) -> Result<Valuation, Unsettled> {
    meter.attribute(Charge::Checking);
    meter.reserve(1)?;
    let at = sentence as usize;
    let identity = structure.sentences().get(at);
    let Some((&identity, &root)) = identity.zip(structure.input().sentences.get(at)) else {
        return Err(StrategyFault::NoSentence { position: sentence }.into());
    };
    if strategy.law != SATISFACTION {
        return Err(StrategyFault::Law {
            expected: SATISFACTION,
            found: strategy.law,
        }
        .into());
    }
    let (expected, found) = (structure.identity(), strategy.structure);
    if expected != found {
        return Err(StrategyFault::Structure { expected, found }.into());
    }
    let (expected, found) = (identity, strategy.sentence);
    if expected != found {
        return Err(StrategyFault::Sentence { expected, found }.into());
    }
    let variables = structure.input().variables.len();
    let mut memory = Scratch::default();
    let table = bytes_of::<Option<u32>>(variables);
    meter.reserve(table.div_ceil(64))?;
    memory.hold(table, meter)?;
    let mut play = Play {
        structure,
        choices: &strategy.choices,
        assigned: alloc::vec![None; variables],
        tuple: Vec::new(),
        open: Vec::new(),
        decisive: None,
        line: Vec::new(),
        meter,
        memory,
    };
    play.ask(root, strategy.holds)?;
    play.run()?;
    let (decisive, value) = play.decisive.unwrap_or((root, strategy.holds));
    play.innermost()?;
    let Play {
        line,
        meter,
        memory,
        ..
    } = play;
    meter.hold(Quantity::Memory, bytes_of::<Binding>(line.len()))?;
    let assignment = line.as_slice().into();
    memory.end(meter);
    Ok(Valuation {
        structure: structure.identity(),
        sentence: identity,
        law: SATISFACTION,
        holds: strategy.holds,
        decisive,
        value,
        assignment,
    })
}

/// What is still to be shown.
#[derive(Debug, Clone, Copy)]
enum Open {
    /// A formula has a value.
    Value { formula: u32, value: bool },
    /// The body of a quantifier has a value for each element below a number.
    Each {
        variable: u32,
        body: u32,
        value: bool,
        below: u32,
    },
    /// The scope of a quantifier ends.
    Restore { variable: u32, outer: Option<u32> },
}

/// One play of a strategy against every move of the other side.
struct Play<'p, 'a> {
    structure: &'p Structure<'a>,
    /// The choices that are not read yet. The next is the last.
    choices: &'p [u32],
    assigned: Vec<Option<u32>>,
    tuple: Vec<u32>,
    open: Vec<Open>,
    /// The first formula that rests on no single choice, once it is reached.
    decisive: Option<(u32, bool)>,
    /// The elements chosen before the decisive formula, outermost first.
    line: Vec<Binding>,
    meter: &'p mut dyn Meter,
    memory: Scratch,
}

impl Play<'_, '_> {
    fn push(&mut self, open: Open) -> Result<(), Stop> {
        self.memory.grow(&mut self.open, 1, self.meter)?;
        self.open.push(open);
        Ok(())
    }

    fn ask(&mut self, formula: u32, value: bool) -> Result<(), Stop> {
        self.push(Open::Value { formula, value })
    }

    /// Reads the next choice at a formula, which must be below a number.
    fn choose(&mut self, formula: u32, below: usize) -> Result<u32, StrategyFault> {
        let Some((&choice, rest)) = self.choices.split_last() else {
            return Err(StrategyFault::Unanswered { formula });
        };
        self.choices = rest;
        if choice as usize >= below {
            return Err(StrategyFault::Choice { formula, choice });
        }
        Ok(choice)
    }

    /// Leaves the last binding of each variable in the line. Every scope has
    /// ended, so no variable has an element, and the table marks those seen.
    fn innermost(&mut self) -> Result<(), Stop> {
        self.meter.reserve(self.line.len() as u64)?;
        let assigned = &mut self.assigned;
        self.line.reverse();
        self.line.retain(|binding| {
            let seen = &mut assigned[binding.variable as usize];
            seen.replace(binding.element).is_none()
        });
        self.line.reverse();
        Ok(())
    }

    /// Records the decisive formula when it is reached for the first time.
    fn decided(&mut self, formula: u32, value: bool) {
        self.decisive.get_or_insert((formula, value));
    }

    fn run(&mut self) -> Result<(), Unsettled> {
        while let Some(open) = self.open.pop() {
            self.meter.reserve(1)?;
            match open {
                Open::Value { formula, value } => self.value(formula, value)?,
                Open::Restore { variable, outer } => self.assigned[variable as usize] = outer,
                Open::Each {
                    variable,
                    body,
                    value,
                    below,
                } => {
                    if let Some(element) = below.checked_sub(1) {
                        self.assigned[variable as usize] = Some(element);
                        self.push(Open::Each {
                            variable,
                            body,
                            value,
                            below: element,
                        })?;
                        self.ask(body, value)?;
                    }
                }
            }
        }
        let choices = self.choices.len() as u64;
        if choices > 0 {
            return Err(StrategyFault::Unused { choices }.into());
        }
        Ok(())
    }

    /// Reduces the value of a formula to values of its parts.
    fn value(&mut self, at: u32, value: bool) -> Result<(), Unsettled> {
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
                    let element = self.element(argument, at)?;
                    self.tuple.push(element);
                }
                self.settle(at, value, self.structure.holds(relation, &self.tuple))?;
            }
            Formula::Equal(first, second) => {
                self.meter.reserve(2)?;
                let same = self.element(first, at)? == self.element(second, at)?;
                self.settle(at, value, same)?;
            }
            Formula::Not(part) => self.ask(part, !value)?,
            Formula::And(parts) => self.connect(at, parts, value, true)?,
            Formula::Or(parts) => self.connect(at, parts, value, false)?,
            Formula::Implies(first, second) if value => match self.choose(at, 2)? {
                0 => self.ask(first, false)?,
                _ => self.ask(second, true)?,
            },
            Formula::Implies(first, second) => {
                self.decided(at, value);
                self.ask(first, true)?;
                self.ask(second, false)?;
            }
            Formula::Iff(first, second) => {
                self.decided(at, value);
                let holds = self.choose(at, 2)? == 0;
                self.ask(first, holds)?;
                self.ask(second, holds == value)?;
            }
            Formula::ForAll { variable, body } => self.range(at, (variable, body), value, true)?,
            Formula::Exists { variable, body } => self.range(at, (variable, body), value, false)?,
        }
        Ok(())
    }

    /// Compares the value of a formula with no part with the one that is
    /// defended.
    fn settle(&mut self, at: u32, value: bool, found: bool) -> Result<(), StrategyFault> {
        self.decided(at, value);
        if value == found {
            Ok(())
        } else {
            Err(StrategyFault::Refuted { formula: at })
        }
    }

    /// Reduces a connective that has the value `all` exactly when each part
    /// has it.
    fn connect(&mut self, at: u32, parts: &[u32], value: bool, all: bool) -> Result<(), Unsettled> {
        if value != all {
            if parts.is_empty() {
                return Err(StrategyFault::Refuted { formula: at }.into());
            }
            let choice = self.choose(at, parts.len())?;
            return Ok(self.ask(parts[choice as usize], value)?);
        }
        self.decided(at, value);
        for &part in parts {
            self.ask(part, value)?;
        }
        Ok(())
    }

    /// Reduces a quantifier that has the value `all` exactly when its body
    /// has it for each element.
    fn range(
        &mut self,
        at: u32,
        (variable, body): (u32, u32),
        value: bool,
        all: bool,
    ) -> Result<(), Unsettled> {
        let outer = self.assigned[variable as usize];
        self.push(Open::Restore { variable, outer })?;
        let below = self.structure.range(variable);
        if value == all {
            self.decided(at, value);
            return Ok(self.push(Open::Each {
                variable,
                body,
                value,
                below,
            })?);
        }
        let element = self.choose(at, below as usize)?;
        self.assigned[variable as usize] = Some(element);
        if self.decisive.is_none() {
            self.memory.grow(&mut self.line, 1, self.meter)?;
            self.line.push(Binding { variable, element });
        }
        Ok(self.ask(body, value)?)
    }

    /// The element an argument denotes. An admitted sentence is closed and
    /// every admitted name denotes an element, so neither is ever absent.
    fn element(&self, argument: Argument, formula: u32) -> Result<u32, StrategyFault> {
        let element = match argument {
            Argument::Variable(at) => self.assigned[at as usize],
            Argument::Name(at) => self.structure.input().names[at as usize].denotes,
        };
        element.ok_or(StrategyFault::Refuted { formula })
    }
}
