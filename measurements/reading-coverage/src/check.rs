// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Reconstruct the models and compare them with a forward evaluation.
//! Verification calls no search procedure.

use super::{BITS, Charge, DOMAIN, Fault, HEADER, Ledger, Request, Rows};

const MEMBER: u8 = 1;
const PASS: u8 = 2;
const FAIL: u8 = 4;
const STRICT: u8 = 8;
const TAUTOLOGY: u8 = 16;
const CONTRADICTION: u8 = 32;

fn forward(r: Request, id: usize) -> u8 {
    let strict = id & 1 != 0;
    let chosen = |mask: usize| (id >> 1 & 31) & mask != 0;
    let file = id >> 6 & 3;
    let cause = id >> 8;
    let known = matches!((file, cause), (0, 0) | (1, 1 | 3) | (2, 2));
    let permitted = chosen(1) || chosen(8) || (chosen(2) && chosen(4));
    let consistent = !(chosen(1) && chosen(8)) && (!chosen(2) || chosen(4));
    let original = file < 2;
    let copy = file == 2 && (!strict || chosen(16));
    let adverse = file == 1;
    let selected = match r.condition {
        0 => true,
        3 => chosen(1) || chosen(2),
        other => chosen(usize::from(other)),
    };
    if !known
        || !selected
        || !permitted
        || !consistent
        || !(original || copy)
        || (adverse && (r.clear || r.shape & 1 == 0))
        || (r.shape & 4 == 0 && (chosen(8) || chosen(16)))
        || (r.shape & 2 != 0 && !chosen([4, 1, 2, 8][cause]))
    {
        return 0;
    }
    // In a classical precisification both occurrences have the same value.
    MEMBER | PASS | TAUTOLOGY | if strict { STRICT } else { 0 } | if adverse { FAIL } else { 0 }
}

fn word(data: &[u8]) -> usize {
    usize::from(u16::from_le_bytes([data[0], data[1]]))
}

fn replay(data: &[u8], rows: &mut Rows) -> Result<(), Fault> {
    let (entries, tail) = data.as_chunks::<3>();
    if !tail.is_empty() {
        return Err(Fault::Format);
    }
    let mut last = None;
    for entry in entries {
        let id = word(entry);
        if last.is_some_and(|prev| prev >= id) || entry[2] & MEMBER == 0 {
            return Err(Fault::Format);
        }
        *rows.get_mut(id).ok_or(Fault::Format)? = entry[2];
        last = Some(id);
    }
    Ok(())
}

fn standpoint(data: &[u8], rows: &mut Rows) -> Result<(), Fault> {
    if data.len() != DOMAIN / 8 * BITS {
        return Err(Fault::Format);
    }
    for (bit, extension) in data.as_chunks::<{ DOMAIN / 8 }>().0.iter().enumerate() {
        for (id, row) in rows.iter_mut().enumerate() {
            *row |= ((extension[id / 8] >> (id % 8)) & 1) << bit;
        }
    }
    Ok(())
}

fn diagram(data: &[u8], rows: &mut Rows, ledger: &mut Ledger) -> Result<(), Fault> {
    let (roots, body) = data.split_at_checked(2 * BITS).ok_or(Fault::Format)?;
    let (nodes, tail) = body.as_chunks::<5>();
    if !tail.is_empty() || nodes.len() > BITS * (DOMAIN - 1) {
        return Err(Fault::Format);
    }
    let mut used = vec![false; nodes.len()];
    for (at, node) in nodes.iter().enumerate() {
        let edges = [word(&node[1..]), word(&node[3..])];
        if node[0] >= 10 || edges[0] == edges[1] {
            return Err(Fault::Format);
        }
        // Both children must be proved earlier and test lower bits.
        for child in edges {
            if child >= at + 2 || (child >= 2 && nodes[child - 2][0] >= node[0]) {
                return Err(Fault::Dependency);
            }
        }
    }
    for (bit, root) in roots.as_chunks::<2>().0.iter().enumerate() {
        let start = word(root);
        if start >= nodes.len() + 2 {
            return Err(Fault::Dependency);
        }
        for (id, row) in rows.iter_mut().enumerate() {
            let mut current = start;
            while current >= 2 {
                ledger.pay(Charge::Check(1))?;
                used[current - 2] = true;
                let node = &nodes[current - 2];
                let high = id >> node[0] & 1;
                current = word(&node[1 + 2 * high..]);
            }
            *row |= u8::try_from(current)? << bit;
        }
    }
    if used.contains(&false) {
        return Err(Fault::Dependency);
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Inventory {
    Full,
    Page,
    Assertion,
    Truncated,
}

pub(super) struct Family {
    rows: Rows,
    inventory: Inventory,
    empty: bool,
}

pub(super) fn verify(
    request: Request,
    proof: &[u8],
    inventory: Inventory,
    ledger: &mut Ledger,
) -> Result<Family, Fault> {
    ledger.pay(Charge::Check(u32::try_from(proof.len())?))?;
    let (header, data) = proof.split_at_checked(HEADER).ok_or(Fault::Format)?;
    if header[..8] != request.binding() {
        return Err(Fault::Binding);
    }
    let witness = word(&header[8..]);
    let mut rows = [0; DOMAIN];
    match request.method {
        0 => replay(data, &mut rows)?,
        1 => standpoint(data, &mut rows)?,
        2 => diagram(data, &mut rows, ledger)?,
        _ => return Err(Fault::Request),
    }
    let mut empty = true;
    for (id, &marks) in rows.iter().enumerate() {
        ledger.pay(Charge::Check(1))?;
        if marks == 0 && inventory != Inventory::Full {
            continue;
        }
        let expected = forward(request, id);
        if marks == 0 && expected != 0 {
            return Err(Fault::Missing);
        }
        if marks != 0 && expected == 0 {
            return Err(Fault::Extra);
        }
        if marks != expected {
            return Err(Fault::Local);
        }
        empty &= marks == 0;
    }
    if empty {
        if witness != usize::from(u16::MAX) {
            return Err(Fault::Witness);
        }
    } else if rows.get(witness).is_none_or(|&v| v == 0) {
        return Err(Fault::Witness);
    }
    Ok(Family {
        rows,
        inventory,
        empty,
    })
}

fn holds(marks: u8, question: u8) -> bool {
    match question {
        0 => marks & STRICT != 0,
        1 => marks & STRICT == 0,
        2 => marks & TAUTOLOGY != 0,
        3 => marks & CONTRADICTION == 0,
        4 => marks & PASS != 0,
        5 => marks & FAIL != 0,
        6 => marks & (PASS | FAIL) == PASS,
        7 => marks & (PASS | FAIL) == FAIL,
        _ => unreachable!("the request names one of eight judgments"),
    }
}

impl Family {
    pub(super) fn answer(&self, q: u8, ledger: &mut Ledger) -> Result<u16, Fault> {
        for (id, &marks) in self.rows.iter().enumerate() {
            ledger.pay(Charge::Check(1))?;
            if marks != 0 && !holds(marks, q) {
                return Ok(u16::try_from(id)?);
            }
        }
        Ok(match self.inventory {
            Inventory::Full if self.empty => u16::MAX - 2,
            Inventory::Full => u16::MAX,
            Inventory::Page => u16::MAX - 1,
            Inventory::Assertion => u16::MAX - 3,
            Inventory::Truncated => u16::MAX - 4,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dispute_does_not_reverse_every_reading() {
        let signed = |row| [4, 5, 6, 7].map(|q| holds(row, q));
        let mut rows = [0; DOMAIN];
        rows[0] = MEMBER | PASS;
        rows[1] = MEMBER | PASS | FAIL;
        let family = Family {
            rows,
            inventory: Inventory::Full,
            empty: false,
        };
        let mut meter = Ledger {
            left: 8192,
            ..Ledger::default()
        };
        assert_eq!(
            [4, 5, 6, 7].map(|q| family.answer(q, &mut meter)),
            [Ok(u16::MAX), Ok(0), Ok(1), Ok(0)]
        );
        assert_eq!(signed(MEMBER | FAIL), [false, true, false, true]);
        assert_eq!(signed(MEMBER | PASS | FAIL), [true, true, false, false]);
        assert_eq!(signed(MEMBER), [false; 4]);
    }
}
