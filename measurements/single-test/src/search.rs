// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Propose one complete prediction, one conflicting pair, or one alphabet bound.

use super::check::{NONE, OVERLAP, RANGE, Record, SETS};
use super::inventory::{CHALLENGE, Model, PRICE};
use super::{Budget, Charge, Fault};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Method {
    Scan,
    Overlap,
    Bound,
    Split,
}

/// An index belongs to one family. Only its menus may share predictions.
pub(super) struct Predictions {
    share: bool,
    table: [Vec<u8>; 7],
}

impl Predictions {
    pub(super) fn new(share: bool) -> Self {
        Self {
            share,
            table: std::array::from_fn(|_| Vec::new()),
        }
    }

    fn predict(
        &mut self,
        record: &Record<'_>,
        test: u8,
        index: usize,
        budget: &mut Budget,
    ) -> Result<u8, Fault> {
        budget.pay(Charge::Search, 1)?;
        let cache = &mut self.table[usize::from(test)];
        if let Some(&value) = cache.get(index) {
            return Ok(value);
        }
        budget.pay(Charge::Search, 1)?;
        let row = record.rows[index];
        let value = match test {
            1 => row.file % 2,
            2 => row.file / 2,
            3 if row.file != 2 => row.file ^ u8::from(row.strict),
            3..=5 => row.file,
            CHALLENGE => match record.domain.model.ok_or(Fault::Prediction)? {
                Model::Reinspect => {
                    if row.rival == 3 {
                        3
                    } else {
                        row.file
                    }
                }
            },
            _ => return Err(Fault::Permission),
        };
        if self.share {
            cache.push(value);
        }
        Ok(value)
    }

    fn propose(
        &mut self,
        record: &Record<'_>,
        test: u8,
        method: Method,
        budget: &mut Budget,
    ) -> Result<[u8; 6], Fault> {
        let arity = [0_u8, 2, 2, 3, 3, 3, 4][usize::from(test)];
        if method == Method::Bound && u32::from(arity) < record.rivals.count_ones() {
            return Ok([test, RANGE, arity, 0, 0, 0]);
        }
        let mut first = [None; 4];
        let mut sets = [0_u8; 4];
        for (index, row) in record.rows.iter().enumerate() {
            let color = self.predict(record, test, index, budget)?;
            if method != Method::Scan {
                let (previous, rival) =
                    *first[usize::from(color)].get_or_insert((index, row.rival));
                if row.rival != rival {
                    let [a, b] = u16::try_from(previous)?.to_le_bytes();
                    let [c, d] = u16::try_from(index)?.to_le_bytes();
                    return Ok([test, OVERLAP, a, b, c, d]);
                }
            }
            sets[usize::from(row.rival)] |= 1 << color;
        }
        let [a, b, c, d] = sets;
        Ok([test, SETS, a, b, c, d])
    }

    fn order(
        &mut self,
        record: &Record<'_>,
        method: Method,
        budget: &mut Budget,
    ) -> Result<Vec<(u8, u8, u8)>, Fault> {
        let mut order = Vec::new();
        for test in 1..=CHALLENGE {
            budget.pay(Charge::Search, 1)?;
            if record.relevant(test) && record.known(test) {
                let score = if method == Method::Split {
                    let [_, _, a, b, c, d] = self.propose(record, test, Method::Scan, budget)?;
                    split_score([a, b, c, d], budget)?
                } else {
                    0
                };
                order.push((score, PRICE[usize::from(test)], test));
            }
        }
        // The fixed scan is already ordered. Charge each insertion comparison.
        if method == Method::Split {
            for i in 1..order.len() {
                for k in (1..=i).rev() {
                    budget.pay(Charge::Search, 1)?;
                    if order[k] >= order[k - 1] {
                        break;
                    }
                    order.swap(k, k - 1);
                }
            }
        }
        Ok(order)
    }
}

// Consider each binary cut once up to complement. An ambiguous diagnosis
// belongs to neither side. Charge it alongside the absolute imbalance.
fn split_score(sets: [u8; 4], budget: &mut Budget) -> Result<u8, Fault> {
    let mut best = NONE;
    for cut in 1..8 {
        let mut yes = 0_u8;
        let mut no = 0_u8;
        let mut uncertain = 0;
        for set in sets {
            budget.pay(Charge::Search, 1)?;
            match (set & cut != 0, set & !cut != 0) {
                (true, true) => uncertain += 1,
                (true, false) => yes += 1,
                (false, true) => no += 1,
                (false, false) => (),
            }
        }
        best = best.min(yes.abs_diff(no) + uncertain);
    }
    let uncertain = sets
        .into_iter()
        .map(|set| u8::from(set.count_ones() > 1))
        .sum::<u8>();
    Ok(5 * best + uncertain)
}

pub(super) fn choose(
    method: Method,
    predictions: &mut Predictions,
    record: &mut Record<'_>,
    budget: &mut Budget,
) -> Result<(), Fault> {
    if record.rivals.count_ones() <= 1 {
        return Ok(());
    }
    for (_, _, test) in predictions.order(record, method, budget)? {
        if record.relevant(test) {
            budget.pay(Charge::Search, 1)?;
            let proof = predictions.propose(record, test, method, budget)?;
            budget.pay(Charge::Log, 6)?;
            record.accept(proof, budget)?;
        }
    }
    Ok(())
}
