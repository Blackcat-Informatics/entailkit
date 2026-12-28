// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Pinned caller shapes and generated relations. Zero is a valid term.

use crate::Result;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Atom {
    pub vars: [usize; 2],
    pub pred: usize,
    pub negative: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Fact {
    pub pair: [u32; 2],
    pub pred: usize,
    pub negative: bool,
    pub readings: u8,
    pub withdrawn: bool,
}

#[derive(Debug)]
pub(crate) struct Case {
    pub body: Vec<Atom>,
    pub input: Vec<Fact>,
    pub readings: u8,
    pub arity: usize,
}

impl Case {
    pub(crate) fn new(name: &str) -> Result<Self> {
        match name {
            "uncle" => {
                let mut case = Self::shape(false, false);
                case.arity = 4;
                case.body.pop();
                case.add(0, [0, 1], 0, "plain");
                case.add(1, [1, 2], 0, "plain");
                Ok(case)
            }
            "shacl3" | "shacl4" => {
                let mut case = Self::shape(true, false);
                if name == "shacl4" {
                    case.arity = 4;
                }
                for i in 0..128 {
                    case.add(0, [2 * i, 256 + i], i, "plain");
                    case.add(1, [256 + i, 384 + i], i, "plain");
                    case.add(2, [384 + i, 2 * i + 1], i, "plain");
                }
                Ok(case)
            }
            "clash" => {
                let mut case = Self::shape(true, false);
                case.arity = 4;
                // The two type atoms read the same predicate in different slots.
                case.body[1].vars = [2, 0];
                case.body[2] = Atom {
                    vars: [2, 1],
                    pred: 1,
                    negative: false,
                };
                case.add(0, [0, 1], 0, "plain");
                case.add(1, [2, 0], 0, "plain");
                case.add(1, [2, 1], 1, "plain");
                Ok(case)
            }
            _ => Self::stress(name),
        }
    }

    pub(crate) fn shape(cycle: bool, signed: bool) -> Self {
        let edges = [[0, 1], [1, 2], if cycle { [2, 0] } else { [2, 3] }];
        Self {
            body: edges
                .into_iter()
                .enumerate()
                .map(|(pred, vars)| Atom {
                    vars,
                    pred,
                    negative: signed && pred == 1,
                })
                .collect(),
            input: Vec::new(),
            readings: 1,
            arity: 3,
        }
    }

    pub(crate) fn width(&self) -> usize {
        self.body
            .iter()
            .flat_map(|atom| atom.vars)
            .max()
            .map_or(0, |v| v + 1)
    }

    fn stress(name: &str) -> Result<Self> {
        let mut parts = name.split('-');
        let shape = parts.next().ok_or("missing shape")?;
        let n: u32 = parts.next().ok_or("missing size")?.parse()?;
        let layout = parts.next().ok_or("missing layout")?;
        let valid = match shape {
            "path" | "fan" | "cycle" | "hub" => matches!(n, 16 | 128),
            "dense" => matches!(n, 8 | 16),
            _ => false,
        };
        if !valid
            || parts.next().is_some()
            || !matches!(layout, "plain" | "signed" | "split" | "shared")
        {
            return Err("outside the registered shapes".into());
        }
        let mut case = Self::shape(
            matches!(shape, "cycle" | "hub" | "dense"),
            layout != "plain",
        );
        if matches!(layout, "split" | "shared") {
            case.readings = 4;
        }
        for i in 0..n {
            if shape == "dense" {
                for j in 0..n {
                    for edge in 0..3 {
                        case.add(edge, [i, j], n * i + j, layout);
                    }
                }
            } else {
                let y = if matches!(shape, "fan" | "hub") { 0 } else { i };
                case.add(0, [i, y], i, layout);
                case.add(1, [y, i], i, layout);
                case.add(2, [i, i], i, layout);
            }
        }
        Ok(case)
    }

    fn add(&mut self, pred: usize, pair: [u32; 2], i: u32, layout: &str) {
        let first = (i + u32::from(pred == 1 && i % 2 == 1)) % u32::from(self.readings);
        let mut readings = 1 << first;
        if layout == "shared" {
            readings |= 1 << ((first + 1) % 4);
        }
        let fact = Fact {
            pair,
            pred,
            negative: self.body[pred].negative,
            readings,
            withdrawn: pred == 0 && i.is_multiple_of(2),
        };
        self.input.push(fact);
        if fact.negative {
            self.input.push(Fact {
                negative: false,
                ..fact
            });
        }
        if pred == 0 && layout == "shared" && i.is_multiple_of(4) {
            self.input.push(Fact {
                withdrawn: false,
                ..fact
            });
        }
    }
}
