// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A formula over ground atoms and its value under an algebra.

use crate::source::{Atom, atom, is_variable};

/// The two marks of a value: support and opposition.
pub(crate) type Marks = (bool, bool);

/// How a conjunction or a disjunction treats a gap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Algebra {
    /// Each mark of the whole follows from the marks of the parts.
    Strong,
    /// A part that is a gap makes the whole a gap.
    Weak,
}

/// A formula.
#[derive(Debug, Clone)]
pub(crate) enum Formula {
    /// A ground atom.
    Atom(Atom),
    /// A negation.
    Not(Box<Formula>),
    /// A conjunction.
    And(Box<Formula>, Box<Formula>),
    /// A disjunction.
    Or(Box<Formula>, Box<Formula>),
}

/// A text read from the left.
#[derive(Debug)]
struct Reader<'text> {
    rest: &'text str,
}

impl Reader<'_> {
    /// Takes one character if it is next.
    fn take(&mut self, wanted: char) -> bool {
        match self.rest.strip_prefix(wanted) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    /// A disjunction of conjunctions.
    fn disjunction(&mut self) -> Option<Formula> {
        let mut whole = self.conjunction()?;
        while self.take('|') {
            whole = Formula::Or(Box::new(whole), Box::new(self.conjunction()?));
        }
        Some(whole)
    }

    /// A conjunction of negations and atoms.
    fn conjunction(&mut self) -> Option<Formula> {
        let mut whole = self.unit()?;
        while self.take('&') {
            whole = Formula::And(Box::new(whole), Box::new(self.unit()?));
        }
        Some(whole)
    }

    /// A negation, a bracketed formula or an atom.
    fn unit(&mut self) -> Option<Formula> {
        if self.take('!') {
            return Some(Formula::Not(Box::new(self.unit()?)));
        }
        if self.take('(') {
            let inner = self.disjunction()?;
            return self.take(')').then_some(inner);
        }
        // An atom ends at its closing bracket, or before the next operator
        // when it has no operand.
        let name = self
            .rest
            .find(|next: char| !(next.is_ascii_alphanumeric() || next == '_'))
            .unwrap_or(self.rest.len());
        let end = if self.rest.get(name..)?.starts_with('(') {
            self.rest.find(')')? + 1
        } else {
            name
        };
        let (word, rest) = self.rest.split_at_checked(end)?;
        let found = atom(word)?;
        if found.operands.iter().any(|operand| is_variable(operand)) {
            return None;
        }
        self.rest = rest;
        Some(Formula::Atom(found))
    }
}

impl Formula {
    /// The formula of a text without spaces.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let mut reader = Reader { rest: text };
        let whole = reader.disjunction()?;
        reader.rest.is_empty().then_some(whole)
    }

    /// The atoms of the formula, one for each occurrence.
    pub(crate) fn atoms(&self) -> Vec<&Atom> {
        match self {
            Self::Atom(atom) => vec![atom],
            Self::Not(inner) => inner.atoms(),
            Self::And(left, right) | Self::Or(left, right) => {
                let mut atoms = left.atoms();
                atoms.extend(right.atoms());
                atoms
            }
        }
    }

    /// The value of the formula where `marks` gives the value of an atom.
    pub(crate) fn value(&self, algebra: Algebra, marks: &impl Fn(&Atom) -> Marks) -> Marks {
        match self {
            Self::Atom(atom) => marks(atom),
            Self::Not(inner) => {
                let (support, opposition) = inner.value(algebra, marks);
                (opposition, support)
            }
            Self::And(left, right) | Self::Or(left, right) => {
                let left = left.value(algebra, marks);
                let right = right.value(algebra, marks);
                let gap = |value: Marks| value == (false, false);
                if algebra == Algebra::Weak && (gap(left) || gap(right)) {
                    (false, false)
                } else if matches!(self, Self::And(..)) {
                    (left.0 && right.0, left.1 || right.1)
                } else {
                    (left.0 || right.0, left.1 && right.1)
                }
            }
        }
    }
}
