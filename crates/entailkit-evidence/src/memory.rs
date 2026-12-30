// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The memory that evidence requests, and what naming it requests.
//!
//! These are sizes of memory, as [`Quantity::Memory`] counts it. The logical
//! size of evidence is that of [`Evidence::bytes`].
//!
//! [`Quantity::Memory`]: entailkit_core::Quantity::Memory

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use entailkit_core::{Digest, bytes_of, gather_bytes, key_bytes, map_bytes};
use entailkit_ir::Sign;
use entailkit_terms::TermId;

use crate::certificate::{
    Argument, Block, BlockStep, HeadPlace, Placeholder, Position, Rank, Reach, Summarized,
    SummaryTable, SummaryValue, Support, TerminationCertificate, Trace,
};
use crate::chase::{Chase, ChaseRow, ChaseStep, ChaseTable, Value, Witness};
use crate::proof::{Body, Closure, Derivation, Evidence, Explanation, Interpretation, Step, Table};

/// The most bytes that a key takes for each entry it holds: a digest, or a
/// number with its length.
const NAMED: u64 = 40;

/// The most bytes that a key of some entries requests.
const fn key_size(entries: u64) -> u64 {
    key_bytes(entries.saturating_mul(NAMED))
}

/// The most bytes that
/// [`source_identity`](crate::source_identity) requests for some scopes.
#[must_use]
pub const fn source_size(scopes: usize) -> u64 {
    gather_bytes::<Digest>(scopes).saturating_add(key_size(scopes as u64))
}

impl Step {
    /// The bytes the step boxes.
    fn boxed(&self) -> u64 {
        match self {
            Self::Claim(_) => 0,
            Self::Rule {
                substitution,
                premises,
                ..
            } => bytes_of::<TermId>(substitution.len()) + bytes_of::<u32>(premises.len()),
        }
    }
}

impl Derivation {
    /// The bytes the derivation requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        let boxed = self.steps.iter().map(Step::boxed);
        bytes_of::<Step>(self.steps.len()) + boxed.sum::<u64>()
    }
}

impl Table {
    /// The bytes the table requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        let rows = self.rows.iter().map(|row| bytes_of::<TermId>(row.len()));
        bytes_of::<Box<[TermId]>>(self.rows.len()) + rows.sum::<u64>()
    }
}

/// The bytes that a list of tables requests.
fn tabled(tables: &[Table]) -> u64 {
    let rows = tables.iter().map(Table::memory);
    bytes_of::<Table>(tables.len()) + rows.sum::<u64>()
}

impl Interpretation {
    /// The bytes the interpretation requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        tabled(&self.tables)
    }
}

impl Explanation {
    /// The bytes the explanation requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        let levels = self.levels.iter().map(|level| tabled(level));
        self.derivation.memory()
            + bytes_of::<Digest>(self.identities.len())
            + bytes_of::<Box<[Table]>>(self.levels.len())
            + levels.sum::<u64>()
    }
}

impl Closure {
    /// The bytes the closure requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        self.interpretation.memory() + self.derivation.memory()
    }

    /// The most bytes that [`Closure::identity`] requests.
    #[must_use]
    pub fn naming(&self) -> u64 {
        named(&self.interpretation.tables)
    }
}

/// The bytes that a list of positions requests.
fn places<'a>(positions: impl ExactSizeIterator<Item = &'a Position>) -> u64 {
    positions.fold(0, |sum, position| {
        sum + bytes_of::<Option<TermId>>(position.constants.len())
    })
}

/// The bytes that the reaches of an argument request.
fn reached(reaches: &[Reach]) -> u64 {
    let held = reaches
        .iter()
        .map(|reach| bytes_of::<Position>(reach.positions.len()) + places(reach.positions.iter()));
    bytes_of::<Reach>(reaches.len()) + held.sum::<u64>()
}

impl Block {
    /// The bytes the block requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        let steps = self.steps.iter().map(|step| {
            bytes_of::<Placeholder>(step.substitution.len())
                + bytes_of::<Support>(step.premises.len())
        });
        bytes_of::<BlockStep>(self.steps.len())
            + steps.sum::<u64>()
            + bytes_of::<Placeholder>(self.values.len())
            + bytes_of::<Support>(self.head.len())
    }
}

impl Argument {
    /// The bytes the argument requests besides itself.
    fn memory(&self) -> u64 {
        match self {
            Self::Ranks(ranks) => {
                let held = places(ranks.iter().map(|rank| &rank.position));
                bytes_of::<Rank>(ranks.len()) + held
            }
            Self::Joint(reaches) => reached(reaches),
            Self::Restricted { reaches, blocks } => {
                let blocked = blocks.iter().map(Block::memory);
                reached(reaches) + bytes_of::<Block>(blocks.len()) + blocked.sum::<u64>()
            }
            Self::SuperWeak(traces) => {
                let places = traces.iter().map(|trace| trace.places.len()).sum();
                bytes_of::<Trace>(traces.len()) + bytes_of::<HeadPlace>(places)
            }
            Self::Summary { witnesses, tables } => {
                let rows = tables.iter().map(|table| {
                    let values = table.rows.iter().map(|row| row.len()).sum();
                    bytes_of::<Box<[SummaryValue]>>(table.rows.len())
                        + bytes_of::<SummaryValue>(values)
                });
                bytes_of::<Summarized>(witnesses.len())
                    + bytes_of::<SummaryTable>(tables.len())
                    + rows.sum::<u64>()
            }
        }
    }
}

impl TerminationCertificate {
    /// The bytes the certificate requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        self.schedule.len() as u64 + self.argument.memory()
    }
}

impl Witness {
    /// The bytes the witness boxes.
    #[must_use]
    pub const fn boxed(&self) -> u64 {
        bytes_of::<Value>(self.frontier.len())
    }
}

impl ChaseStep {
    /// The bytes the step boxes.
    fn boxed(&self) -> u64 {
        match self {
            Self::Claim(_) | Self::Head { .. } => 0,
            Self::Rule {
                substitution,
                premises,
                ..
            } => bytes_of::<Value>(substitution.len()) + bytes_of::<u32>(premises.len()),
            Self::Trigger {
                substitution,
                witnesses,
                premises,
                ..
            } => {
                bytes_of::<Value>(substitution.len())
                    + bytes_of::<u32>(witnesses.len() + premises.len())
            }
        }
    }
}

impl ChaseTable {
    /// The bytes the table requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        let rows = self
            .rows
            .iter()
            .map(|row| bytes_of::<Value>(row.values.len()));
        bytes_of::<ChaseRow>(self.rows.len()) + rows.sum::<u64>()
    }
}

impl Chase {
    /// The bytes the chase requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        let witnesses = self.witnesses.iter().map(Witness::boxed);
        let steps = self.steps.iter().map(ChaseStep::boxed);
        let tables = self.tables.iter().map(ChaseTable::memory);
        let tables = tables.chain([bytes_of::<[Value; 3]>(self.quoted.len())]);
        self.certificate.memory()
            + bytes_of::<Witness>(self.witnesses.len())
            + bytes_of::<ChaseStep>(self.steps.len())
            + bytes_of::<ChaseTable>(self.tables.len())
            + witnesses.chain(steps).chain(tables).sum::<u64>()
    }

    /// The most bytes that [`Chase::identity`] requests.
    #[must_use]
    pub fn naming(&self) -> u64 {
        // The digests of the witnesses and those of the steps, in order and
        // sorted. The sets of a certificate have a digest for some entries.
        let listed = self.witnesses.len() + self.steps.len();
        // The digests of the triple terms are listed and sorted alike.
        let listed = listed + self.quoted.len();
        let sets = [
            self.certificate.entries(),
            self.certificate.entries(),
            listed,
            listed,
        ];
        let sets = sets.iter().map(|&entries| gather_bytes::<Digest>(entries));
        let tables = self.tables.iter().map(|table| {
            let rows = map_bytes::<(Vec<Digest>, u32)>(table.rows.len());
            let values = table.rows.iter().map(|row| row.values.len()).sum();
            rows + bytes_of::<Digest>(values)
        });
        let widest = self.tables.iter().flat_map(|table| &table.rows);
        let widest = widest.map(|row| row.values.len()).max().unwrap_or(0);
        bytes_of::<Digest>(listed)
            + sets.sum::<u64>()
            + map_bytes::<((Sign, Digest), BTreeSet<(Vec<Digest>, u32)>)>(self.tables.len())
            + tables.sum::<u64>()
            + bytes_of::<Digest>(widest).saturating_mul(3)
            + key_size(self.entries() as u64)
    }
}

/// The most bytes that the content of tables requests while it is named.
fn named(tables: &[Table]) -> u64 {
    let rows = tables.iter().map(|table| {
        let values = table.rows.iter().map(|row| row.len()).sum();
        map_bytes::<Box<[Digest]>>(table.rows.len()) + bytes_of::<Digest>(values)
    });
    let widest = tables.iter().flat_map(|table| &table.rows);
    let widest = widest.map(|row| row.len()).max().unwrap_or(0);
    let entries = tables.iter().flat_map(|table| &table.rows);
    let entries = entries.map(|row| 1 + row.len()).sum::<usize>() + 2 * tables.len();
    map_bytes::<((Sign, Digest), BTreeSet<Box<[Digest]>>)>(tables.len())
        + rows.sum::<u64>()
        + bytes_of::<Digest>(widest).saturating_mul(3)
        + key_size(entries as u64)
}

impl Evidence {
    /// The bytes the evidence requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        self.body.memory()
    }

    /// The most bytes that [`Evidence::identity`] requests.
    #[must_use]
    pub fn naming(&self) -> u64 {
        let concluded = |derivation: &Derivation| {
            let widest = derivation.steps.iter().map(|step| match step {
                Step::Claim(_) => 1,
                Step::Rule {
                    substitution,
                    premises,
                    ..
                } => 4 + substitution.len() + premises.len(),
            });
            let widest = widest.max().unwrap_or(0) as u64;
            bytes_of::<Digest>(derivation.steps.len()) + key_size(widest)
        };
        match &self.body {
            Body::Derivation(derivation) => concluded(derivation) + key_size(4),
            Body::Interpretation(interpretation) => named(&interpretation.tables),
            Body::Explanation(explanation) => {
                let levels = explanation.levels.iter().map(|level| named(level));
                concluded(&explanation.derivation) + key_size(4) + levels.sum::<u64>()
            }
            Body::Chase(chase) => chase.naming(),
        }
    }
}

impl Body {
    /// The bytes the evidence requests besides itself.
    #[must_use]
    pub fn memory(&self) -> u64 {
        match self {
            Self::Derivation(derivation) => derivation.memory(),
            Self::Explanation(explanation) => explanation.memory(),
            Self::Interpretation(interpretation) => interpretation.memory(),
            Self::Chase(chase) => bytes_of::<Chase>(1) + chase.memory(),
        }
    }
}
