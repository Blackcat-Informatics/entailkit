// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Certify a finite standpoint and two unary extensions before evaluating
//! a complete classical formula at each of its members.

use super::family::Diagram;
use super::source::Request;
use super::{Charge, Fault, Meter};

pub(super) fn produce(q: Request, layout: u8, meter: &mut Meter) -> Result<Vec<u8>, Fault> {
    let mut columns = [0_u64; 3];
    let mut data = Vec::new();
    for id in 0..q.size() {
        meter.pay(Charge::Search, 1)?;
        let row = q.candidate(id);
        if row.alternate || !q.valid(row) || !q.matches(row) {
            continue;
        }
        let marks = 1 + u8::from(row.first == 0) * 2 + u8::from(row.second == 0) * 4;
        if layout == 0 {
            data.extend([id, marks]);
        } else {
            for (bit, column) in columns.iter_mut().enumerate() {
                if marks & (1 << bit) != 0 {
                    *column |= 1 << id;
                }
            }
        }
    }
    match layout {
        0 => (),
        1 => data.extend(columns.into_iter().flat_map(u64::to_le_bytes)),
        2 => {
            let mut graph = Diagram::default();
            for column in columns {
                data.push(graph.encode(column, 6, meter)?);
            }
            data.extend(graph.bytes());
        }
        _ => return Err(Fault::Request),
    }
    Ok(data)
}

fn decode(data: &[u8], meter: &mut Meter) -> Result<[u64; 3], Fault> {
    let (roots, body) = data.split_at_checked(3).ok_or(Fault::Coverage)?;
    let (nodes, tail) = body.as_chunks::<3>();
    if !tail.is_empty() || nodes.len() > 189 {
        return Err(Fault::Coverage);
    }
    let mut columns = vec![(0_u64, 0_u8), (u64::MAX, 0)];
    for &[bit, low, high] in nodes {
        meter.pay(Charge::Check, 2)?;
        let child = |id| columns.get(usize::from(id)).copied().ok_or(Fault::Witness);
        let (left, l) = child(low)?;
        let (right, r) = child(high)?;
        if bit >= 6 || bit < l.max(r) || low == high {
            return Err(Fault::Witness);
        }
        let selector = [
            0xaaaa_aaaa_aaaa_aaaa,
            0xcccc_cccc_cccc_cccc,
            0xf0f0_f0f0_f0f0_f0f0,
            0xff00_ff00_ff00_ff00,
            0xffff_0000_ffff_0000,
            0xffff_ffff_0000_0000,
        ][usize::from(bit)];
        columns.push(((left & !selector) | (right & selector), bit + 1));
    }
    let mut result = [0; 3];
    for (value, &root) in result.iter_mut().zip(roots) {
        *value = columns.get(usize::from(root)).ok_or(Fault::Witness)?.0;
    }
    Ok(result)
}

pub(super) fn check(
    q: Request,
    layout: u8,
    data: &[u8],
    meter: &mut Meter,
) -> Result<[u8; 64], Fault> {
    let mut rows = [0_u8; 64];
    if layout == 0 {
        let (pairs, tail) = data.as_chunks::<2>();
        if !tail.is_empty() {
            return Err(Fault::Coverage);
        }
        for &[id, marks] in pairs {
            let dest = rows.get_mut(usize::from(id)).ok_or(Fault::Coverage)?;
            if *dest != 0 || marks == 0 {
                return Err(Fault::Witness);
            }
            *dest = marks;
        }
    } else {
        let columns = match layout {
            1 if data.len() == 24 => {
                let words = data.as_chunks::<8>().0;
                [0, 1, 2].map(|i| u64::from_le_bytes(words[i]))
            }
            2 => decode(data, meter)?,
            _ => return Err(Fault::Coverage),
        };
        for (bit, value) in columns.into_iter().enumerate() {
            for (id, marks) in rows.iter_mut().enumerate() {
                *marks |= u8::from(value & (1 << id) != 0) << bit;
            }
        }
    }
    let width = q.dimensions().1;
    for id in 0..64 {
        meter.pay(Charge::Check, 1)?;
        let expected = if id < q.size() && q.forward(id) {
            1 | if id < width { 2 } else { 0 } | if id % width == 0 { 4 } else { 0 }
        } else {
            0
        };
        if rows[usize::from(id)] != expected {
            return Err(Fault::Coverage);
        }
    }
    if rows.iter().all(|&v| v == 0) {
        return Err(Fault::Coverage);
    }
    Ok(rows)
}

pub(super) fn answer(rows: &[u8; 64], topic: u8, meter: &mut Meter) -> Result<u8, Fault> {
    for (id, &value) in rows.iter().enumerate() {
        meter.pay(Charge::Check, 1)?;
        if value == 0 {
            continue;
        }
        let a = value & 2 != 0;
        let b = value & 4 != 0;
        let signs = [a, !a];
        let holds = match topic {
            0 => a,
            1 => !a,
            2 => b,
            3 => !b,
            4 => signs.into_iter().any(std::convert::identity),
            5 => !signs.into_iter().all(std::convert::identity),
            6 => !b || a,
            7 => a == b,
            _ => return Err(Fault::Request),
        };
        if !holds {
            return Ok(u8::try_from(id)?);
        }
    }
    Ok(u8::MAX)
}
