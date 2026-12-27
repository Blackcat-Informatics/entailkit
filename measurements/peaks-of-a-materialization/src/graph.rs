// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A fixed schema and two statements per instance.

use entailkit::entailment::{Term, Triple};

use crate::Result;

const SUBCLASS: &str = "http://www.w3.org/2000/01/rdf-schema#subClassOf";
const DOMAIN: &str = "http://www.w3.org/2000/01/rdf-schema#domain";
const RANGE: &str = "http://www.w3.org/2000/01/rdf-schema#range";
const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

/// Select a name with the high half of the product of the next `SplitMix`
/// word and the number of choices. Every input uses the same sequence.
fn choose<'a>(seed: &mut u64, choices: &'a [String]) -> Result<&'a str> {
    *seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut word = *seed;
    word = (word ^ (word >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    word = (word ^ (word >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    let product = u128::from(word ^ (word >> 31)) * choices.len() as u128;
    Ok(&choices[usize::try_from(product >> 64)?])
}

/// The names that the triples borrow.
pub(crate) struct Names {
    classes: [String; 8],
    properties: [String; 4],
    instances: Vec<String>,
}

impl Names {
    pub(crate) fn new(size: usize) -> Self {
        Self {
            classes: std::array::from_fn(|i| format!("urn:class:{i}")),
            properties: std::array::from_fn(|i| format!("urn:property:{i}")),
            instances: (0..size).map(|i| format!("urn:instance:{i}")).collect(),
        }
    }

    pub(crate) fn graph(&self) -> Result<Vec<Triple<'_>>> {
        let mut seed = 42;
        let mut graph = Vec::new();
        let mut add = |subject, predicate, object| {
            graph.push(Triple {
                subject: Term::Iri(subject),
                predicate,
                object: Term::Iri(object),
            });
        };
        for (i, class) in self.classes.iter().enumerate().skip(1) {
            add(class, SUBCLASS, &self.classes[(i - 1) / 2]);
        }
        for property in &self.properties {
            for predicate in [DOMAIN, RANGE] {
                add(property, predicate, choose(&mut seed, &self.classes)?);
            }
        }
        for instance in &self.instances {
            add(instance, TYPE, choose(&mut seed, &self.classes)?);
            let property = choose(&mut seed, &self.properties)?;
            add(instance, property, choose(&mut seed, &self.instances)?);
        }
        Ok(graph)
    }
}
