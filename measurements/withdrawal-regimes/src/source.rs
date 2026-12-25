// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The text form of a source: claims, rules and one question.
//!
//! One statement stands on each line, and a line that starts with `#` is a
//! comment.
//!
//! ```text
//! claim <kept|withdrawn> <relation> [<constant>]
//! rule <head-relation> <body-relation> [<body-relation> ...]
//! ask <relation> [<constant>]
//! ```
//!
//! A relation has one arity, none or one, in a whole file, and all relations
//! of one rule have the same arity. Relations that no rule joins to a claim
//! or to the question take one argument. Relations and constants are two
//! namespaces.

use std::collections::BTreeMap;

/// The scope whose claims the second attempt still reads.
pub(crate) const KEPT: &str = "kept";
/// The scope that the second attempt withdraws.
pub(crate) const WITHDRAWN: &str = "withdrawn";

/// An atom: a relation and at most one constant.
#[derive(Debug)]
pub(crate) struct Atom<'text> {
    pub(crate) relation: &'text str,
    pub(crate) constant: Option<&'text str>,
}

/// One claim.
#[derive(Debug)]
pub(crate) struct Claim<'text> {
    pub(crate) scope: &'static str,
    pub(crate) atom: Atom<'text>,
}

/// One rule over one variable, or over none.
#[derive(Debug)]
pub(crate) struct Rule<'text> {
    pub(crate) head: &'text str,
    pub(crate) body: Vec<&'text str>,
}

/// A source whose arities agree.
#[derive(Debug)]
pub(crate) struct Source<'text> {
    pub(crate) claims: Vec<Claim<'text>>,
    pub(crate) rules: Vec<Rule<'text>>,
    pub(crate) question: Atom<'text>,
    /// Whether each relation takes an argument.
    pub(crate) unary: BTreeMap<&'text str, bool>,
}

/// A name, if the word is one.
fn name(word: &str) -> Result<&str, String> {
    let mut characters = word.chars();
    let starts = characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic());
    if starts && characters.all(|next| next.is_ascii_alphanumeric() || next == '_') {
        Ok(word)
    } else {
        Err(format!("`{word}` is no name"))
    }
}

/// The atom of a claim or of the question.
fn atom<'text>(words: &[&'text str]) -> Result<Atom<'text>, String> {
    match *words {
        [relation] => Ok(Atom {
            relation: name(relation)?,
            constant: None,
        }),
        [relation, constant] => Ok(Atom {
            relation: name(relation)?,
            constant: Some(name(constant)?),
        }),
        _ => Err("an atom is a relation and at most one constant".to_owned()),
    }
}

/// The statements of a source before their arities are compared.
#[derive(Default)]
struct Statements<'text> {
    claims: Vec<Claim<'text>>,
    rules: Vec<Rule<'text>>,
    question: Option<Atom<'text>>,
}

impl<'text> Statements<'text> {
    /// Reads one line.
    fn read(&mut self, line: &'text str) -> Result<(), String> {
        if line.starts_with('#') {
            return Ok(());
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            [] => {}
            ["claim", scope, rest @ ..] => {
                let scope = [KEPT, WITHDRAWN]
                    .into_iter()
                    .find(|candidate| candidate == scope)
                    .ok_or_else(|| format!("`{scope}` is no scope"))?;
                let atom = atom(rest)?;
                self.claims.push(Claim { scope, atom });
            }
            ["rule", head, body @ ..] if !body.is_empty() => {
                let head = name(head)?;
                let body = body
                    .iter()
                    .map(|word| name(word))
                    .collect::<Result<_, _>>()?;
                self.rules.push(Rule { head, body });
            }
            ["ask", rest @ ..] => {
                if self.question.replace(atom(rest)?).is_some() {
                    return Err("a second question".to_owned());
                }
            }
            _ => return Err("no statement".to_owned()),
        }
        Ok(())
    }
}

/// Records the arity of a relation, which must be the one it has.
fn record<'text>(
    unary: &mut BTreeMap<&'text str, bool>,
    relation: &'text str,
    takes: bool,
) -> Result<(), String> {
    if *unary.entry(relation).or_insert(takes) == takes {
        Ok(())
    } else {
        Err(format!("`{relation}` has two arities"))
    }
}

/// The arity of every relation. A claim or the question states one, and a
/// rule carries it to all its relations. A relation that no such chain of
/// rules reaches takes one argument.
fn arities<'text>(
    claims: &[Claim<'text>],
    rules: &[Rule<'text>],
    question: &Atom<'text>,
) -> Result<BTreeMap<&'text str, bool>, String> {
    let mut unary = BTreeMap::new();
    for atom in claims.iter().map(|claim| &claim.atom).chain([question]) {
        record(&mut unary, atom.relation, atom.constant.is_some())?;
    }
    // The rules that name each relation.
    let mut uses: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (position, rule) in rules.iter().enumerate() {
        for relation in rule.body.iter().chain([&rule.head]) {
            uses.entry(relation).or_default().push(position);
        }
    }
    let mut reached: Vec<&str> = unary.keys().copied().collect();
    while let Some(relation) = reached.pop() {
        let Some(&takes) = unary.get(relation) else {
            return Err(format!("`{relation}` was reached without an arity"));
        };
        // The rules of a relation are read once, when its arity is known.
        for position in uses.remove(relation).unwrap_or_default() {
            let rule = rules.get(position).ok_or("a rule out of range")?;
            for &other in rule.body.iter().chain([&rule.head]) {
                if !unary.contains_key(other) {
                    reached.push(other);
                }
                record(&mut unary, other, takes)?;
            }
        }
    }
    // What is left joins no claim and not the question, as a part of a class
    // tree does when the cut drops the classes above it. Its rules are rules
    // over one variable.
    for relation in uses.into_keys() {
        unary.insert(relation, true);
    }
    Ok(unary)
}

impl<'text> Source<'text> {
    /// Reads a whole file.
    pub(crate) fn parse(text: &'text str) -> Result<Self, String> {
        let mut statements = Statements::default();
        for (number, line) in (1_usize..).zip(text.lines()) {
            statements
                .read(line)
                .map_err(|error| format!("line {number}: {error}"))?;
        }
        let Statements {
            claims,
            rules,
            question,
        } = statements;
        let question = question.ok_or("no question")?;
        let unary = arities(&claims, &rules, &question)?;
        Ok(Self {
            claims,
            rules,
            question,
            unary,
        })
    }
}
