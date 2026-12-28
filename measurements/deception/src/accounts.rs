// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Evaluate whole alternatives. No generating index, partition or cause
//! name is present on this side of the experiment.

use crate::{Budget, Checked, Fault};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Token {
    atom: u8,
    sign: u8,
    parent: u8,
    quote: bool,
}

#[derive(Default)]
pub(crate) struct Records(BTreeMap<u8, Token>);

impl Records {
    pub(crate) fn insert(
        &mut self,
        id: u8,
        atom: u8,
        sign: u8,
        kind: u8,
        parent: u8,
    ) -> Checked<()> {
        if !matches!(atom, b'p' | b'q')
            || !matches!(sign, b'+' | b'-')
            || !matches!(kind, b'a' | b'c' | b'q')
            || (kind == b'a') != (parent == b'-')
        {
            return Err(Fault::Invalid);
        }
        if parent != b'-' {
            let prior = self.get(parent)?;
            if prior.atom != atom || prior.sign != sign {
                return Err(Fault::Invalid);
            }
        }
        let std::collections::btree_map::Entry::Vacant(slot) = self.0.entry(id) else {
            return Err(Fault::Invalid);
        };
        slot.insert(Token {
            atom,
            sign,
            parent,
            quote: kind == b'q',
        });
        Ok(())
    }

    fn get(&self, id: u8) -> Checked<Token> {
        self.0.get(&id).copied().ok_or(Fault::Invalid)
    }

    fn origin(&self, mut id: u8, mut item: Token, b: &mut Budget) -> Checked<u8> {
        while item.parent != b'-' {
            b.take(2)?;
            id = item.parent;
            item = self.get(id)?;
        }
        Ok(id)
    }

    fn votes(&self, tokens: &str, independent: bool, b: &mut Budget) -> Checked<(i32, i32)> {
        let mut sources = BTreeSet::new();
        let mut totals = (0, 0);
        for id in tokens.bytes() {
            b.take(1)?;
            let item = self.get(id)?;
            if item.atom != b'p' {
                continue;
            }
            if independent || sources.insert(self.origin(id, item, b)?) {
                if item.sign == b'+' {
                    totals.0 += 1;
                } else {
                    totals.1 += 1;
                }
            }
        }
        Ok(totals)
    }

    fn signs(&self, tokens: &str, b: &mut Budget) -> Checked<[u8; 2]> {
        let mut signs = [0; 2];
        for id in tokens.bytes() {
            b.take(1)?;
            let item = self.get(id)?;
            // Quoting a statement is no separate assertion of its content.
            if item.quote {
                continue;
            }
            signs[usize::from(item.atom == b'q')] |= if item.sign == b'+' { 1 } else { 2 };
        }
        Ok(signs)
    }
}

pub(crate) struct Account<'a> {
    pub(crate) file: &'a str,
    pub(crate) members: &'a str,
    pub(crate) readable: &'a str,
    pub(crate) allowed: &'a str,
    pub(crate) used: &'a str,
    pub(crate) frame: &'a str,
    pub(crate) response: &'a str,
}

fn yes(flag: bool) -> &'static str {
    if flag { "yes" } else { "no" }
}

fn utter(rule: &str, p: u8) -> Checked<char> {
    match (rule, p) {
        ("fixed", _) | ("select", 1 | 3) | ("follow", 1) | ("invert", 2) => Ok('+'),
        ("follow", 2) | ("invert", 1) => Ok('-'),
        _ => Err(Fault::Invalid),
    }
}

pub(crate) struct Profile<'a> {
    pub(crate) outcomes: BTreeMap<&'a str, &'a str>,
    pub(crate) evidence: String,
    pub(crate) score: i32,
    pub(crate) replay_visits: usize,
}

impl<'a> Account<'a> {
    fn observe(&self, test: &str, records: &Records, b: &mut Budget) -> Checked<&'a str> {
        b.take(1)?;
        match test {
            "file" => Ok(self.file),
            "frame" => Ok(self.frame),
            "failure" => Ok(yes(records.signs(self.members, b)?[0] & 2 != 0)),
            "access" => Ok(yes(records.signs(self.readable, b)?[1] & 2 != 0)),
            "permission" => Ok(yes(records.signs(self.allowed, b)?[1] & 2 != 0)),
            _ => Err(Fault::Invalid),
        }
    }

    pub(crate) fn evaluate(
        &self,
        records: &Records,
        tests: &[(&'a str, usize)],
        independent: bool,
        b: &mut Budget,
    ) -> Checked<Profile<'a>> {
        b.take(1)?;
        let before = b.left;
        let (pos, neg) = records.votes(self.readable, independent, b)?;
        let replay_visits = before - b.left;
        let [p, q] = records.signs(self.used, b)?;
        if utter(self.response, p)? != '+' {
            return Err(Fault::Invalid);
        }
        let ordinary = self.frame == "assert";
        let held = |v: u8| char::from(b"0+-*"[usize::from(v)]);
        let projected = if ordinary { "+0" } else { "00" };
        let counter = if self.response == "select" {
            "..".to_string()
        } else {
            format!("{}{}", utter(self.response, 1)?, utter(self.response, 2)?)
        };
        let evidence = format!("{}{} {projected} {pos} {neg} {counter}", held(p), held(q));
        let mut outcomes = BTreeMap::new();
        for &(test, _) in tests {
            outcomes.insert(test, self.observe(test, records, b)?);
        }
        Ok(Profile {
            outcomes,
            evidence,
            replay_visits,
            score: pos - neg,
        })
    }
}
