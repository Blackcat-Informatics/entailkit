// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Versioned inputs and proof vocabulary. Neither process trusts a supplied scope.

use entailkit_core::Digest;

pub(crate) type Id = [u8; 32];
pub(crate) const A: u8 = 1;
pub(crate) const B: u8 = 2;
pub(crate) const AC: u8 = 4;
pub(crate) const CD: u8 = 8;
pub(crate) const DENY: u8 = 16;
pub(crate) const BLOCK: u8 = 32;
pub(crate) const ALLOWED: u8 = 63;
pub(crate) const CAP: u64 = 1 << 24;
pub(crate) const METHODS: [&str; 3] = ["full", "rebuild", "batch"];
pub(crate) const SOURCES: [&str; 8] = [
    "path-3",
    "cycle-3",
    "path-8",
    "cycle-8",
    "path-32",
    "cycle-32",
    "path-512",
    "cycle-512",
];
pub(crate) const INITIAL: Id = [0; 32];
// One operation per byte. A high bit removes the named input.
pub(crate) const DELTAS: [(&str, &[u8]); 15] = [
    ("initial", &[]),
    ("seed", &[A]),
    ("oppose", &[DENY]),
    ("block", &[BLOCK]),
    ("unblock", &[128 | BLOCK]),
    ("withdraw", &[128 | A]),
    ("retract", &[128 | DENY]),
    ("restore", &[A]),
    ("independent", &[B]),
    ("copy", &[AC, CD]),
    ("redundant", &[128 | B]),
    ("dispute", &[DENY]),
    ("origin", &[128 | A]),
    ("replace", &[B, 128 | DENY]),
    ("clear", &[128 | B, 128 | CD, 128 | AC]),
];
pub(crate) const SELECTION: [u8; 15] = [0, 1, 17, 49, 17, 16, 0, 1, 3, 15, 13, 29, 28, 14, 0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    Stop,
    Invalid,
}
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Fault {}
pub(crate) type Checked<T> = Result<T, Fault>;
pub(crate) fn require(ok: bool) -> Checked<()> {
    if ok { Ok(()) } else { Err(Fault::Invalid) }
}

/// Each phase spends from the remainder of a single trace budget.
pub(crate) struct Work {
    pub(crate) left: u64,
}
impl Work {
    pub(crate) fn take(&mut self, n: usize) -> Checked<()> {
        self.left = self.left.checked_sub(n as u64).ok_or(Fault::Stop)?;
        Ok(())
    }
    pub(crate) fn lines(&mut self, n: usize) -> Checked<()> {
        self.take(n.div_ceil(64))
    }
    pub(crate) fn digest(&mut self, bytes: &[u8]) -> Checked<Id> {
        self.lines(bytes.len())?;
        Ok(*Digest::of(bytes).as_bytes())
    }
}

// Keys 0..n are reach rows. The last five keys are copy C, copy D,
// opposition, visible support and visible opposition. Each edge has a
// distinct step id. For a rule step the id fixes its premise keys.
pub(crate) const EDGE: u16 = 16;
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Row {
    pub(crate) rule: u16,
    pub(crate) rank: u16,
}
pub(crate) const NONE: Row = Row { rule: 0, rank: 0 };
impl Row {
    pub(crate) const fn new(rule: u16, rank: u16) -> Self {
        Self { rule, rank }
    }
    pub(crate) fn put(self, b: &mut Vec<u8>) {
        b.extend(self.rule.to_le_bytes());
        b.extend(self.rank.to_le_bytes());
    }
}

pub(crate) struct Graph {
    pub(crate) base: String,
    pub(crate) n: usize,
    pub(crate) edges: Vec<(usize, usize)>,
    pub(crate) identity: Id,
    pub(crate) selection: [u8; 15],
}
pub(crate) fn flag(yes: bool) -> u8 {
    u8::from(yes)
}
pub(crate) fn signs(g: &Graph, rows: &[Row]) -> u8 {
    let n = g.n;
    flag(rows[n - 1] != NONE)
        | (flag(rows[n + 2] != NONE) << 1)
        | (flag(rows[n + 3] != NONE) << 2)
        | (flag(rows[n + 4] != NONE) << 3)
}
const PIN: &str = "03c42bc7cf3ff81423988e3f9d0cfd76e410c36f81f7fe8065ae264a8c07f044";

fn field<'a>(row: &'a str, key: &str) -> Checked<&'a str> {
    row.split_ascii_whitespace()
        .find_map(|f| f.strip_prefix(key))
        .ok_or(Fault::Invalid)
}

fn selected(row: &str) -> Checked<u8> {
    let mut mask = 0;
    for (key, bit) in [("seed=", A), ("opposition=", DENY), ("block=", BLOCK)] {
        match field(row, key)? {
            "true" => mask |= bit,
            "false" => (),
            _ => return Err(Fault::Invalid),
        }
    }
    Ok(mask)
}

impl Graph {
    pub(crate) fn load(name: &str, input: &str) -> Checked<Self> {
        require(SOURCES.contains(&name) && Digest::of(input.as_bytes()).to_string() == PIN)?;
        let mut selection = SELECTION;
        let mut snapshot = None;
        let mut active = false;
        let mut seen = 0;
        let mut imported = 0;
        let mut names = Vec::new();
        let mut snapshots = std::collections::BTreeSet::new();
        for line in input.lines() {
            if let Some(rest) = line.strip_prefix("graph ") {
                let source = rest.split_ascii_whitespace().next().ok_or(Fault::Invalid)?;
                active = source == name;
                names.push(source);
            } else if let Some(id) = line.strip_prefix("snapshot ") {
                require(snapshots.insert(id))?;
                if active {
                    require(snapshot.replace(id).is_none())?;
                }
            } else if let Some(rest) = line.strip_prefix("settled ") {
                seen += 1;
                if active {
                    require(imported < 7 && field(rest, "edit=")? == DELTAS[imported].0)?;
                    selection[imported] = selected(rest)?;
                    imported += 1;
                }
            }
        }
        require(names == SOURCES[..6] && snapshots.len() == 6 && seen == 42)?;
        require(imported == if name.ends_with("-512") { 0 } else { 7 } && selection == SELECTION)?;
        let base = if name.ends_with("-512") {
            "generated"
        } else {
            snapshot.ok_or(Fault::Invalid)?
        };
        let mut graph = Self::with_program(name, base, "reach-copy-v1", ALLOWED)?;
        graph.selection = selection;
        Ok(graph)
    }
    pub(crate) fn with_program(
        name: &str,
        base: &str,
        version: &str,
        permissions: u8,
    ) -> Checked<Self> {
        require(SOURCES.contains(&name))?;
        let (shape, size) = name.split_once('-').ok_or(Fault::Invalid)?;
        let n = size.parse::<usize>().map_err(|_invalid| Fault::Invalid)?;
        let mut edges: Vec<_> = (1..n).map(|x| (x - 1, x)).collect();
        if shape == "cycle" {
            edges.push((n - 1, 0));
        }
        require(if n == 512 {
            base == "generated"
        } else {
            base.len() == 64 && base.bytes().all(|c| c.is_ascii_hexdigit())
        })?;
        let spec =
            format!("batch-v1/{version}/{name}/{base}/permissions={permissions}/last/visible");
        Ok(Self {
            base: base.to_string(),
            n,
            edges,
            identity: *Digest::of(spec.as_bytes()).as_bytes(),
            selection: SELECTION,
        })
    }
    pub(crate) const fn len(&self) -> usize {
        self.n + 5
    }
    // Canonical normalized input: snapshot, identity, size, edge count, edge pairs,
    // and 15 target masks. The ordered delta program is fixed in the binary.
    pub(crate) fn storage(&self) -> usize {
        1 + self.base.len() + 32 + 2 + 2 + 4 * self.edges.len() + self.selection.len()
    }
    pub(crate) fn admit(&self, work: &mut Work) -> Checked<()> {
        work.take(4 + self.edges.len() + self.selection.len())?;
        work.lines(self.storage())
    }
    pub(crate) fn retained(&self, rows: usize) -> usize {
        self.storage() + 35 + 4 * rows
    }
}

pub(crate) struct Context<'a> {
    pub(crate) graph: &'a Graph,
    pub(crate) previous: Id,
    pub(crate) branch: u8,
    pub(crate) generation: usize,
}
impl Context<'_> {
    pub(crate) fn selection(&self) -> u8 {
        self.graph.selection[self.generation]
    }
    pub(crate) fn header(&self, work: &mut Work) -> Checked<Vec<u8>> {
        let step = self.generation;
        let id = u8::try_from(step).map_err(|_invalid| Fault::Invalid)?;
        let from = step.checked_sub(1).map_or(0, |i| self.graph.selection[i]);
        let to = self.selection();
        let ops = DELTAS[step].1;
        work.take(8 + 2 * ops.len())?;
        work.lines(105 + ops.len())?;
        let mut h = b"BCH1".to_vec();
        h.extend(self.graph.identity);
        h.extend(self.previous);
        h.extend([
            self.branch,
            id,
            from,
            to,
            u8::try_from(ops.len()).map_err(|_invalid| Fault::Invalid)?,
        ]);
        h.extend(ops);
        require(h.len() == 73 + ops.len())?;
        let mut current = from;
        for &op in ops {
            let bit = op & 127;
            require(
                bit.is_power_of_two()
                    && bit & ALLOWED != 0
                    && (current & bit == 0) == (op & 128 == 0),
            )?;
            current ^= bit;
        }
        require(current == to)?;
        let snapshot = work.digest(&h)?;
        h.extend(snapshot);
        Ok(h)
    }
}

pub(crate) fn commitment(header: &[u8], rows: &[Row], answer: u8, work: &mut Work) -> Checked<Id> {
    work.take(rows.len() + 1)?;
    work.lines(header.len() + 4 * rows.len() + 1)?;
    let mut bytes = header.to_vec();
    bytes.push(answer);
    for row in rows {
        row.put(&mut bytes);
    }
    work.digest(&bytes)
}
