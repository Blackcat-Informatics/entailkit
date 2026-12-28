// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Produce a ranked witness for each true row, including both signs of the view.

use crate::model::{
    A, AC, B, BLOCK, CD, Checked, Context, DENY, EDGE, Fault, Graph, Id, NONE, Row, Work,
    commitment, signs,
};

pub(crate) fn derive(g: &Graph, s: u8, previous: &[Row], work: &mut Work) -> Checked<Vec<Row>> {
    let n = g.n;
    work.take(6 + g.len())?;
    let mut table = vec![NONE; g.len()];
    // Prefer B. Removing redundant support can thus require new witnesses
    // for descendants whose truth is unchanged.
    let root = if s & B != 0 {
        Row::new(2, 1)
    } else if s & A != 0 {
        Row::new(1, 1)
    } else {
        NONE
    };
    if root != NONE {
        if previous.first() == Some(&root) {
            work.take(2 * n)?;
            work.lines(4 * n)?;
            table[..n].copy_from_slice(&previous[..n]);
        } else {
            table[0] = root;
            work.take(2 * g.edges.len() + n + 2)?;
            let mut adjacent = vec![Vec::new(); n];
            for (i, &(from, to)) in g.edges.iter().enumerate() {
                adjacent[from].push((i, to));
            }
            let mut frontier = vec![0];
            while let Some(x) = frontier.pop() {
                work.take(2)?;
                for &(i, y) in &adjacent[x] {
                    work.take(3)?;
                    if table[y] == NONE {
                        work.take(3)?;
                        let id = u16::try_from(i).map_err(|_invalid| Fault::Invalid)?;
                        table[y] = Row::new(EDGE + id, table[x].rank + 1);
                        frontier.push(y);
                    }
                }
            }
        }
    }
    work.take(12)?;
    if s & A != 0 && s & AC != 0 {
        table[n] = Row::new(3, 2);
        if s & CD != 0 {
            table[n + 1] = Row::new(4, 3);
        }
    }
    if s & DENY != 0 {
        table[n + 2] = Row::new(5, 1);
        table[n + 4] = Row::new(7, 2);
    }
    if table[n - 1] != NONE && s & BLOCK == 0 {
        table[n + 3] = Row::new(6, table[n - 1].rank + 1);
    }
    Ok(table)
}

pub(crate) struct Packet {
    pub(crate) wire: Vec<u8>,
    pub(crate) receipt: Id,
    pub(crate) keys: usize,
    pub(crate) changes: usize,
    pub(crate) answer: u8,
}

pub(crate) fn encode(
    ctx: &Context<'_>,
    before: &[Row],
    after: &[Row],
    patch: bool,
    work: &mut Work,
) -> Checked<Packet> {
    let g = ctx.graph;
    let mut wire = ctx.header(work)?;
    work.take(5)?;
    let answer = signs(g, after);
    let receipt = commitment(&wire, after, answer, work)?;
    // Pay for each new block before starting it. The header already
    // pays for the blocks containing its prefix.
    work.take(3 + (wire.len() + 35).div_ceil(64) - wire.len().div_ceil(64))?;
    wire.extend(receipt);
    wire.push(answer);
    let offset = wire.len();
    wire.extend([0; 2]);
    let mut count = 0_u16;
    let mut keys = 0;
    let mut changes = 0;
    // A change of witness at zero invalidates the chain even if every
    // child keeps the same edge number and rank. C and D have their own
    // fixed source. They never depend on the chosen proof of reach(0).
    let replace = before.first() != after.first();
    for (i, &row) in after.iter().enumerate() {
        work.take(2)?;
        let old = before.get(i).copied().unwrap_or(NONE);
        if row == NONE && old == NONE {
            continue;
        }
        keys += 1;
        let different = old != row;
        changes += usize::from(different);
        let resend = replace && (i < g.n || i == g.n + 3);
        let emit = if patch {
            different || resend
        } else {
            row != NONE
        };
        if !emit {
            continue;
        }
        work.take(1 + (wire.len() + 6).div_ceil(64) - wire.len().div_ceil(64))?;
        wire.extend(
            u16::try_from(i)
                .map_err(|_invalid| Fault::Invalid)?
                .to_le_bytes(),
        );
        row.put(&mut wire);
        count += 1;
    }
    wire[offset..offset + 2].copy_from_slice(&count.to_le_bytes());

    Ok(Packet {
        wire,
        receipt,
        keys,
        changes,
        answer,
    })
}
