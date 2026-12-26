// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The sources of the case record that are stated in words and have no
//! file: the four of the stratum `answers`, and the two small tuning
//! sources on which this path is tried.
//!
//! Each judgment is asked by one investigation from nothing, which reads
//! the scopes that the question of the judgment selects. One total ceiling
//! binds the investigations of a run, and each receives what those before
//! it left.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use entailkit::{Cancellation, Force, HandleError, Input, Literal, SourceRef, TheoryDraft};
use withdrawal_pilot::{Judged, take};

use crate::arms::host;
use crate::theory::Stated;

/// Whether a claim states its atom or the opposite of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sign {
    Atom,
    Opposite,
}

/// One theory over propositions, with the judgments asked of it.
#[derive(Debug)]
pub(crate) struct Case {
    pub(crate) name: &'static str,
    /// Every scope, those without a claim included.
    scopes: &'static [&'static str],
    /// The scope, the sign and the atom of each claim.
    claims: &'static [(&'static str, Sign, &'static str)],
    /// The head and the body of each rule.
    rules: &'static [(&'static str, &'static [&'static str])],
    question: &'static str,
    /// The name of each judgment and the scopes that its question reads.
    judgments: &'static [(&'static str, &'static [&'static str])],
}

/// The sources by name. The judgment `growth.conflict-replaced` is under a
/// contract that the engine does not evaluate, so it is not here.
const CASES: &[Case] = &[
    Case {
        name: "diamond",
        scopes: &["a", "b", "c"],
        claims: &[("a", Sign::Atom, "p"), ("b", Sign::Atom, "p")],
        rules: &[("q", &["p"])],
        question: "q",
        judgments: &[
            ("diamond.both", &["a", "b"]),
            ("diamond.one-left", &["b"]),
            ("diamond.none-left", &["c"]),
        ],
    },
    Case {
        name: "cycle",
        scopes: &["a", "c"],
        claims: &[("a", Sign::Atom, "p")],
        rules: &[("q", &["p"]), ("q", &["r"]), ("r", &["q"])],
        question: "r",
        judgments: &[("cycle.before", &["a"]), ("cycle.after", &["c"])],
    },
    Case {
        name: "conflict",
        scopes: &["a", "b"],
        claims: &[("a", Sign::Atom, "p"), ("b", Sign::Opposite, "q")],
        rules: &[("q", &["p"])],
        question: "q",
        judgments: &[
            ("conflict.both", &["a", "b"]),
            ("conflict.support-left", &["a"]),
            ("conflict.opposition-left", &["b"]),
        ],
    },
    Case {
        name: "growth",
        scopes: &["a", "b"],
        claims: &[("a", Sign::Atom, "p"), ("b", Sign::Opposite, "q")],
        rules: &[("q", &["p"])],
        question: "q",
        judgments: &[("growth.conflict-survives", &["a", "b"])],
    },
    Case {
        name: "chain",
        scopes: &["a", "c"],
        claims: &[("a", Sign::Atom, "p0")],
        rules: &[
            ("p1", &["p0"]),
            ("p2", &["p1"]),
            ("p3", &["p2"]),
            ("p4", &["p3"]),
            ("p5", &["p4"]),
            ("p6", &["p5"]),
            ("p7", &["p6"]),
            ("p8", &["p7"]),
        ],
        question: "p8",
        judgments: &[("chain.before", &["a"]), ("chain.after", &["c"])],
    },
    Case {
        name: "fanout",
        scopes: &["a", "c"],
        claims: &[("a", Sign::Atom, "p")],
        rules: &[
            ("q1", &["p"]),
            ("q2", &["p"]),
            ("q3", &["p"]),
            ("q4", &["p"]),
            ("q5", &["p"]),
            ("q6", &["p"]),
            ("q7", &["p"]),
            ("q8", &["p"]),
            ("r", &["q1", "q2", "q3", "q4", "q5", "q6", "q7", "q8"]),
        ],
        question: "r",
        judgments: &[("fanout.before", &["a"]), ("fanout.after", &["c"])],
    },
];

/// What a run of a case produced.
#[derive(Debug)]
pub(crate) enum Outcome {
    /// The engine does not admit the theory.
    Refused(String),
    /// Each judgment with what its investigation established.
    Ran(Vec<(&'static str, Judged)>),
}

impl Case {
    /// The case of a name.
    pub(crate) fn find(name: &str) -> Option<&'static Self> {
        CASES.iter().find(|case| case.name == name)
    }

    /// States the theory and its question.
    fn stated(&self) -> Result<Stated, HandleError> {
        let mut draft = TheoryDraft::new();
        let prop = draft.prop()?;
        let mut atoms = BTreeMap::new();
        let named = self
            .claims
            .iter()
            .map(|&(_, _, atom)| atom)
            .chain(
                self.rules
                    .iter()
                    .flat_map(|&(head, body)| body.iter().copied().chain([head])),
            )
            .chain([self.question]);
        for name in named {
            if let Entry::Vacant(place) = atoms.entry(name) {
                let symbol = draft.symbol(name, prop)?;
                place.insert(draft.constant(symbol)?);
            }
        }
        for &(head, body) in self.rules {
            let body: Vec<Literal> = body
                .iter()
                .map(|atom| Literal::positive(atoms[atom]))
                .collect();
            draft.rule(&[], &body, Literal::positive(atoms[head]))?;
        }
        for &scope in self.scopes {
            let declared = draft.scope(scope)?;
            for &(_, sign, atom) in self.claims.iter().filter(|claim| claim.0 == scope) {
                let content = match sign {
                    Sign::Atom => Literal::positive(atoms[atom]),
                    Sign::Opposite => Literal::negative(atoms[atom]),
                };
                draft.claim(content, declared, Force::Asserted, SourceRef::new(scope))?;
            }
        }
        let question = draft.query(atoms[self.question])?;
        Ok(Stated::of(draft, question))
    }

    /// Prepares the theory as a run does, and makes no attempt.
    pub(crate) fn load(&self) -> Result<(), String> {
        let stated = self.stated().map_err(|error| format!("draft: {error:?}"))?;
        // A refused theory is as much a load as an admitted one.
        drop(stated.prepare(&host()));
        Ok(())
    }

    /// Asks every judgment under one total ceiling.
    pub(crate) fn run(&self, ceiling: u64) -> Result<Outcome, String> {
        let stated = self.stated().map_err(|error| format!("draft: {error:?}"))?;
        let engine = host();
        let theory = match stated.prepare(&engine) {
            Ok(theory) => theory,
            Err(rejection) => return Ok(Outcome::Refused(rejection.to_string())),
        };
        let cancellation = Cancellation::new();
        let mut left = ceiling;
        let mut found = Vec::with_capacity(self.judgments.len());
        for &(judgment, scopes) in self.judgments {
            let request = stated.request(scopes, left);
            let report = engine.investigate(&theory, &request, &cancellation);
            if let Input::Invalid(rejection) = &report.input {
                return Ok(Outcome::Refused(rejection.to_string()));
            }
            let judged = take(report)?.judged;
            // A spend above the ceiling is delivered, so that it is seen.
            left = left.saturating_sub(judged.steps);
            found.push((judgment, judged));
        }
        Ok(Outcome::Ran(found))
    }
}

#[cfg(test)]
mod tests {
    use super::{Case, Outcome, Sign};

    /// A theory of no record: one atom that is only opposed.
    const DENIED: Case = Case {
        name: "denied",
        scopes: &["x", "y"],
        claims: &[("x", Sign::Opposite, "s")],
        rules: &[],
        question: "s",
        judgments: &[("denied.first", &["x"]), ("denied.second", &["y"])],
    };

    fn judged(ceiling: u64) -> Vec<(Option<&'static str>, u64)> {
        match DENIED.run(ceiling) {
            Ok(Outcome::Ran(found)) => found
                .into_iter()
                .map(|(_, judged)| (judged.answer, judged.steps))
                .collect(),
            other => panic!("no run: {other:?}"),
        }
    }

    /// A claim of the opposite opposes its atom in its own scope alone.
    #[test]
    fn a_claim_of_the_opposite_opposes() {
        let answers: Vec<_> = judged(1 << 17)
            .into_iter()
            .map(|(answer, _)| answer)
            .collect();
        assert_eq!(answers, [Some("opposed"), Some("neither")]);
    }

    /// One ceiling binds all the judgments of a run, and not each alone.
    #[test]
    fn the_ceiling_binds_all_investigations_together() {
        let steps: Vec<u64> = judged(1 << 17)
            .into_iter()
            .map(|(_, steps)| steps)
            .collect();
        let ceiling = steps
            .iter()
            .copied()
            .max()
            .expect("two judgments were asked");
        let short = judged(ceiling);
        assert!(short.iter().map(|(_, steps)| steps).sum::<u64>() <= ceiling);
        assert!(short.iter().any(|(answer, _)| answer.is_none()));
    }
}
