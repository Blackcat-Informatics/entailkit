// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Produce candidates using complete rows, joined labels or a reduced diagram.
//! Independent checking starts at the typed forward mapping.

use super::source::{Domain, Request};
use super::{Charge, Fault, Meter};

pub(super) const FILTER: u8 = 0;
pub(super) const LABELS: u8 = 1;
pub(super) const DIAGRAM: u8 = 2;

fn filter(q: Request, meter: &mut Meter) -> Result<u64, Fault> {
    let mut members = 0;
    for id in 0..q.size() {
        meter.pay(Charge::Search, 1)?;
        let s = q.candidate(id);
        if !s.alternate && q.valid(s) && q.matches(s) {
            members |= 1 << id;
        }
    }
    Ok(members)
}

// A layout has one positive support per allowed device. Both layouts
// permit devices 2 and 3. The projection fixes the first magnitude.
fn labels(q: Request, meter: &mut Meter) -> Result<u64, Fault> {
    let (left, right) = q.dimensions();
    let binding = q.binding();
    let mut supports = 0;
    for first in 0..left {
        meter.pay(Charge::Search, 1)?;
        if binding[12] == 1 && binding[13] != first {
            continue;
        }
        let allowed = match q.view.domain {
            Domain::Pair => 1,
            Domain::Pressure => 0b1100 | (1_u64 << first),
            Domain::Population => 255,
        };
        let required = if binding[12] == 2 {
            1 << binding[13]
        } else {
            u64::MAX
        };
        supports |= (allowed & required) << (right * first);
    }
    Ok(supports)
}

#[derive(Default)]
pub(super) struct Diagram {
    nodes: Vec<[u8; 3]>,
}

impl Diagram {
    pub(super) fn encode(&mut self, column: u64, bits: u8, meter: &mut Meter) -> Result<u8, Fault> {
        meter.pay(Charge::Search, 1)?;
        if column == 0 {
            return Ok(0);
        }
        if bits == 0 {
            return Ok(1);
        }
        let shift = 1 << (bits - 1);
        let low = self.encode(column & ((1_u64 << shift) - 1), bits - 1, meter)?;
        let high = self.encode(column >> shift, bits - 1, meter)?;
        if low == high {
            return Ok(low);
        }
        let node = [bits - 1, low, high];
        if let Some(found) = self.nodes.iter().position(|n| *n == node) {
            return Ok(u8::try_from(found + 2)?);
        }
        let id = u8::try_from(self.nodes.len() + 2)?;
        self.nodes.push(node);
        Ok(id)
    }

    pub(super) fn bytes(self) -> Vec<u8> {
        self.nodes.into_flattened()
    }

    fn expand(&self, mut node: u8, id: u8) -> bool {
        while node >= 2 {
            let [bit, low, high] = self.nodes[usize::from(node) - 2];
            node = if id & (1 << bit) == 0 { low } else { high };
        }
        node == 1
    }
}

#[derive(Default)]
pub(super) struct Cache {
    diagram: Diagram,
    saved: [Option<u64>; 4],
}

impl Cache {
    pub(super) fn generate(
        &mut self,
        q: Request,
        method: u8,
        meter: &mut Meter,
    ) -> Result<Vec<u8>, Fault> {
        meter.pay(Charge::Search, 1)?;
        let cache = &mut self.saved[usize::from(q.condition)];
        let members = if let Some(known) = *cache {
            known
        } else {
            let result = match method {
                FILTER => filter(q, meter)?,
                LABELS => labels(q, meter)?,
                DIAGRAM => {
                    let relation = labels(q, meter)?;
                    let root = self.diagram.encode(relation, 6, meter)?;
                    let mut values = 0;
                    for id in 0..q.size() {
                        meter.pay(Charge::Search, 1)?;
                        if self.diagram.expand(root, id) {
                            values |= 1 << id;
                        }
                    }
                    values
                }
                _ => return Err(Fault::Request),
            };
            *cache = Some(result);
            result
        };
        Ok((0..q.size())
            .filter(|&id| members & (1 << id) != 0)
            .collect())
    }
}

pub(super) fn verify(
    q: Request,
    data: &[u8],
    explain: bool,
    meter: &mut Meter,
) -> Result<Vec<u8>, Fault> {
    let mut rows = 0_u64;
    let mut left = [0_u8; 3];
    let mut right = [0_u8; 8];
    let mut supplied = data.iter().copied().peekable();
    for id in 0..q.size() {
        meter.pay(Charge::Check, 1)?;
        let claimed = supplied.next_if_eq(&id).is_some();
        if claimed != q.forward(id) {
            return Err(Fault::Coverage);
        }
        if claimed {
            rows |= 1 << id;
            let s = q.candidate(id);
            left[usize::from(s.first)] += 1;
            right[usize::from(s.second)] += 1;
        }
    }
    if supplied.next().is_some() || rows == 0 {
        return Err(Fault::Coverage);
    }
    if !explain {
        return Ok(rows.to_le_bytes().to_vec());
    }

    // A minimal support for one row fixes neither, either or both of the
    // two dropped fields. Unit prices make the two singletons tied.
    let mut keys = [0_u64; 4];
    for &id in data {
        meter.pay(Charge::Check, 1)?;
        let s = q.candidate(id);
        let first = left[usize::from(s.first)] == 1;
        let second = right[usize::from(s.second)] == 1;
        let bit = 1 << id;
        if rows.is_power_of_two() {
            keys[0] |= bit;
        } else if !first && !second {
            keys[3] |= bit;
        } else {
            if first {
                keys[1] |= bit;
            }
            if second {
                keys[2] |= bit;
            }
        }
    }
    Ok(keys.into_iter().flat_map(u64::to_le_bytes).collect())
}

pub(super) fn prune(q: Request, enabled: u8, meter: &mut Meter) -> Result<Vec<u8>, Fault> {
    let mut body = Vec::new();
    for id in 0..q.size() {
        let s = q.candidate(id);
        let mut reason = 0;
        for bit in [4, 2, 1] {
            if enabled & bit == 0 || (bit == 4 && q.condition == 0) {
                continue;
            }
            meter.pay(Charge::Search, 1)?;
            if match bit {
                4 => !q.matches(s),
                2 => !q.valid(s),
                _ => s.alternate,
            } {
                reason = bit;
                break;
            }
        }
        if reason == 0 {
            meter.pay(Charge::Forward, 1)?;
            reason = if q.matches(s) && q.valid(s) && !s.alternate {
                b'+'
            } else {
                b'-'
            };
        }
        body.push(reason);
    }
    Ok(body)
}

pub(super) fn exclusions(
    q: Request,
    body: &[u8],
    enabled: u8,
    meter: &mut Meter,
) -> Result<Vec<u8>, Fault> {
    if body.len() != usize::from(q.size()) {
        return Err(Fault::Coverage);
    }
    let mut excluded = 0_u64;
    for (id, &reason) in (0..q.size()).zip(body) {
        let candidate = q.candidate(id);
        let (cost, justified) = match reason {
            b'+' | b'-' => {
                meter.pay(Charge::Check, 6)?;
                if (reason == b'+') != q.forward(id) {
                    return Err(Fault::Coverage);
                }
                if reason == b'-' {
                    excluded |= 1 << id;
                }
                continue;
            }
            4 => (
                1,
                match (q.view.domain, q.condition) {
                    (_, 0) => false,
                    (Domain::Pressure, 3) => candidate.second != 3,
                    (_, c) => candidate.first + 1 != c,
                },
            ),
            2 => (
                3,
                q.view.domain == Domain::Pressure
                    && matches!((candidate.first, candidate.second), (1, 0) | (0, 1)),
            ),
            1 => (2, id >= q.size() / 2),
            _ => return Err(Fault::Witness),
        };
        meter.pay(Charge::Check, cost)?;
        if enabled & reason == 0 || !justified {
            return Err(Fault::Witness);
        }
        excluded |= 1 << id;
    }
    Ok(excluded.to_le_bytes().to_vec())
}
