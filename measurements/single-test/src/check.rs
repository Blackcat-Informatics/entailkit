// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Only checked receipts change the bounds. A missing receipt leaves its
//! test open, even at the price of an already feasible recommendation.

use super::inventory::{CHALLENGE, Domain, Model, PRICE, Reading};
use super::{Budget, Charge, Fault};

pub(super) const SETS: u8 = 1;
pub(super) const OVERLAP: u8 = 2;
pub(super) const RANGE: u8 = 3;
pub(super) const NONE: u8 = u8::MAX;

#[derive(Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Status {
    Open,
    Minimum,
    Impossible,
    NoRivals,
    Unique,
    IncompleteRivals,
    IncompleteTests,
    Unknown,
    NoModel,
}

fn observe(row: Reading, test: u8, model: Option<Model>) -> Result<u8, Fault> {
    Ok(match test {
        1 => u8::from(row.file == 1),
        2 => u8::from(row.file == 2),
        3 => [[0, 1], [1, 0], [2, 2]][usize::from(row.file)][usize::from(row.strict)],
        4 | 5 => row.file,
        CHALLENGE => match model.ok_or(Fault::Prediction)? {
            Model::Reinspect => [0, 1, 2, 3][usize::from(row.rival)],
        },
        _ => return Err(Fault::Permission),
    })
}

pub(super) struct Record<'a> {
    pub domain: Domain,
    pub rows: &'a [Reading],
    pub rivals: u8,
    remaining: u8,
    best: u8,
    ties: u8,
    proofs: Vec<[u8; 6]>,
}

impl<'a> Record<'a> {
    pub(super) fn new(domain: Domain, rows: &'a [Reading]) -> Self {
        let rivals = rows.iter().fold(0, |mask, r| mask | (1 << r.rival));
        Self {
            domain,
            rows,
            rivals,
            remaining: domain.permitted,
            best: NONE,
            ties: 0,
            proofs: Vec::new(),
        }
    }

    pub(super) fn proofs(&self) -> &[[u8; 6]] {
        &self.proofs
    }

    fn full_sets(&self, test: u8, claimed: [u8; 4], budget: &mut Budget) -> Result<bool, Fault> {
        let mut expected = [0; 4];
        for &row in self.rows {
            budget.pay(Charge::Check, 1)?;
            expected[usize::from(row.rival)] |= 1 << observe(row, test, self.domain.model)?;
        }
        if claimed != expected {
            return Err(Fault::Prediction);
        }
        let mut used = 0;
        for (i, set) in expected.into_iter().enumerate() {
            if (self.rivals & (1 << i) != 0 && set == 0) || set & used != 0 {
                return Ok(false);
            }
            used |= set;
        }
        Ok(true)
    }

    fn collision(&self, test: u8, indices: [u8; 4]) -> Result<(), Fault> {
        let at = |lo, hi| {
            self.rows
                .get(usize::from(u16::from_le_bytes([lo, hi])))
                .copied()
                .ok_or(Fault::Witness)
        };
        let [a, b, c, d] = indices;
        let left = at(a, b)?;
        let right = at(c, d)?;
        if left.rival == right.rival
            || observe(left, test, self.domain.model)? != observe(right, test, self.domain.model)?
        {
            return Err(Fault::Witness);
        }
        Ok(())
    }

    pub(super) fn accept(&mut self, proof: [u8; 6], budget: &mut Budget) -> Result<(), Fault> {
        budget.pay(Charge::Check, 6)?;
        let [test, kind, a, b, c, d] = proof;
        if !(1..=CHALLENGE).contains(&test) || self.remaining & (1 << test) == 0 {
            return Err(Fault::Permission);
        }
        if self.domain.unknown & (1 << test) != 0
            || (test == CHALLENGE && self.domain.model.is_none())
        {
            return Err(Fault::Prediction);
        }
        let feasible = match kind {
            SETS => self.full_sets(test, [a, b, c, d], budget)?,
            OVERLAP => {
                budget.pay(Charge::Check, 2)?;
                self.collision(test, [a, b, c, d])?;
                false
            }
            RANGE => {
                // Each declared alphabet is an upper bound under observe.
                // Nonempty disjoint images require one symbol per rival.
                let symbols = match test {
                    1 | 2 => 2,
                    3..=5 => 3,
                    _ => 4,
                };
                if [a, b, c, d] != [symbols, 0, 0, 0]
                    || u32::from(symbols) >= self.rivals.count_ones()
                {
                    return Err(Fault::Bound);
                }
                false
            }
            _ => return Err(Fault::Witness),
        };
        budget.pay(Charge::Deliver, 1)?;
        self.remaining &= !(1 << test);
        self.proofs.push(proof);
        let price = PRICE[usize::from(test)];
        if feasible && price <= self.best {
            if price < self.best {
                self.ties = 0;
                self.best = price;
            }
            self.ties |= 1 << test;
        }
        Ok(())
    }

    pub(super) fn relevant(&self, test: u8) -> bool {
        self.remaining & (1 << test) != 0 && PRICE[usize::from(test)] <= self.best
    }

    pub(super) fn known(&self, test: u8) -> bool {
        self.domain.unknown & (1 << test) == 0 && (test != CHALLENGE || self.domain.model.is_some())
    }

    pub(super) fn status(&self) -> Status {
        if !self.domain.complete_rivals {
            return Status::IncompleteRivals;
        }
        match self.rivals.count_ones() {
            0 => return Status::NoRivals,
            1 => return Status::Unique,
            _ => (),
        }
        if !self.domain.complete_tests {
            return Status::IncompleteTests;
        }
        if self.relevant(CHALLENGE) && self.domain.model.is_none() {
            return Status::NoModel;
        }
        if (1..=CHALLENGE).any(|t| self.relevant(t) && !self.known(t)) {
            return Status::Unknown;
        }
        if (1..=CHALLENGE).any(|t| self.relevant(t)) {
            return Status::Open;
        }
        if self.best == NONE {
            Status::Impossible
        } else {
            Status::Minimum
        }
    }

    pub(super) fn summary(&self) -> [u8; 5] {
        let lower = if self.domain.complete_tests {
            (1..=CHALLENGE)
                .filter(|&t| self.relevant(t))
                .map(|t| PRICE[usize::from(t)])
                .min()
                .unwrap_or(self.best)
        } else {
            0
        };
        let count = self.domain.permitted.count_ones() - self.remaining.count_ones();
        [
            self.status() as u8,
            lower,
            self.best,
            self.ties,
            count.to_le_bytes()[0],
        ]
    }
}
