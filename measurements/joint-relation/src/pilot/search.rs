// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Three finite producers. Each returns a bitmap of hypothesis masks.
//! No producer can inspect the checker's coverage or forward result.

use super::{Fault, Ledger, Question, Work};

#[derive(Clone, Copy)]
pub(super) enum Method {
    Filter,
    Labels,
    Diagram,
}

// Bit h belongs to the set if hypothesis h contains the corresponding atom.
const POSITIVE: [u32; 5] = [
    0xaaaa_aaaa,
    0xcccc_cccc,
    0xf0f0_f0f0,
    0xff00_ff00,
    0xffff_0000,
];

fn require(mut universe: u32, need: u8) -> u32 {
    for (i, column) in POSITIVE.iter().enumerate() {
        if need & (1 << i) != 0 {
            universe &= column;
        }
    }
    universe
}

fn filter(width: u8, ledger: &mut Ledger) -> Result<u32, Fault> {
    ledger.pay(Work::Search, u32::from(width))?;
    let mut accepted = 0;
    for h in 0..width {
        if h & 9 != 9 && h & 6 != 2 && (h & 9 != 0 || h & 6 == 6) {
            accepted |= 1 << h;
        }
    }
    Ok(accepted)
}

// Meet each minimal permission support with this obligation. A required
// request can be repaired, so add its required signature before absorption.
// Exclude the incompatible pair only after the checker's closure test.
fn labels(need: u8, width: u8, ledger: &mut Ledger) -> Result<u32, Fault> {
    let mut supports = 0_u32;
    for reason in [1, 6, 8] {
        ledger.pay(Work::Search, 1)?;
        let mut h = reason | need;
        if h & 2 != 0 {
            h |= 4;
        }
        if h < width && h & 9 != 9 {
            supports |= 1 << h;
        }
    }
    let mut accepted = 0;
    for h in super::super::members(supports) {
        ledger.pay(Work::Search, 1)?;
        if super::super::members(supports).any(|other| other != h && h & other == other) {
            continue;
        }
        // Expand only the minimal sets. An extension can introduce a
        // fresh conflict or a fresh, unsigned request.
        let candidates = if width == 8 { 255 } else { u32::MAX };
        let [standing, request, signed, manual, _] = POSITIVE;
        accepted |= require(candidates, h) & !(standing & manual) & (!request | signed);
    }
    Ok(accepted)
}

#[derive(Clone, Copy)]
struct Node {
    level: usize,
    low: usize,
    high: usize,
    models: u32,
}

// Reduced ordered decision diagram. Handles 0 and 1 are false and true.
// Cache the satisfying assignments under each node, including skipped levels.
#[derive(Default)]
struct Diagram(Vec<Node>);

impl Diagram {
    fn models(&self, node: usize) -> u32 {
        match node {
            0 => 0,
            1 => u32::MAX,
            i => self.0[i - 2].models,
        }
    }

    fn root(&mut self, need: u8, width: u8, ledger: &mut Ledger) -> Result<u32, Fault> {
        let mut branch = |level: usize, low: usize, high: usize| -> Result<usize, Fault> {
            ledger.pay(Work::Search, 1)?;
            let bit = 1_u8 << level;
            let low = if need & bit == 0 { low } else { 0 };
            let high = if bit < width { high } else { 0 };
            if low == high {
                return Ok(low);
            }
            if let Some(i) = self
                .0
                .iter()
                .position(|n| (n.level, n.low, n.high) == (level, low, high))
            {
                return Ok(i + 2);
            }
            let col = POSITIVE[level];
            let models = (self.models(low) & !col) | (self.models(high) & col);
            self.0.push(Node {
                level,
                low,
                high,
                models,
            });
            Ok(self.0.len() + 1)
        };
        // Build from verification back to standing permission. Under
        // standing, manual is forbidden. Without either authority a
        // countersigned request is the only remaining permission.
        let verify = branch(4, 1, 1)?;
        let manual = branch(3, 0, verify)?;
        let optional = branch(3, verify, verify)?;
        let forbidden = branch(3, verify, 0)?;
        let direct = branch(2, manual, manual)?;
        let requested = branch(2, 0, optional)?;
        let ordinary = branch(2, forbidden, forbidden)?;
        let signed = branch(2, 0, forbidden)?;
        let without = branch(1, direct, requested)?;
        let standing = branch(1, ordinary, signed)?;
        let root = branch(0, without, standing)?;
        Ok(self.models(root))
    }
}

#[derive(Default)]
pub(super) struct Store {
    filters: Option<u32>,
    cache: [Option<u32>; 32],
    nodes: Diagram,
}

impl Store {
    fn solve(
        &mut self,
        method: Method,
        width: u8,
        need: u8,
        ledger: &mut Ledger,
    ) -> Result<u32, Fault> {
        ledger.pay(Work::Search, 1)?;
        let slot = &mut self.cache[usize::from(need)];
        if let Some(bits) = *slot {
            return Ok(bits);
        }
        let bits = match method {
            Method::Filter => {
                let all = if let Some(bits) = self.filters {
                    bits
                } else {
                    let bits = filter(width, ledger)?;
                    self.filters = Some(bits);
                    bits
                };
                require(all, need)
            }
            Method::Labels => labels(need, width, ledger)?,
            Method::Diagram => self.nodes.root(need, width, ledger)?,
        };
        *slot = Some(bits);
        Ok(bits)
    }

    pub(super) fn propose(
        &mut self,
        question: Question,
        method: Method,
        ledger: &mut Ledger,
    ) -> Result<Vec<u8>, Fault> {
        let width = if question.shape & 4 == 0 { 8 } else { 32 };
        let mut packet = Vec::new();
        ledger.pay(Work::Log, 1)?;
        packet.extend_from_slice(b"JR01");
        packet.push(u8::from(question.clear));
        // Indexed compatibility join. Each mechanism has exactly one file.
        for (m, file, key) in [(0, 0, 4), (1, 1, 1), (2, 2, 2), (3, 1, 8)] {
            ledger.pay(Work::Search, 1)?;
            if file == 1 && (question.clear || question.shape & 1 == 0) {
                continue;
            }
            for reading in 0..=1 {
                let mut need = question.required;
                if question.shape & 2 != 0 {
                    need |= key;
                }
                if file == 2 && reading == 1 {
                    need |= 16;
                }
                let bits = self.solve(method, width, need, ledger)?;
                for h in super::super::members(bits) {
                    ledger.append(1)?;
                    let price = u8::try_from(h.count_ones()).map_err(|_error| Fault::Malformed)?
                        + (h & 1)
                        + ((h & 8) >> 2);
                    packet.extend_from_slice(&[
                        m,
                        file,
                        h,
                        reading,
                        if file == 1 { 3 } else { 1 },
                        price,
                    ]);
                }
            }
        }
        Ok(packet)
    }
}
