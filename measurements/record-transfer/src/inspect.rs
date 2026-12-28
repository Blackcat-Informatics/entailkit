// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A field observation is deterministic on each surviving record.
//! Keep an incumbent until all cheaper and tied fields have a disposition.

use super::source::{Domain, Request};
use super::{Charge, Fault, Meter};

const PRICES: [u8; 4] = [0, 1, 2, 2];

fn alphabet(q: Request, field: u8) -> u8 {
    match field {
        0 => 1,
        1 => 2,
        2 => q.dimensions().0,
        _ => q.dimensions().1,
    }
}

#[derive(Default)]
pub(super) struct Predictions {
    table: [[Option<u8>; 24]; 4],
}

impl Predictions {
    fn read(
        &mut self,
        q: Request,
        field: u8,
        id: u8,
        share: bool,
        meter: &mut Meter,
    ) -> Result<u8, Fault> {
        meter.pay(Charge::Search, 1)?;
        let entry = &mut self.table[usize::from(field)][usize::from(id)];
        if let Some(value) = *entry {
            return Ok(value);
        }
        meter.pay(Charge::Search, 1)?;
        let s = q.candidate(id);
        let value = match field {
            0 => 0,
            1 => s.second / 2,
            2 => s.first,
            _ => s.second,
        };
        if share {
            *entry = Some(value);
        }
        Ok(value)
    }

    fn order(
        &mut self,
        question: &Choice,
        split: bool,
        share: bool,
        meter: &mut Meter,
    ) -> Result<Vec<(u8, u8)>, Fault> {
        let mut order = Vec::new();
        for field in 0..4 {
            meter.pay(Charge::Search, 1)?;
            if question.open & (1 << field) == 0 {
                continue;
            }
            let mut score = 0;
            if split {
                let mut bins = [0_u8; 8];
                for &id in &question.ids {
                    let value = self.read(question.q, field, id, share, meter)?;
                    bins[usize::from(value)] += 1;
                }
                // The highest symbol stays outside each cut. Exact frequency
                // sums avoid walking the records again for every partition.
                score = u8::try_from(question.ids.len())?;
                let total = score;
                let mut sizes = [0_u8; 128];
                for cut in 1_usize..1 << (alphabet(question.q, field) - 1) {
                    meter.pay(Charge::Search, 1)?;
                    let bit = usize::try_from(cut.trailing_zeros())?;
                    let yes = sizes[cut & (cut - 1)] + bins[bit];
                    sizes[cut] = yes;
                    score = score.min(yes.abs_diff(total - yes));
                }
            }
            order.push((score, field));
        }
        // The field codes are in price order. A split can change it.
        if split {
            for end in 1..order.len() {
                for j in (1..=end).rev() {
                    meter.pay(Charge::Search, 1)?;
                    if order[j - 1] <= order[j] {
                        break;
                    }
                    order.swap(j - 1, j);
                }
            }
        }
        Ok(order)
    }

    fn receipt(
        &mut self,
        question: &Choice,
        field: u8,
        method: u8,
        share: bool,
        meter: &mut Meter,
    ) -> Result<Vec<u8>, Fault> {
        let cap = alphabet(question.q, field);
        if method == 2 && usize::from(cap) < question.ids.len() {
            return Ok(vec![field, 3, cap]);
        }
        let mut result = vec![field, 1];
        let mut first = [None; 8];
        for &id in &question.ids {
            let outcome = self.read(question.q, field, id, share, meter)?;
            if method != 0 {
                let slot = &mut first[usize::from(outcome)];
                if let Some(prev) = *slot {
                    return Ok(vec![field, 2, prev, id]);
                }
                *slot = Some(id);
            }
            result.push(outcome);
        }
        Ok(result)
    }
}

pub(super) struct Choice {
    q: Request,
    ids: Vec<u8>,
    open: u8,
    price: u8,
    best: u8,
}

impl Choice {
    pub(super) fn new(q: Request, meter: &mut Meter) -> Result<Self, Fault> {
        let mut ids = Vec::new();
        for id in 0..q.size() {
            meter.pay(Charge::Check, 1)?;
            if q.forward(id) {
                ids.push(id);
            }
        }
        meter.pay(Charge::Check, u32::try_from(ids.len())?)?;
        if ids.is_empty() {
            return Err(Fault::Coverage);
        }
        let open = match q.view.domain {
            Domain::Pair => 5,
            Domain::Pressure => 15,
            Domain::Population => 13,
        };
        Ok(Self {
            q,
            ids,
            open,
            price: 255,
            best: 0,
        })
    }

    fn prediction(&self, id: u8, field: u8) -> Result<u8, Fault> {
        if !self.ids.contains(&id) {
            return Err(Fault::Witness);
        }
        let width = self.q.dimensions().1;
        Ok(match field {
            0 => 0,
            1 => u8::from(id % width >= 2),
            2 => id / width,
            _ => id % width,
        })
    }

    pub(super) fn accept(&mut self, proof: &[u8], meter: &mut Meter) -> Result<(), Fault> {
        let (&field, data) = proof.split_first().ok_or(Fault::Witness)?;
        if field >= 4 || self.open & (1 << field) == 0 {
            return Err(Fault::Witness);
        }
        meter.pay(Charge::Check, u32::try_from(proof.len())?)?;
        let feasible = match data {
            [1, values @ ..] if values.len() == self.ids.len() => {
                meter.pay(Charge::Check, u32::try_from(values.len())?)?;
                let mut seen = 0_u16;
                for (&id, &value) in self.ids.iter().zip(values) {
                    if self.prediction(id, field)? != value {
                        return Err(Fault::Witness);
                    }
                    seen |= 1 << value;
                }
                usize::try_from(seen.count_ones())? == self.ids.len()
            }
            [2, a, b] if a != b => {
                meter.pay(Charge::Check, 2)?;
                if self.prediction(*a, field)? != self.prediction(*b, field)? {
                    return Err(Fault::Witness);
                }
                false
            }
            [3, width] => {
                let alphabets = match self.q.view.domain {
                    Domain::Pair => [1, 0, 3, 0],
                    Domain::Pressure => [1, 2, 2, 4],
                    Domain::Population => [1, 0, 3, 8],
                };
                if *width != alphabets[usize::from(field)] || usize::from(*width) >= self.ids.len()
                {
                    return Err(Fault::Witness);
                }
                false
            }
            _ => return Err(Fault::Witness),
        };
        meter.pay(Charge::Deliver, 1)?;
        self.open &= !(1 << field);
        let price = PRICES[usize::from(field)];
        if feasible && price <= self.price {
            if price < self.price {
                self.best = 0;
            }
            self.price = price;
            self.best |= 1 << field;
        }
        Ok(())
    }

    pub(super) fn answer(&self) -> [u8; 4] {
        if self.ids.len() == 1 {
            return [3, 0, 0, 0];
        }
        let pending = (0..4)
            .filter(|&f| self.open & (1 << f) != 0)
            .map(|f| PRICES[f])
            .min();
        let lower = pending.unwrap_or(255).min(self.price);
        let status = if pending.is_some_and(|v| v <= self.price) {
            0
        } else if self.best == 0 {
            2
        } else {
            1
        };
        [status, lower, self.price, self.best]
    }

    pub(super) fn search(
        &mut self,
        cache: &mut Predictions,
        method: u8,
        share: bool,
        data: &mut Vec<u8>,
        meter: &mut Meter,
    ) -> Result<(), Fault> {
        if self.ids.len() == 1 {
            return Ok(());
        }
        for (_, field) in cache.order(self, method == 3, share, meter)? {
            if PRICES[usize::from(field)] > self.price {
                continue;
            }
            meter.pay(Charge::Search, 1)?;
            let proof = cache.receipt(self, field, method, share, meter)?;
            meter.pay(Charge::Log, u32::try_from(proof.len())? + 1)?;
            self.accept(&proof, meter)?;
            data.push(u8::try_from(proof.len())?);
            data.extend(proof);
        }
        Ok(())
    }
}
