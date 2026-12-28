// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Produce inspection readings by extending each possible mechanism.
//! The verifier instead ranges over every possible assignment.

use super::{BITS, Charge, DOMAIN, Fault, Ledger, Request, Rows};
use std::collections::BTreeMap;

fn local(disputed: bool, strict: bool) -> u8 {
    let pair = [strict, !strict];
    let excluded_middle = pair.into_iter().any(std::convert::identity);
    let contradiction = pair.into_iter().all(std::convert::identity);
    3 | u8::from(disputed) << 2
        | u8::from(strict) << 3
        | u8::from(excluded_middle) << 4
        | u8::from(contradiction) << 5
}

fn generate(r: Request, ledger: &mut Ledger) -> Result<Rows, Fault> {
    ledger.pay(Charge::Prepare)?;
    let mut rows = [0; DOMAIN];
    let limit = if r.shape & 4 == 0 { 8 } else { 32 };
    for (mechanism, (file, need)) in [(0, 4), (1, 1), (2, 2), (1, 8)].into_iter().enumerate() {
        ledger.pay(Charge::Search(1))?;
        if file == 1 && (r.clear || r.shape & 1 == 0) {
            continue;
        }
        for mask in 0..limit {
            ledger.pay(Charge::Search(1))?;
            if (r.condition != 0 && mask & usize::from(r.condition) == 0)
                || (r.shape & 2 != 0 && mask & need == 0)
                || mask & 9 == 9
                || mask & 6 == 2
                || (mask & 9 == 0 && mask & 6 != 6)
            {
                continue;
            }
            for strict in [false, true] {
                ledger.pay(Charge::Search(1))?;
                if file == 2 && strict && mask < 16 {
                    continue;
                }
                let id = 256 * mechanism + 64 * file + 2 * mask + usize::from(strict);
                rows[id] = local(file == 1, strict);
            }
        }
    }
    Ok(rows)
}

#[derive(Default)]
struct Diagram {
    ids: BTreeMap<(u8, u16, u16), u16>,
    nodes: Vec<u8>,
}

impl Diagram {
    fn root(&mut self, rows: &[u8], mark: u8, ledger: &mut Ledger) -> Result<u16, Fault> {
        ledger.pay(Charge::Search(1))?;
        if let [leaf] = rows {
            return Ok(u16::from(leaf & mark != 0));
        }
        let (left, right) = rows.split_at(rows.len() / 2);
        let level = u8::try_from(left.len().ilog2())?;
        let lo = self.root(left, mark, ledger)?;
        let hi = self.root(right, mark, ledger)?;
        if lo == hi {
            return Ok(lo);
        }
        let key = (level, lo, hi);
        if let Some(id) = self.ids.get(&key) {
            return Ok(*id);
        }
        ledger.pay(Charge::Log(5))?;
        let id = u16::try_from(self.ids.len() + 2)?;
        self.ids.insert(key, id);
        self.nodes.push(level);
        self.nodes.extend_from_slice(&lo.to_le_bytes());
        self.nodes.extend_from_slice(&hi.to_le_bytes());
        Ok(id)
    }
}

pub(super) fn make(r: Request, ledger: &mut Ledger) -> Result<Vec<u8>, Fault> {
    let rows = generate(r, ledger)?;
    ledger.pay(Charge::Log(10))?;
    let mut data = r.binding().to_vec();
    let witness = rows
        .iter()
        .position(|&row| row != 0)
        .ok_or(Fault::Witness)?;
    data.extend_from_slice(&u16::try_from(witness)?.to_le_bytes());
    match r.method {
        0 => {
            for (id, &row) in rows.iter().enumerate() {
                ledger.pay(Charge::Search(1))?;
                if row != 0 {
                    ledger.pay(Charge::Log(3))?;
                    data.extend_from_slice(&u16::try_from(id)?.to_le_bytes());
                    data.push(row);
                }
            }
        }
        1 => {
            // The standpoint and the extensions of the five ground concepts.
            for bit in 0..BITS {
                for block in rows.as_chunks::<8>().0 {
                    ledger.pay(Charge::Search(8))?;
                    ledger.pay(Charge::Log(1))?;
                    data.push(
                        block
                            .iter()
                            .rev()
                            .fold(0, |acc, &x| (acc << 1) | (x >> bit & 1)),
                    );
                }
            }
        }
        2 => {
            let mut graph = Diagram::default();
            for bit in 0..BITS {
                let root = graph.root(&rows, 1 << bit, ledger)?;
                ledger.pay(Charge::Log(2))?;
                data.extend_from_slice(&root.to_le_bytes());
            }
            data.extend(graph.nodes);
        }
        _ => return Err(Fault::Request),
    }
    Ok(data)
}
