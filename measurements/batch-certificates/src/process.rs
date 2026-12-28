// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A stream verifier owns its parent receipt. The only request data
//! after setup are a step lease and the proposed certificate.

use crate::{
    Result, checker,
    model::{Checked, Context, DELTAS, Fault, Graph, INITIAL, Id, METHODS, Row, Work, require},
};
use std::io::{self, Read, Write};
use std::process::{Child, Command, Stdio};

struct Parent {
    generation: usize,
    branch: u8,
    receipt: Id,
    rows: Vec<Row>,
}

impl Parent {
    fn accept(&mut self, g: &Graph, method: &str, data: &[u8], work: &mut Work) -> Checked<()> {
        require(self.generation < DELTAS.len())?;
        if self.generation == 0 || method == "rebuild" {
            g.admit(work)?;
        }
        let ctx = Context {
            graph: g,
            previous: self.receipt,
            generation: self.generation,
            branch: self.branch,
        };
        let accepted = checker::verify(&ctx, &self.rows, data, work)?;
        self.receipt = accepted.receipt;
        if method == "batch" {
            self.rows = accepted.table;
        }
        self.generation += 1;
        Ok(())
    }
}

fn read_u64(input: &mut impl Read) -> io::Result<u64> {
    let mut bytes = [0; 8];
    input.read_exact(&mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}

pub(crate) fn serve(name: &str, base: &str, method: &str, branch: u8) -> Result<()> {
    require(METHODS.contains(&method))?;
    let g = Graph::with_program(name, base, "reach-copy-v1", crate::model::ALLOWED)?;
    let mut parent = Parent {
        generation: 0,
        branch,
        receipt: INITIAL,
        rows: Vec::new(),
    };
    let mut input = io::stdin().lock();
    #[expect(
        clippy::disallowed_methods,
        reason = "the binary checker protocol uses this pipe"
    )]
    let mut output = io::stdout().lock();
    loop {
        let lease = read_u64(&mut input)?;
        let size = usize::try_from(read_u64(&mut input)?)?;
        if size == 0 {
            output.write_all(&[u8::from(parent.generation == DELTAS.len())])?;
            output.flush()?;
            return Ok(());
        }
        require(size <= 4096)?;
        let mut data = vec![0; size];
        input.read_exact(&mut data)?;
        let mut work = Work { left: lease };
        let code = match parent.accept(&g, method, &data, &mut work) {
            Ok(()) => 0,
            Err(Fault::Stop) => 1,
            Err(Fault::Invalid) => 2,
        };
        let held = if parent.generation == 0 {
            0
        } else {
            g.retained(parent.rows.len())
        };
        output.write_all(&[code])?;
        output.write_all(&work.left.to_le_bytes())?;
        output.write_all(&parent.receipt)?;
        output.write_all(&(held as u64).to_le_bytes())?;
        output.flush()?;
    }
}

pub(crate) struct Verifier(Child);
pub(crate) struct Reply {
    pub(crate) status: Checked<()>,
    pub(crate) receipt: Id,
    pub(crate) held: usize,
}

impl Verifier {
    pub(crate) fn start(name: &str, base: &str, method: &str, branch: u8) -> Result<Self> {
        Ok(Self(
            Command::new(std::env::current_exe()?)
                .args(["--check", name, base, method, &branch.to_string()])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?,
        ))
    }

    fn request(&mut self, lease: u64, data: &[u8]) -> Result<&mut impl Read> {
        let tx = self.0.stdin.as_mut().ok_or("missing checker input")?;
        tx.write_all(&lease.to_le_bytes())?;
        tx.write_all(&(data.len() as u64).to_le_bytes())?;
        tx.write_all(data)?;
        tx.flush()?;
        self.0
            .stdout
            .as_mut()
            .ok_or_else(|| "missing checker output".into())
    }

    pub(crate) fn check(&mut self, data: &[u8], work: &mut Work) -> Result<Reply> {
        require(!data.is_empty())?;
        // Both copies must fit before transferring the first byte.
        work.take(2 * data.len().div_ceil(64))?;
        let rx = self.request(work.left, data)?;
        let mut code = [0];
        rx.read_exact(&mut code)?;
        let status = match code {
            [0] => Ok(()),
            [1] => Err(Fault::Stop),
            [2] => Err(Fault::Invalid),
            _ => return Err("unknown checker status".into()),
        };
        let left = read_u64(rx)?;
        require(left <= work.left)?;
        work.left = left;
        let mut receipt = INITIAL;
        rx.read_exact(&mut receipt)?;
        let held = usize::try_from(read_u64(rx)?)?;
        Ok(Reply {
            status,
            receipt,
            held,
        })
    }

    pub(crate) fn finish(mut self) -> Result<bool> {
        let mut complete = [0];
        self.request(0, &[])?.read_exact(&mut complete)?;
        require(self.0.wait()?.success() && complete[0] <= 1)?;
        Ok(complete == [1])
    }
}
