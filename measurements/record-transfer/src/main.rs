// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Measure bounded investigations over finite lossy mappings.

mod coverage;
mod family;
mod inspect;
mod source;
#[cfg(test)]
mod tests;

use source::{Domain, HEADER, Request, View};
use std::io::{self, Read, Write};

#[derive(Debug, PartialEq, Eq)]
enum Fault {
    Request,
    Binding,
    Coverage,
    Witness,
    UnknownLoss,
    Stop,
}

impl From<std::num::TryFromIntError> for Fault {
    fn from(_: std::num::TryFromIntError) -> Self {
        Self::Request
    }
}

#[derive(Clone, Copy)]
enum Charge {
    Prepare,
    Search,
    Forward,
    Log,
    Check,
    Deliver,
}

#[derive(Default)]
struct Meter {
    spent: [u32; 6],
    left: u32,
}

impl Meter {
    fn pay(&mut self, kind: Charge, cost: u32) -> Result<(), Fault> {
        self.left = self.left.checked_sub(cost).ok_or(Fault::Stop)?;
        self.spent[kind as usize] += cost;
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Reuse {
    Separate,
    View,
    Condition,
}

struct Plan {
    operation: u8,
    method: u8,
    reuse: Reuse,
    views: Vec<View>,
}

struct Batch {
    meter: Meter,
    packet: Vec<u8>,
}

impl Batch {
    fn prepare(&mut self, q: Request, proof: &[u8]) -> Result<(), Fault> {
        let header = q.binding();
        let bytes = u32::try_from(HEADER + proof.len())?;
        self.meter.pay(Charge::Log, bytes)?;
        self.meter.pay(Charge::Check, bytes)?;
        q.check_binding(&header)
    }

    fn append(&mut self, q: Request, topic: u8, proof: &[u8], answer: &[u8]) -> Result<(), Fault> {
        self.packet.extend(q.binding());
        self.packet.push(topic);
        self.packet
            .extend(u16::try_from(proof.len())?.to_le_bytes());
        self.packet.extend(proof);
        self.packet.push(u8::try_from(answer.len())?);
        self.packet.extend(answer);
        Ok(())
    }

    fn relation(
        &mut self,
        q: Request,
        plan: &Plan,
        index: &mut family::Cache,
    ) -> Result<(), Fault> {
        for topic in 0..=1 {
            self.meter.pay(Charge::Prepare, 1)?;
            if plan.reuse == Reuse::Separate || (plan.reuse == Reuse::Condition && topic == 0) {
                *index = family::Cache::default();
            }
            let proof = index.generate(q, plan.method, &mut self.meter)?;
            self.prepare(q, &proof)?;
            let answer = family::verify(q, &proof, topic == 0, &mut self.meter)?;
            self.meter.pay(Charge::Deliver, 1)?;
            self.append(q, topic, &proof, &answer)?;
        }
        Ok(())
    }

    fn exclude(&mut self, q: Request, plan: &Plan) -> Result<(), Fault> {
        self.meter.pay(Charge::Prepare, 1)?;
        let proof = family::prune(q, plan.method, &mut self.meter)?;
        self.prepare(q, &proof)?;
        let answer = family::exclusions(q, &proof, plan.method, &mut self.meter)?;
        self.meter.pay(Charge::Deliver, 1)?;
        self.append(q, 0, &proof, &answer)
    }

    fn certify(&mut self, q: Request, plan: &Plan) -> Result<(), Fault> {
        let mut family = [0; 64];
        for topic in 0..8 {
            self.meter.pay(Charge::Prepare, 1)?;
            let mut proof = Vec::new();
            if plan.reuse == Reuse::Separate || topic == 0 {
                proof = coverage::produce(q, plan.method, &mut self.meter)?;
                self.prepare(q, &proof)?;
                family = coverage::check(q, plan.method, &proof, &mut self.meter)?;
            } else {
                self.prepare(q, &[])?;
            }
            let answer = coverage::answer(&family, topic, &mut self.meter)?;
            self.meter.pay(Charge::Deliver, 1)?;
            self.append(q, topic, &proof, &[answer])?;
        }
        Ok(())
    }

    fn choose(
        &mut self,
        q: Request,
        plan: &Plan,
        cache: &mut inspect::Predictions,
    ) -> Result<(), Fault> {
        self.meter.pay(Charge::Prepare, 1)?;
        self.prepare(q, &[])?;
        let mut choice = inspect::Choice::new(q, &mut self.meter)?;
        self.meter.pay(Charge::Deliver, 1)?;
        let mut data = Vec::new();
        let outcome = choice.search(
            cache,
            plan.method,
            plan.reuse == Reuse::View,
            &mut data,
            &mut self.meter,
        );
        self.append(q, 0, &data, &choice.answer())?;
        outcome
    }

    fn run(&mut self, plan: &Plan) -> Result<(), Fault> {
        for &view in &plan.views {
            let mut cache = inspect::Predictions::default();
            let mut index = family::Cache::default();
            for condition in 0..4 {
                let request = Request { view, condition };
                match plan.operation {
                    0 => self.relation(request, plan, &mut index)?,
                    1 => self.exclude(request, plan)?,
                    2 => self.certify(request, plan)?,
                    3 => self.choose(request, plan, &mut cache)?,
                    _ => return Err(Fault::Request),
                }
            }
        }
        Ok(())
    }
}

fn investigate(plan: &Plan, grant: u32) -> Result<Vec<u8>, Fault> {
    let mut batch = Batch {
        meter: Meter {
            left: grant,
            ..Meter::default()
        },
        packet: vec![0; 32],
    };
    batch.meter.pay(Charge::Deliver, 1)?;
    let stop = match batch.run(plan) {
        Ok(()) => 0,
        Err(Fault::Stop) => 1,
        Err(other) => return Err(other),
    };
    let values = batch.meter.spent.into_iter().chain([batch.meter.left]);
    for (part, num) in batch.packet[..28]
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(values)
    {
        *part = num.to_le_bytes();
    }
    batch.packet[28..32].copy_from_slice(&[plan.operation, plan.method, plan.reuse as u8, stop]);
    Ok(batch.packet)
}

fn requests(domain: &str, visible: &str) -> Result<Vec<View>, Fault> {
    let domain = match domain {
        "pair" => Domain::Pair,
        "pressure" => Domain::Pressure,
        "population" => Domain::Population,
        _ => return Err(Fault::UnknownLoss),
    };
    let mut views = Vec::new();
    for values in visible.split(',') {
        let (a, b) = values.split_once('/').ok_or(Fault::Request)?;
        let view = View {
            domain,
            x: a.parse().map_err(|_e| Fault::Request)?,
            y: b.parse().map_err(|_e| Fault::Request)?,
        };
        if view.x == u32::MAX
            || (domain != Domain::Pressure && view.y != 0)
            || views
                .last()
                .is_some_and(|old: &View| (old.x, old.y) >= (view.x, view.y))
        {
            return Err(Fault::Request);
        }
        views.push(view);
    }
    if views.is_empty() || views.len() > 6 {
        return Err(Fault::Request);
    }
    Ok(views)
}

// Check SQL proposals under the independent request, including all
// missing positions and the context in which each complement applies.
fn check_sql(views: &[View], mut input: &[u8]) -> Result<Vec<u8>, Fault> {
    let mut meter = Meter {
        left: 16384,
        ..Meter::default()
    };
    let mut answers = Vec::new();
    for &view in views {
        for condition in 0..4 {
            let q = Request { view, condition };
            let header = input.split_off(..HEADER).ok_or(Fault::Binding)?;
            q.check_binding(header)?;
            let size = usize::from(*input.split_off_first().ok_or(Fault::Coverage)?);
            let proof = input.split_off(..size).ok_or(Fault::Coverage)?;
            answers.extend(family::verify(q, proof, false, &mut meter)?);
        }
    }
    if !input.is_empty() {
        return Err(Fault::Coverage);
    }
    Ok(answers)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let argv: Vec<_> = std::env::args().skip(1).collect();
    let [domain, visible, operation, rest @ ..] = argv.as_slice() else {
        return Err("expected domain, visible views and operation".into());
    };
    let views = requests(domain, visible).map_err(|e| format!("request {e:?}"))?;
    #[expect(
        clippy::disallowed_methods,
        reason = "the measurement owns the certificate pipe"
    )]
    let mut out = io::stdout().lock();
    if operation == "sql" && rest.is_empty() {
        let mut input = Vec::new();
        io::stdin().lock().take(8192).read_to_end(&mut input)?;
        let answer = check_sql(&views, &input).map_err(|e| format!("proposal {e:?}"))?;
        out.write_all(&answer)?;
        out.flush()?;
        return Ok(());
    }
    let [method, mode, limit, repeat] = rest else {
        return Err("expected method, reuse, grant and count".into());
    };
    let plan = Plan {
        operation: operation.parse()?,
        method: method.parse()?,
        reuse: match mode.as_str() {
            "0" => Reuse::Separate,
            "1" => Reuse::View,
            "2" if operation == "0" => Reuse::Condition,
            _ => return Err("unknown reuse mode".into()),
        },
        views,
    };
    let grant = limit.parse()?;
    let count: u8 = repeat.parse()?;
    if plan.operation > 3
        || plan.method > [2, 7, 2, 3][usize::from(plan.operation)]
        || (plan.operation == 1 && plan.reuse != Reuse::Separate)
        || grant == 0
        || count > 64
    {
        return Err("unknown operation, invalid method, grant or repeat".into());
    }
    let start = std::time::Instant::now();
    let mut data = None;
    for _ in 0..count {
        let packet =
            investigate(std::hint::black_box(&plan), grant).map_err(|e| format!("batch {e:?}"))?;
        if data.as_ref().is_some_and(|prior| *prior != packet) {
            return Err("repeat mismatch".into());
        }
        data = Some(packet);
    }
    if let Some(bytes) = data {
        out.write_all(&bytes)?;
    }
    out.flush()?;
    let elapsed = start.elapsed().as_nanos();
    let status = std::fs::read_to_string("/proc/self/status")?;
    let peak: u64 = status
        .split_once("VmHWM:")
        .ok_or("no resident peak")?
        .1
        .split_whitespace()
        .next()
        .ok_or("empty resident peak")?
        .parse()?;
    #[expect(
        clippy::disallowed_methods,
        reason = "telemetry has a separate host pipe"
    )]
    let mut telemetry = io::stderr().lock();
    writeln!(telemetry, "{elapsed} {}", peak * 1024)?;
    Ok(())
}
