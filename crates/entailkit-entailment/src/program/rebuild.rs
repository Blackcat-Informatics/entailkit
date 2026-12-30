// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The clauses that put a created node inside a triple term of the graph.

use alloc::format;

use entailkit_core::{HandleError, bytes_of};
use entailkit_ir::{Part, TermRef, TheoryDraft};

use super::{Fault, Reader, rule_bytes};
use crate::rules::{Profile, Relation};

/// The symbol that builds a triple term from its parts. No name of a constant
/// is equal to it.
const CONSTRUCTOR: &str = "triple-term-of";

impl Reader<'_, '_> {
    /// States how each rule that creates a node puts it inside the triple
    /// terms of the graph, as [`Rebuild`](crate::rules::Rebuild) says.
    ///
    /// Each depth has a relation of its own, so no clause reaches its own
    /// premise and the construction ends. A graph with no triple term has none
    /// of these clauses and no constructor.
    pub(super) fn rebuild(&mut self, profile: Profile) -> Result<(), Fault> {
        let rebuilds = profile.rebuilds();
        if rebuilds.is_empty() || self.levels == 0 {
            return Ok(());
        }
        let constructor = self.applied(CONSTRUCTOR, 3, self.ty)?;
        self.declare(Part::Constructor, 0, |draft| draft.constructor(constructor))?;
        let constructor = self.declare(Part::Term, 0, |draft| draft.constant(constructor))?;
        // The triple term, its parts and what takes the place of its object.
        let (variables, terms) = self.bind(5)?;
        let &[whole, subject, predicate, object, put] = &terms[..] else {
            return Err(HandleError::Full.into());
        };
        let built = self.term(constructor, &[subject, predicate, put])?;
        let parts = self.marking(Relation::TripleTermParts, 4)?;
        let parts = self.apply(parts, &[whole, subject, predicate, object])?;
        for rebuild in rebuilds {
            let image = self.marking(rebuild.image, 2)?;
            let listed = self.apply(image, &[whole, put])?;
            let mut before = self.marking(rebuild.node, 2)?;
            for depth in 0..rebuild.depths(self.levels) {
                self.meter.reserve(1)?;
                let name = format!("{}-{depth}", rebuild.image.name());
                let result = self.declare(Part::Type, 0, TheoryDraft::prop)?;
                let symbol = self.applied(&name, 2, result)?;
                let images = self.declare(Part::Term, 0, |draft| draft.constant(symbol))?;
                let inner = self.apply(before, &[object, put])?;
                let head = self.apply(images, &[whole, built])?;
                let at = self.apply(images, &[whole, put])?;
                self.declare(Part::Rule, rule_bytes(5, 2), |draft| {
                    draft.rule(&variables, &[parts, inner], head)
                })?;
                self.declare(Part::Rule, rule_bytes(2, 1), |draft| {
                    draft.rule(&[variables[0], variables[4]], &[at], listed)
                })?;
                before = images;
            }
        }
        Ok(())
    }

    /// A symbol applied to terms.
    fn term(&mut self, symbol: TermRef, row: &[TermRef]) -> Result<TermRef, Fault> {
        let most = bytes_of::<TermRef>(row.len());
        self.declare(Part::Term, most, |draft| draft.apply(symbol, row))
    }
}
