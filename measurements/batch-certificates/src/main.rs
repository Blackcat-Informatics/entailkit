// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Measure ordered signed certificates against two full recertification paths.

mod checker;
mod controls;
mod model;
mod oracle;
mod process;
mod producer;

use std::io::{self, Write};

use model::{CAP, Checked, Context, DELTAS, Fault, Graph, METHODS, Row, SOURCES, Work, require};
use process::Verifier;
use producer::Packet;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default)]
struct Cost {
    read: u64,
    maintain: u64,
    search: u64,
    log: u64,
    check: u64,
    output: u64,
    bytes: usize,
}

impl Cost {
    fn spent(&self) -> u64 {
        self.read + self.maintain + self.search + self.log + self.check + self.output
    }
    fn record(&self) -> String {
        let Self {
            read,
            maintain,
            search,
            log,
            check,
            output,
            bytes,
        } = self;
        format!(
            "read={read} maintain={maintain} search={search} log={log} check={check} output={output} bytes={bytes}"
        )
    }
    fn add(&mut self, c: &Self) {
        self.read += c.read;
        self.maintain += c.maintain;
        self.search += c.search;
        self.log += c.log;
        self.check += c.check;
        self.output += c.output;
        self.bytes += c.bytes;
    }
}

fn phase<T>(
    work: &mut Work,
    debit: &mut u64,
    run: impl FnOnce(&mut Work) -> Checked<T>,
) -> Checked<T> {
    let start = work.left;
    let result = run(work);
    *debit = start - work.left;
    result
}

fn prepare(
    ctx: &Context<'_>,
    method: &str,
    old: &[Row],
    work: &mut Work,
    cost: &mut Cost,
) -> Checked<(Vec<Row>, Packet)> {
    let g = ctx.graph;
    let generation = ctx.generation;
    phase(work, &mut cost.read, |w| {
        if generation == 0 || method == "rebuild" {
            g.admit(w)?;
        }
        w.take(1)
    })?;
    phase(work, &mut cost.maintain, |w| {
        if method == "rebuild" {
            return w.take(1);
        }
        let mut current = generation.checked_sub(1).map_or(0, |i| g.selection[i]);
        w.take(2)?;
        for &op in DELTAS[generation].1 {
            w.take(2)?;
            if op & 128 == 0 {
                current |= op;
            } else {
                current &= !op;
            }
        }
        require(current == ctx.selection())
    })?;
    let rows = phase(work, &mut cost.search, |w| {
        producer::derive(g, ctx.selection(), old, w)
    })?;
    let patch = method == "batch" && generation != 0;
    let packet = phase(work, &mut cost.log, |w| {
        producer::encode(ctx, old, &rows, patch, w)
    })?;
    cost.bytes = packet.wire.len();
    Ok((rows, packet))
}

#[derive(Default)]
struct Trace {
    rows: Vec<Row>,
    receipt: model::Id,
    completed: usize,
    producer: usize,
    checker: usize,
    peak_producer: usize,
    peak_checker: usize,
    cost: Cost,
}

impl Trace {
    fn accept(&mut self, g: &Graph, method: &str, rows: Vec<Row>, reply: &process::Reply) {
        if method != "rebuild" {
            self.rows = rows;
        }
        self.receipt = reply.receipt;
        self.completed += 1;
        self.producer = g.retained(self.rows.len());
        self.checker = reply.held;
        self.peak_producer = self.peak_producer.max(self.producer);
        self.peak_checker = self.peak_checker.max(self.checker);
    }

    fn step(
        &mut self,
        ctx: &Context<'_>,
        method: &str,
        worker: &mut Verifier,
        work: &mut Work,
        cost: &mut Cost,
        expected: Option<&u8>,
    ) -> Result<Option<Packet>> {
        let (rows, packet) = match prepare(ctx, method, &self.rows, work, cost) {
            Ok(pair) => pair,
            Err(Fault::Stop) => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        // Reserve the two answers, receipt and a block for their transfer.
        // The caller already holds a stop token outside this lease.
        let Some(lease) = work.left.checked_sub(4) else {
            return Ok(None);
        };
        if lease < 2 * packet.wire.len().div_ceil(64) as u64 {
            return Ok(None);
        }
        let mut check = Work { left: lease };
        let reply = worker.check(&packet.wire, &mut check)?;
        cost.check = lease - check.left;
        work.left -= cost.check;
        if reply.status == Err(Fault::Stop) {
            require(reply.receipt == self.receipt && reply.held == self.checker)?;
            return Ok(None);
        }
        reply.status?;
        require(reply.receipt == packet.receipt)?;
        oracle::compare(ctx.graph, ctx.selection(), &rows, packet.answer, expected)?;
        work.take(4)?;
        cost.output = 4;
        self.accept(ctx.graph, method, rows, &reply);
        Ok(Some(packet))
    }
}

fn run(
    out: &mut impl Write,
    name: &str,
    g: &Graph,
    labels: &[u8],
    ceiling: u64,
    method: &str,
) -> Result<()> {
    let mut worker = Verifier::start(name, &g.base, method, 0)?;
    let mut trace = Trace::default();
    let mut work = Work { left: ceiling - 1 };
    let key = format!("graph={name} ceiling={ceiling} method={method}");
    for (i, (edit, _)) in DELTAS.iter().enumerate() {
        let mut cost = Cost::default();
        let ctx = Context {
            graph: g,
            branch: 0,
            previous: trace.receipt,
            generation: i,
        };
        let packet = trace.step(
            &ctx,
            method,
            &mut worker,
            &mut work,
            &mut cost,
            labels.get(i),
        )?;
        let result = if let Some(p) = packet {
            let churn = if method == "rebuild" {
                "-".to_string()
            } else {
                format!("{}/{}", p.changes, p.keys.max(1))
            };
            format!(
                "answer={} churn={churn} receipt={}",
                p.answer,
                hex(&trace.receipt)
            )
        } else {
            cost.output = 1;
            "answer=unverified".to_string()
        };
        trace.cost.add(&cost);
        let cumulative = trace.cost.spent();
        let reserved = u64::from(trace.completed == i + 1 && i + 1 < DELTAS.len());
        let remaining = ceiling - cumulative - reserved;
        writeln!(
            out,
            "step {key} edit={edit} {result} {} producer={} checker={} spent={cumulative} reserved={reserved} remaining={remaining}",
            cost.record(),
            trace.producer,
            trace.checker
        )?;
        if trace.completed == i {
            break;
        }
    }
    let complete = worker.finish()?;
    require(complete == (trace.completed == DELTAS.len()))?;
    let spent = trace.cost.spent();
    require(spent + work.left + u64::from(complete) == ceiling)?;
    let verified = trace.completed * 2;
    let unverified = usize::from(!complete) * 2;
    let unfinished = DELTAS.len() * 2 - verified - unverified;
    writeln!(
        out,
        "end {key} verified={verified} unverified={unverified} unfinished={unfinished} {} spent={spent} reserved=0 remaining={} producer={} checker={} peak_producer={} peak_checker={}",
        trace.cost.record(),
        ceiling - spent,
        trace.producer,
        trace.checker,
        trace.peak_producer,
        trace.peak_checker
    )?;
    Ok(())
}

fn hex(id: &model::Id) -> String {
    id.iter().fold(String::new(), |mut s, x| {
        use std::fmt::Write;
        let _ = write!(s, "{x:02x}");
        s
    })
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [key, name, base, method, branch] = args.as_slice()
        && key == "--check"
    {
        return process::serve(name, base, method, branch.parse()?);
    }
    require(args.is_empty())?;
    #[expect(
        clippy::disallowed_methods,
        reason = "the measurement binary owns its results stream"
    )]
    let mut out = io::BufWriter::new(io::stdout().lock());
    let input = std::fs::read_to_string("../convergence/results.txt")?;
    for name in SOURCES {
        let graph = Graph::load(name, &input)?;
        let labels = oracle::labels(name, &input)?;
        for ceiling in [256, 4096, 65536, 1 << 20, CAP] {
            for method in METHODS {
                run(&mut out, name, &graph, &labels, ceiling, method)?;
            }
        }
    }
    out.flush()?;
    controls::run(&mut out, &input)?;
    out.flush()?;
    Ok(())
}
