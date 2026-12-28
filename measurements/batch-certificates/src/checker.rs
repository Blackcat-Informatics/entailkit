// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Check proposed tables against the manifest. No calls into search.

use crate::model::{
    A, AC, B, BLOCK, CD, Checked, Context, DENY, EDGE, Fault, Graph, Id, NONE, Row, Work,
    commitment, require, signs,
};

fn number(data: &mut &[u8]) -> Checked<u16> {
    let (bytes, rest) = data.split_first_chunk::<2>().ok_or(Fault::Invalid)?;
    *data = rest;
    Ok(u16::from_le_bytes(*bytes))
}

/// Return the dependency of a derived row, or none for a premise.
fn basis(g: &Graph, s: u8, key: usize, row: Row) -> Checked<Option<usize>> {
    let n = g.n;
    match row.rule {
        1 if key == 0 && s & A != 0 && row.rank == 1 => Ok(None),
        2 if key == 0 && s & B != 0 && row.rank == 1 => Ok(None),
        3 if key == n && s & (A | AC) == (A | AC) && row.rank == 2 => Ok(None),
        4 if key == n + 1 && s & CD != 0 => Ok(Some(n)),
        5 if key == n + 2 && s & DENY != 0 && row.rank == 1 => Ok(None),
        6 if key == n + 3 && s & BLOCK == 0 => Ok(Some(n - 1)),
        7 if key == n + 4 => Ok(Some(n + 2)),
        8 if key == 0 => Ok(Some(n)),
        9 if key == 0 => Ok(Some(n + 1)),
        rule if rule >= EDGE => {
            let &(from, to) = g
                .edges
                .get(usize::from(rule - EDGE))
                .ok_or(Fault::Invalid)?;
            require(key == to)?;
            Ok(Some(from))
        }
        _ => Err(Fault::Invalid),
    }
}

/// Require finite support as well as model closure. No surviving
/// premise chain may cross an entry replaced by this patch.
pub(crate) fn exact(
    g: &Graph,
    s: u8,
    table: &[Row],
    sent: &[bool],
    work: &mut Work,
) -> Checked<()> {
    let n = g.n;
    for (k, &row) in table.iter().enumerate() {
        work.take(1)?;
        if row == NONE {
            continue;
        }
        work.take(2)?;
        if let Some(p) = basis(g, s, k, row)? {
            work.take(3)?;
            require(sent[k] || !sent[p])?;
            if sent[k] {
                require(table[p] != NONE && table[p].rank.checked_add(1) == Some(row.rank))?;
            }
        }
    }
    work.take(24)?;
    let has = |i: usize| table[i] != NONE;
    require((s & (A | B) == 0 && !has(n) && !has(n + 1)) || has(0))?;
    require(s & (A | AC) != (A | AC) || has(n))?;
    require(!has(n) || s & CD == 0 || has(n + 1))?;
    require(s & DENY == 0 || has(n + 2))?;
    require(!has(n + 2) || has(n + 4))?;
    require(!has(n - 1) || s & BLOCK != 0 || has(n + 3))?;
    // Conservatively scan all instances. Include a previously closed
    // head that the batch removes while its body stays true.
    for &(x, y) in &g.edges {
        work.take(3)?;
        require(!has(x) || has(y))?;
    }
    Ok(())
}

pub(crate) struct Accepted {
    pub(crate) receipt: Id,
    pub(crate) table: Vec<Row>,
}

pub(crate) fn verify(
    ctx: &Context<'_>,
    old: &[Row],
    mut data: &[u8],
    work: &mut Work,
) -> Checked<Accepted> {
    let g = ctx.graph;
    let patch = !old.is_empty();
    work.lines(data.len())?;

    let header = ctx.header(work)?;
    work.lines(header.len())?;
    require(data.starts_with(&header))?;
    data = &data[header.len()..];
    let (id, rest) = data.split_first_chunk::<32>().ok_or(Fault::Invalid)?;
    let (&answer, rest) = rest.split_first().ok_or(Fault::Invalid)?;
    data = rest;
    let count = usize::from(number(&mut data)?);
    require(count <= g.len() && data.len() == count * 6)?;
    work.take(2 * g.len() + 4)?;
    let mut table = if patch {
        work.take(g.len())?;
        work.lines(4 * g.len())?;
        old.to_vec()
    } else {
        vec![NONE; g.len()]
    };
    let mut sent = vec![false; g.len()];
    let mut previous = None;
    for _ in 0..count {
        work.take(3)?;
        let i = usize::from(number(&mut data)?);
        require(i < g.len() && previous.is_none_or(|k| k < i))?;
        previous = Some(i);
        let row = Row::new(number(&mut data)?, number(&mut data)?);
        require(row != NONE || (patch && table[i] != NONE))?;
        table[i] = row;
        sent[i] = true;
    }
    exact(g, ctx.selection(), &table, &sent, work)?;
    work.take(4)?;
    require(signs(g, &table) == answer)?;
    let receipt = commitment(&header, &table, answer, work)?;
    work.take(1)?;
    require(receipt == *id)?;
    Ok(Accepted { receipt, table })
}
