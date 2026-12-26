// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The text form of a theory of indexed readings and its admission. The
//! README states the grammar and the reasons of a refusal.

use std::collections::{BTreeMap, BTreeSet};

use crate::formula::Formula;

/// The mark that states an unspecified coordinate.
const UNSPECIFIED: &str = "?";
/// The one consequence relation a bridge may name.
const CONSEQUENCE: &str = "signed-rules";

/// One of the two marks of an atom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Mark {
    /// Support.
    Support,
    /// Opposition.
    Opposition,
}

impl Mark {
    /// The sign that writes the mark.
    pub(crate) const fn sign(self) -> char {
        match self {
            Self::Support => '+',
            Self::Opposition => '-',
        }
    }
}

/// How a literal reads its atom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reads {
    /// The atom has the mark.
    Marked(Mark),
    /// The atom has no mark of support.
    Default,
}

/// A relation applied to constants and, in a rule, to variables.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Atom {
    pub(crate) relation: String,
    pub(crate) operands: Vec<String>,
}

impl Atom {
    /// The atom as a theory writes it.
    pub(crate) fn text(&self) -> String {
        if self.operands.is_empty() {
            self.relation.clone()
        } else {
            format!("{}({})", self.relation, self.operands.join(","))
        }
    }
}

/// Whether an operand is a variable of its rule.
pub(crate) fn is_variable(operand: &str) -> bool {
    operand.starts_with(|first: char| first.is_ascii_uppercase())
}

/// An atom with the way it is read.
#[derive(Debug, Clone)]
pub(crate) struct Literal {
    pub(crate) reads: Reads,
    pub(crate) atom: Atom,
}

/// A reading and its four coordinates.
#[derive(Debug)]
pub(crate) struct Reading {
    pub(crate) name: String,
    pub(crate) index: [String; 4],
}

/// A rule and the reading it holds in, or none when it holds in each.
#[derive(Debug)]
pub(crate) struct Rule {
    pub(crate) place: Option<usize>,
    pub(crate) head: (Mark, Atom),
    pub(crate) body: Vec<Literal>,
}

/// A claim of a source in a reading.
#[derive(Debug)]
pub(crate) struct Claim {
    pub(crate) reading: usize,
    pub(crate) source: String,
    pub(crate) mark: Mark,
    pub(crate) atom: Atom,
}

/// A bridge between two readings.
#[derive(Debug)]
pub(crate) struct Bridge {
    pub(crate) name: String,
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) marks: Vec<Mark>,
    pub(crate) atom: Atom,
}

/// A family of readings.
#[derive(Debug)]
pub(crate) struct Family {
    pub(crate) name: String,
    pub(crate) members: Vec<usize>,
}

/// A requested judgment: the reading or the family, and the formula.
#[derive(Debug)]
pub(crate) struct Asked {
    pub(crate) place: usize,
    pub(crate) formula: Formula,
    pub(crate) text: String,
}

/// An admitted theory.
#[derive(Debug, Default)]
pub(crate) struct Theory {
    pub(crate) name: String,
    pub(crate) readings: Vec<Reading>,
    pub(crate) rules: Vec<Rule>,
    pub(crate) claims: Vec<Claim>,
    pub(crate) bridges: Vec<Bridge>,
    pub(crate) families: Vec<Family>,
    pub(crate) asks: Vec<Asked>,
    pub(crate) everys: Vec<Asked>,
    pub(crate) withdraw: Option<String>,
    /// The number of operands of each relation.
    pub(crate) arity: BTreeMap<String, usize>,
    pub(crate) constants: BTreeSet<String>,
    /// Whether a rule reads an atom by default negation.
    pub(crate) defaults: bool,
}

impl Theory {
    /// Every ground atom: each relation applied to the constants.
    pub(crate) fn ground(&self) -> Vec<Atom> {
        let mut atoms = Vec::new();
        for (relation, &arity) in &self.arity {
            let mut rows = vec![Vec::new()];
            for _ in 0..arity {
                rows = rows
                    .into_iter()
                    .flat_map(|row: Vec<String>| {
                        self.constants.iter().map(move |constant| {
                            let mut longer = row.clone();
                            longer.push(constant.clone());
                            longer
                        })
                    })
                    .collect();
            }
            atoms.extend(rows.into_iter().map(|operands| Atom {
                relation: relation.clone(),
                operands,
            }));
        }
        atoms
    }
}

/// The reasons of a refusal, in the order that decides between two.
const REASONS: [&str; 8] = [
    "unbound-index",
    "unknown-reading",
    "duplicate-index",
    "duplicate-name",
    "unknown-family",
    "unknown-consequence",
    "unstratified",
    "malformed",
];

/// The faults found in one theory.
#[derive(Debug, Default)]
struct Faults(BTreeSet<usize>);

impl Faults {
    /// Records a fault by its reason.
    fn add(&mut self, reason: &str) {
        if let Some(position) = REASONS.iter().position(|known| *known == reason) {
            self.0.insert(position);
        }
    }

    /// The reason that decides, if any fault was found.
    fn first(&self) -> Option<&'static str> {
        self.0
            .first()
            .and_then(|&position| REASONS.get(position).copied())
    }
}

/// Whether a word is a name.
fn is_name(word: &str) -> bool {
    !word.is_empty()
        && word
            .chars()
            .all(|next| next.is_ascii_alphanumeric() || next == '_')
}

/// An atom, if the word is one.
pub(crate) fn atom(word: &str) -> Option<Atom> {
    let (relation, operands) = match word.split_once('(') {
        None => (word, Vec::new()),
        Some((relation, rest)) => {
            let inner = rest.strip_suffix(')')?;
            (relation, inner.split(',').map(str::to_owned).collect())
        }
    };
    (is_name(relation) && operands.iter().all(|operand| is_name(operand))).then(|| Atom {
        relation: relation.to_owned(),
        operands,
    })
}

/// A literal, if the word is one.
fn literal(word: &str) -> Option<Literal> {
    let mut characters = word.chars();
    let reads = match characters.next()? {
        '+' => Reads::Marked(Mark::Support),
        '-' => Reads::Marked(Mark::Opposition),
        '~' => Reads::Default,
        _ => return None,
    };
    Some(Literal {
        reads,
        atom: atom(characters.as_str())?,
    })
}

/// A literal with a mark and no variable.
fn ground(word: &str) -> Option<(Mark, Atom)> {
    match literal(word)? {
        Literal {
            reads: Reads::Marked(mark),
            atom,
        } if !atom.operands.iter().any(|operand| is_variable(operand)) => Some((mark, atom)),
        _ => None,
    }
}

/// The lines of one theory, by their first word.
#[derive(Debug, Default)]
struct Lines<'text> {
    readings: Vec<Vec<&'text str>>,
    others: Vec<(&'text str, Vec<&'text str>, &'text str)>,
}

/// What admission builds and checks.
#[derive(Debug, Default)]
struct Admission {
    theory: Theory,
    faults: Faults,
}

impl Admission {
    /// The position of a declared reading.
    fn reading(&mut self, name: &str) -> Option<usize> {
        let found = self
            .theory
            .readings
            .iter()
            .position(|reading| reading.name == name);
        if found.is_none() {
            self.faults.add("unknown-reading");
        }
        found
    }

    /// Records the relation and the constants of an atom.
    fn note(&mut self, atom: &Atom) {
        let known = self
            .theory
            .arity
            .entry(atom.relation.clone())
            .or_insert(atom.operands.len());
        if *known != atom.operands.len() {
            self.faults.add("malformed");
        }
        for operand in &atom.operands {
            if !is_variable(operand) {
                self.theory.constants.insert(operand.clone());
            }
        }
    }

    /// Declares the readings.
    fn readings(&mut self, lines: &[Vec<&str>]) {
        for words in lines {
            let [name, world, standpoint, time, path] = words[..] else {
                self.faults.add("malformed");
                continue;
            };
            let index = [world, standpoint, time, path];
            if !is_name(name)
                || index
                    .iter()
                    .any(|part| !is_name(part) && *part != UNSPECIFIED)
            {
                self.faults.add("malformed");
                continue;
            }
            let index = index.map(str::to_owned);
            let bound = index.iter().all(|part| part != UNSPECIFIED);
            for known in &self.theory.readings {
                if known.name == name {
                    self.faults.add("duplicate-name");
                }
                if bound && known.index == index {
                    self.faults.add("duplicate-index");
                }
            }
            self.theory.readings.push(Reading {
                name: name.to_owned(),
                index,
            });
        }
    }

    /// A rule line after its first word.
    fn rule(&mut self, words: &[&str]) {
        let [place, head, ":-", body @ ..] = words else {
            self.faults.add("malformed");
            return;
        };
        let place = if *place == "each" {
            None
        } else {
            match self.reading(place) {
                Some(reading) => Some(reading),
                None => return,
            }
        };
        let head = literal(head);
        let body: Option<Vec<Literal>> = body
            .iter()
            .enumerate()
            .map(|(position, word)| {
                let last = position + 1 == body.len();
                literal(if last { word } else { word.strip_suffix(',')? })
            })
            .collect();
        let (
            Some(Literal {
                reads: Reads::Marked(mark),
                atom: head,
            }),
            Some(body),
        ) = (head, body)
        else {
            self.faults.add("malformed");
            return;
        };
        let bound: BTreeSet<&String> = body
            .iter()
            .filter(|part| part.reads != Reads::Default)
            .flat_map(|part| &part.atom.operands)
            .collect();
        let free = body
            .iter()
            .map(|part| &part.atom)
            .chain([&head])
            .flat_map(|atom| &atom.operands)
            .any(|operand| is_variable(operand) && !bound.contains(operand));
        if body.is_empty() || free {
            self.faults.add("malformed");
            return;
        }
        self.note(&head);
        for part in &body {
            self.note(&part.atom);
            self.theory.defaults |= part.reads == Reads::Default;
        }
        self.theory.rules.push(Rule {
            place,
            head: (mark, head),
            body,
        });
    }

    /// The reading with these four coordinates.
    fn endpoint(&mut self, index: &[&str]) -> Option<usize> {
        if index.contains(&UNSPECIFIED) {
            self.faults.add("unbound-index");
            return None;
        }
        let found = self
            .theory
            .readings
            .iter()
            .position(|reading| reading.index.iter().eq(index.iter()));
        if found.is_none() {
            self.faults.add("unknown-reading");
        }
        found
    }

    /// A bridge line after its first word.
    fn bridge(&mut self, words: &[&str]) {
        let [name, from @ .., marks, carried, relation] = words else {
            self.faults.add("malformed");
            return;
        };
        let (Some(origin), Some(&"->"), Some(target)) = (from.get(..4), from.get(4), from.get(5..))
        else {
            self.faults.add("malformed");
            return;
        };
        if target.len() != 4 {
            self.faults.add("malformed");
            return;
        }
        let marks = match *marks {
            "+" => vec![Mark::Support],
            "-" => vec![Mark::Opposition],
            "+-" => vec![Mark::Support, Mark::Opposition],
            _ => {
                self.faults.add("malformed");
                return;
            }
        };
        let carried =
            atom(carried).filter(|atom| !atom.operands.iter().any(|operand| is_variable(operand)));
        let Some(carried) = carried.filter(|_| is_name(name)) else {
            self.faults.add("malformed");
            return;
        };
        if self.theory.bridges.iter().any(|known| known.name == *name) {
            self.faults.add("duplicate-name");
        }
        if *relation != CONSEQUENCE {
            self.faults.add("unknown-consequence");
        }
        let from = self.endpoint(origin);
        let to = self.endpoint(target);
        self.note(&carried);
        if let (Some(from), Some(to)) = (from, to) {
            self.theory.bridges.push(Bridge {
                name: (*name).to_owned(),
                from,
                to,
                marks,
                atom: carried,
            });
        }
    }

    /// A request line: the place and the formula that takes the rest.
    fn request(&mut self, family: bool, rest: &str) {
        let Some((place, text)) = rest.trim().split_once(' ') else {
            self.faults.add("malformed");
            return;
        };
        let text: String = text.chars().filter(|next| !next.is_whitespace()).collect();
        let Some(formula) = Formula::parse(&text) else {
            self.faults.add("malformed");
            return;
        };
        for atom in formula.atoms() {
            self.note(atom);
        }
        if family {
            let found = self
                .theory
                .families
                .iter()
                .position(|known| known.name == place);
            match found {
                Some(place) => self.theory.everys.push(Asked {
                    place,
                    formula,
                    text,
                }),
                None => self.faults.add("unknown-family"),
            }
        } else if let Some(place) = self.reading(place) {
            self.theory.asks.push(Asked {
                place,
                formula,
                text,
            });
        }
    }

    /// One line that declares no reading.
    fn line(&mut self, first: &str, words: &[&str], rest: &str) {
        match (first, words) {
            ("rule", _) => self.rule(words),
            ("bridge", _) => self.bridge(words),
            ("claim", [reading, source, content]) => {
                let reading = self.reading(reading);
                match (ground(content), is_name(source)) {
                    (Some((mark, atom)), true) => {
                        self.note(&atom);
                        if let Some(reading) = reading {
                            self.theory.claims.push(Claim {
                                reading,
                                source: (*source).to_owned(),
                                mark,
                                atom,
                            });
                        }
                    }
                    _ => self.faults.add("malformed"),
                }
            }
            ("family", [name, members @ ..]) if is_name(name) => {
                if self.theory.families.iter().any(|known| known.name == *name) {
                    self.faults.add("duplicate-name");
                }
                let members: Vec<usize> = members
                    .iter()
                    .filter_map(|member| self.reading(member))
                    .collect();
                self.theory.families.push(Family {
                    name: (*name).to_owned(),
                    members,
                });
            }
            ("ask", _) => self.request(false, rest),
            ("every", _) => self.request(true, rest),
            ("withdraw", [source]) if is_name(source) && self.theory.withdraw.is_none() => {
                self.theory.withdraw = Some((*source).to_owned());
            }
            _ => self.faults.add("malformed"),
        }
    }

    /// Whether a relation depends on itself through a default negation.
    fn unstratified(&self) -> bool {
        // An edge runs from the relation of a head to each relation its
        // rule reads. A bridge reads only the relation it writes.
        let mut reach: BTreeSet<(&str, &str)> = BTreeSet::new();
        let mut negative: Vec<(&str, &str)> = Vec::new();
        for rule in &self.theory.rules {
            for part in &rule.body {
                let edge = (rule.head.1.relation.as_str(), part.atom.relation.as_str());
                reach.insert(edge);
                if part.reads == Reads::Default {
                    negative.push(edge);
                }
            }
        }
        loop {
            let more: Vec<(&str, &str)> = reach
                .iter()
                .flat_map(|&(from, middle)| {
                    reach
                        .iter()
                        .filter(move |&&(start, _)| start == middle)
                        .map(move |&(_, to)| (from, to))
                })
                .filter(|edge| !reach.contains(edge))
                .collect();
            if more.is_empty() {
                break;
            }
            reach.extend(more);
        }
        negative
            .iter()
            .any(|&(head, read)| head == read || reach.contains(&(read, head)))
    }
}

/// Admits one theory or gives the reason of its refusal.
fn admit(name: &str, lines: &Lines<'_>) -> Result<Theory, &'static str> {
    let mut admission = Admission::default();
    name.clone_into(&mut admission.theory.name);
    if !is_name(name) {
        admission.faults.add("malformed");
    }
    admission.readings(&lines.readings);
    // The families are declared before the requests that name them.
    let order = |first: &str| usize::from(first != "family");
    let mut others: Vec<_> = lines.others.iter().collect();
    others.sort_by_key(|(first, ..)| order(first));
    for (first, words, rest) in others {
        admission.line(first, words, rest);
    }
    if admission.unstratified() {
        admission.faults.add("unstratified");
    }
    match admission.faults.first() {
        Some(reason) => Err(reason),
        None => Ok(admission.theory),
    }
}

/// The theories of a text, each admitted or refused, in order.
pub(crate) fn theories(text: &str, stem: &str) -> Vec<(String, Result<Theory, &'static str>)> {
    let mut found: Vec<(String, Lines<'_>)> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix("== ") {
            found.push((name.trim().to_owned(), Lines::default()));
            continue;
        }
        if found.is_empty() {
            found.push((stem.to_owned(), Lines::default()));
        }
        let Some((_, lines)) = found.last_mut() else {
            continue;
        };
        let (first, rest) = line.split_once(' ').unwrap_or((line, ""));
        let words: Vec<&str> = rest.split_whitespace().collect();
        if first == "reading" {
            lines.readings.push(words);
        } else {
            lines.others.push((first, words, rest));
        }
    }
    found
        .into_iter()
        .map(|(name, lines)| {
            let admitted = admit(&name, &lines);
            (name, admitted)
        })
        .collect()
}
