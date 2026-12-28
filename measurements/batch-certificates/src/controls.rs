// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Independent small models and malformed streams. Each control gets
//! its own ledger. None contributes a decision to the measurement.

use crate::{
    Result, checker,
    model::{
        A, AC, ALLOWED, B, CAP, CD, Context, DELTAS, EDGE, Fault, Graph, INITIAL, NONE, Row,
        SELECTION, Work, require, signs,
    },
    oracle,
    process::Verifier,
    producer,
};
use std::io::Write;

fn budget() -> Work {
    Work { left: CAP - 1 }
}

fn enumerate(out: &mut impl Write) -> Result<()> {
    for edges in 0..16 {
        let g = Graph {
            n: 2,
            base: String::new(),
            identity: INITIAL,
            selection: SELECTION,
            edges: (0..4)
                .filter(|i| edges & (1 << i) != 0)
                .map(|i| (i / 2, i % 2))
                .collect(),
        };
        let mut work = budget();
        g.admit(&mut work)?;
        for s in 0..=ALLOWED {
            let mut least = 15;
            for set in 0..16 {
                work.take(12 + 3 * g.edges.len())?;
                let has = |i: usize| set & (1 << i) != 0;
                if (s & (A | B) != 0 || has(2) || has(3)) && !has(0)
                    || s & (A | AC) == (A | AC) && !has(2)
                    || has(2) && s & CD != 0 && !has(3)
                    || g.edges.iter().any(|&(x, y)| has(x) && !has(y))
                {
                    continue;
                }
                least &= set;
            }
            let rows = producer::derive(&g, s, &[], &mut work)?;
            checker::exact(&g, s, &rows, &[true; 7], &mut work)?;
            oracle::compare(&g, s, &rows, signs(&g, &rows), None)?;
            for (i, &row) in rows.iter().take(4).enumerate() {
                require((row != NONE) == (least & (1 << i) != 0))?;
            }
        }
        writeln!(
            out,
            "models edges={edges} selections=64 sets=1024 spent={} parity=exact",
            CAP - 1 - work.left
        )?;
    }
    Ok(())
}

const SOURCE: &str = "cycle-8";

struct Prefix {
    worker: Verifier,
    previous: crate::model::Id,
    rows: Vec<Row>,
    replay: Vec<u8>,
}

fn accept_prefix(g: &Graph, step: usize, branch: u8, work: &mut Work) -> Result<Prefix> {
    let mut worker = Verifier::start(SOURCE, &g.base, "batch", branch)?;
    let mut previous = INITIAL;
    let mut rows = Vec::new();
    let mut replay = Vec::new();
    g.admit(work)?;
    for generation in 0..step {
        let ctx = Context {
            graph: g,
            generation,
            previous,
            branch,
        };
        let table = producer::derive(g, ctx.selection(), &rows, work)?;
        let packet = producer::encode(&ctx, &rows, &table, generation != 0, work)?;
        let response = worker.check(&packet.wire, work)?;
        response.status?;
        require(response.receipt == packet.receipt)?;
        previous = response.receipt;
        rows = table;
        replay = packet.wire;
    }
    Ok(Prefix {
        worker,
        previous,
        rows,
        replay,
    })
}

fn corrupt(kind: &str, ctx: &Context<'_>, prefix: &Prefix, work: &mut Work) -> Result<Vec<u8>> {
    let g = ctx.graph;
    let mut table = producer::derive(g, ctx.selection(), &prefix.rows, work)?;
    let n = g.n;
    let wrong;
    let mut altered = Context { ..*ctx };
    match kind {
        "swap" | "omit-interior" => {
            altered.previous = producer::encode(ctx, &prefix.rows, &table, true, work)?.receipt;
            altered.generation += 1;
            let next = producer::derive(g, altered.selection(), &table, work)?;
            return Ok(producer::encode(&altered, &table, &next, true, work)?.wire);
        }
        "replay" => return Ok(prefix.replay.clone()),
        "sibling" => {
            let other = accept_prefix(g, ctx.generation, 1, work)?;
            require(other.rows == prefix.rows && other.previous != ctx.previous)?;
            altered.previous = other.previous;
            require(!other.worker.finish()?)?;
        }
        "prior" => altered.previous[0] ^= 1,
        "rule-version" | "permission" => {
            wrong = if kind == "permission" {
                Graph::with_program(SOURCE, &g.base, "reach-copy-v1", ALLOWED ^ A)?
            } else {
                Graph::with_program(SOURCE, &g.base, "reach-copy-v2", ALLOWED)?
            };
            altered.graph = &wrong;
        }
        "support" => table[1].rule = EDGE + 1,
        "rank" => table[1].rank = 1,
        "omit-row" => table[2] = NONE,
        "cycle" => {
            table[..n].copy_from_slice(&prefix.rows[..n]);
            table[0] = Row::new(EDGE + u16::try_from(n - 1)?, u16::try_from(n + 1)?);
            table[n + 3] = prefix.rows[n + 3];
        }
        "counterproof" => table[n + 2] = NONE,
        _ => (),
    }
    let mut bytes = producer::encode(&altered, &prefix.rows, &table, true, work)?.wire;
    let h = ctx.header(work)?.len();
    let first = h + 35;
    match kind {
        "scope" => bytes[70] ^= B,
        "snapshot" => bytes[h - 1] ^= 1,
        "predicate" => bytes[first..first + 2].copy_from_slice(&u16::MAX.to_le_bytes()),
        "copy-link" => bytes[73] = 64,
        "duplicate" => {
            bytes[first + 6] = bytes[first];
            bytes[first + 7] = bytes[first + 1];
        }
        "trailing" => bytes.push(0),
        "dependency" => {
            // Omit the unchanged edge into node one on a change of root.
            bytes.drain(first + 6..first + 12);
            bytes[first - 2] -= 1;
        }
        "swap" | "omit-interior" | "replay" | "sibling" | "prior" | "rule-version"
        | "permission" | "support" | "rank" | "omit-row" | "cycle" | "counterproof" => (),
        _ => return Err("unknown control".into()),
    }
    Ok(bytes)
}

fn reject(out: &mut impl Write, g: &Graph, kind: &str, step: usize) -> Result<()> {
    let mut work = budget();
    let mut parent = accept_prefix(g, step, 0, &mut work)?;
    if kind != "omit-terminal" {
        let ctx = Context {
            graph: g,
            generation: step,
            branch: 0,
            previous: parent.previous,
        };
        let bytes = corrupt(kind, &ctx, &parent, &mut work)?;
        let response = parent.worker.check(&bytes, &mut work)?;
        require(response.status == Err(Fault::Invalid) && response.receipt == parent.previous)?;
    }
    require(!parent.worker.finish()?)?;
    writeln!(
        out,
        "control test={kind} at={step} spent={} result=rejected",
        CAP - 1 - work.left
    )?;
    Ok(())
}

fn boundary(out: &mut impl Write, g: &Graph) -> Result<()> {
    let mut work = budget();
    let mut twin = accept_prefix(g, 1, 0, &mut work)?;
    let mut parent = accept_prefix(g, 1, 0, &mut work)?;
    let ctx = Context {
        graph: g,
        generation: 1,
        branch: 0,
        previous: parent.previous,
    };
    let rows = producer::derive(g, ctx.selection(), &parent.rows, &mut work)?;
    let packet = producer::encode(&ctx, &parent.rows, &rows, true, &mut work)?;
    let start = work.left;
    let accepted = twin.worker.check(&packet.wire, &mut work)?;
    accepted.status?;
    let needed = start - work.left;
    require(!twin.worker.finish()?)?;
    let mut lease = Work { left: needed - 1 };
    work.take(usize::try_from(lease.left)?)?;
    let stop = parent.worker.check(&packet.wire, &mut lease)?;
    require(lease.left == 0 && stop.status == Err(Fault::Stop) && stop.receipt == parent.previous)?;
    let begin = work.left;
    let retry = parent.worker.check(&packet.wire, &mut work)?;
    retry.status?;
    require(
        retry.receipt == packet.receipt
            && begin - work.left == needed
            && !parent.worker.finish()?,
    )?;
    writeln!(
        out,
        "control test=boundary at=1 spent={} stopped={} retry={needed} result=unverified-then-verified",
        CAP - 1 - work.left,
        needed - 1
    )?;
    Ok(())
}

pub(crate) fn run(out: &mut impl Write, input: &str) -> Result<()> {
    enumerate(out)?;
    let g = Graph::load(SOURCE, input)?;
    for (kind, step) in [
        ("swap", 1),
        ("omit-interior", 4),
        ("omit-terminal", DELTAS.len() - 1),
        ("replay", 2),
        ("scope", 1),
        ("prior", 1),
        ("rule-version", 1),
        ("permission", 1),
        ("snapshot", 1),
        ("dependency", 8),
        ("support", 1),
        ("rank", 1),
        ("omit-row", 1),
        ("cycle", 5),
        ("counterproof", 2),
        ("sibling", 2),
        ("predicate", 1),
        ("copy-link", 9),
        ("duplicate", 1),
        ("trailing", 1),
    ] {
        reject(out, &g, kind, step)?;
    }
    boundary(out, &g)
}
