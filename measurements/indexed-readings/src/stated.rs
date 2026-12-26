// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! A theory of indexed readings stated through the facade in one layout,
//! and one question put to it.

use std::collections::{BTreeMap, BTreeSet};

use entailkit::{
    Attempt, Body, Cancellation, Engine, Envelopes, EpistemicEnvelope, Evaluation, Evidence, Force,
    HandleError, HostGrant, Information, Input, Literal, PreparedTheory, QueryRef, Request,
    ResourceEnvelope, ScopeGrant, ScopeRef, Selection, SourceRef, Spend, Step, TermRef,
    TheoryDraft, TypeRef, ValueEnvelope, VariableRef,
};

use crate::source::{Atom, Mark, Reads, Theory, is_variable};

/// The scope every request asks in. It holds the witness of each bridge
/// and no claim of a source.
const ASK: &str = "ask";

/// How the readings of a theory are laid out in what the engine reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layout {
    /// One signed relation for all readings, with the reading as its
    /// first operand. A claim is stated in the scope of its source and
    /// its reading, and a request selects the readings that reach its
    /// own through the bridges.
    Column,
    /// The column layout in which a request selects every reading.
    Wide,
    /// The column layout with two relations for each relation, one for
    /// each mark, and no literal that opposes.
    Encoded,
    /// One signed relation for each reading.
    Partition,
    /// One reading alone, with what the bridges into it carried.
    Separate(usize),
    /// Every reading in one evidence scope, with no index.
    Merged,
}

/// One thing asked of the least valuation.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Probe {
    /// The marks of a ground atom in a reading.
    Marks(usize, Atom),
    /// Whether some atom of a reading has both marks.
    Glut(usize),
}

impl Probe {
    /// The reading the probe is about.
    pub(crate) const fn reading(&self) -> usize {
        match self {
            Self::Marks(reading, _) | Self::Glut(reading) => *reading,
        }
    }
}

/// The name of the scope of a source, or of a source and a reading.
fn scoped(key: &(String, Option<usize>)) -> String {
    match key {
        (source, None) => format!("s:{source}"),
        (source, Some(reading)) => format!("s:{source}:{reading}"),
    }
}

/// A fault of the draft as a message.
fn fault(error: HandleError) -> String {
    format!("draft: {error:?}")
}

/// Where an atom is stated: in a reading, or in the reading a rule
/// variable stands for.
#[derive(Debug, Clone, Copy)]
enum Place {
    Reading(usize),
    Variable(TermRef),
}

/// The draft of one layout while it is stated.
struct Builder<'theory> {
    theory: &'theory Theory,
    layout: Layout,
    draft: TheoryDraft,
    thing: TypeRef,
    place: TypeRef,
    prop: TypeRef,
    symbols: BTreeMap<String, TermRef>,
    /// The scope of each source, and of each source and reading where
    /// the layout selects by reading.
    scopes: BTreeMap<(String, Option<usize>), ScopeRef>,
    ask: ScopeRef,
}

impl<'theory> Builder<'theory> {
    /// An empty draft with its sorts.
    fn new(theory: &'theory Theory, layout: Layout) -> Result<Self, HandleError> {
        let mut draft = TheoryDraft::new();
        let sort = draft.sort("thing")?;
        let thing = draft.base(sort)?;
        let sort = draft.sort("reading")?;
        let place = draft.base(sort)?;
        let prop = draft.prop()?;
        let ask = draft.scope(ASK)?;
        Ok(Self {
            theory,
            layout,
            draft,
            thing,
            place,
            prop,
            symbols: BTreeMap::new(),
            scopes: BTreeMap::new(),
            ask,
        })
    }

    /// Whether the layout gives a relation the reading as an operand.
    const fn indexed(&self) -> bool {
        matches!(self.layout, Layout::Column | Layout::Wide | Layout::Encoded)
    }

    /// The constant of a symbol, declared at its first use.
    fn symbol(&mut self, name: String, ty: TypeRef) -> Result<TermRef, HandleError> {
        if let Some(&term) = self.symbols.get(&name) {
            return Ok(term);
        }
        let symbol = self.draft.symbol(&name, ty)?;
        let term = self.draft.constant(symbol)?;
        self.symbols.insert(name, term);
        Ok(term)
    }

    /// The type of a relation of this many operands.
    fn relation(&mut self, operands: usize) -> Result<TypeRef, HandleError> {
        let mut ty = self.prop;
        for _ in 0..operands {
            ty = self.draft.arrow(self.thing, ty)?;
        }
        if self.indexed() {
            ty = self.draft.arrow(self.place, ty)?;
        }
        Ok(ty)
    }

    /// A relation of the layout applied in a place.
    fn applied(
        &mut self,
        name: &str,
        place: Place,
        operands: &[TermRef],
    ) -> Result<TermRef, HandleError> {
        let ty = self.relation(operands.len())?;
        let name = match (self.layout, place) {
            (Layout::Partition, Place::Reading(reading)) => {
                let reading = self.theory.readings.get(reading).map(|at| at.name.as_str());
                format!("{name}@{}", reading.unwrap_or_default())
            }
            _ => name.to_owned(),
        };
        let head = self.symbol(name, ty)?;
        let mut arguments = Vec::with_capacity(operands.len() + 1);
        if self.indexed() {
            arguments.push(match place {
                Place::Variable(term) => term,
                Place::Reading(reading) => {
                    let reading = self.theory.readings.get(reading).map(|at| at.name.as_str());
                    let name = format!("x:{}", reading.unwrap_or_default());
                    self.symbol(name, self.place)?
                }
            });
        }
        arguments.extend_from_slice(operands);
        if arguments.is_empty() {
            Ok(head)
        } else {
            self.draft.apply(head, &arguments)
        }
    }

    /// A literal that gives an atom a mark. The encoded layout names the
    /// mark in the relation and supports the atom.
    fn marked(
        &mut self,
        mark: Mark,
        relation: &str,
        place: Place,
        operands: &[TermRef],
    ) -> Result<Literal, HandleError> {
        if self.layout == Layout::Encoded {
            let name = format!("r:{relation}{}", mark.sign());
            return Ok(Literal::positive(self.applied(&name, place, operands)?));
        }
        let term = self.applied(&format!("r:{relation}"), place, operands)?;
        Ok(match mark {
            Mark::Support => Literal::positive(term),
            Mark::Opposition => Literal::negative(term),
        })
    }

    /// The operands of an atom, where `variables` holds those of its rule.
    fn operands(
        &mut self,
        atom: &Atom,
        variables: &BTreeMap<&str, TermRef>,
    ) -> Result<Vec<TermRef>, String> {
        atom.operands
            .iter()
            .map(|operand| match variables.get(operand.as_str()) {
                Some(&term) => Ok(term),
                None if is_variable(operand) => Err(format!("`{operand}` is not bound")),
                None => self
                    .symbol(format!("c:{operand}"), self.thing)
                    .map_err(fault),
            })
            .collect()
    }

    /// A ground atom with a mark, in a reading.
    fn ground(&mut self, mark: Mark, atom: &Atom, reading: usize) -> Result<Literal, String> {
        let operands = self.operands(atom, &BTreeMap::new())?;
        self.marked(mark, &atom.relation, Place::Reading(reading), &operands)
            .map_err(fault)
    }

    /// The atom that holds when a reading has a glut.
    fn glut(&mut self, place: Place) -> Result<Literal, HandleError> {
        // The name has no prefix of a relation of a theory, and the
        // encoded layout states it once and not once for each mark.
        Ok(Literal::positive(self.applied("g:glut", place, &[])?))
    }

    /// The places a rule is stated in, with the variable of the reading
    /// where the layout has one.
    fn places(&mut self, held: Option<usize>) -> Result<Vec<(Place, Vec<VariableRef>)>, String> {
        let fixed = |reading| vec![(Place::Reading(reading), Vec::new())];
        Ok(match (self.layout, held) {
            (
                Layout::Column | Layout::Wide | Layout::Encoded | Layout::Partition,
                Some(reading),
            ) => fixed(reading),
            (Layout::Column | Layout::Wide | Layout::Encoded, None) => {
                let variable = self.draft.variable("R", self.place).map_err(fault)?;
                let term = self.draft.reference(variable).map_err(fault)?;
                vec![(Place::Variable(term), vec![variable])]
            }
            (Layout::Partition, None) => (0..self.theory.readings.len()).flat_map(fixed).collect(),
            (Layout::Separate(only), Some(reading)) if reading != only => Vec::new(),
            (Layout::Separate(only), _) => fixed(only),
            (Layout::Merged, _) => fixed(0),
        })
    }

    /// States the rules of the theory.
    fn rules(&mut self) -> Result<(), String> {
        let theory = self.theory;
        for rule in &theory.rules {
            for (place, mut variables) in self.places(rule.place)? {
                let mut named = BTreeMap::new();
                let atoms = rule
                    .body
                    .iter()
                    .map(|part| &part.atom)
                    .chain([&rule.head.1]);
                for operand in atoms.flat_map(|atom| &atom.operands) {
                    if is_variable(operand) && !named.contains_key(operand.as_str()) {
                        let variable = self.draft.variable(operand, self.thing).map_err(fault)?;
                        variables.push(variable);
                        let term = self.draft.reference(variable).map_err(fault)?;
                        named.insert(operand.as_str(), term);
                    }
                }
                let mut body = Vec::with_capacity(rule.body.len());
                for part in &rule.body {
                    let Reads::Marked(mark) = part.reads else {
                        return Err("a rule with default negation has no layout".to_owned());
                    };
                    let operands = self.operands(&part.atom, &named)?;
                    body.push(
                        self.marked(mark, &part.atom.relation, place, &operands)
                            .map_err(fault)?,
                    );
                }
                let operands = self.operands(&rule.head.1, &named)?;
                let head = self
                    .marked(rule.head.0, &rule.head.1.relation, place, &operands)
                    .map_err(fault)?;
                self.draft.rule(&variables, &body, head).map_err(fault)?;
            }
        }
        Ok(())
    }

    /// States, for each relation, the rule that derives the glut of a
    /// reading from an atom with both marks.
    fn gluts(&mut self) -> Result<(), String> {
        let theory = self.theory;
        for (relation, &arity) in &theory.arity {
            for (place, mut variables) in self.places(None)? {
                let mut operands = Vec::with_capacity(arity);
                for position in 0..arity {
                    let name = format!("X{position}");
                    let variable = self.draft.variable(&name, self.thing).map_err(fault)?;
                    variables.push(variable);
                    operands.push(self.draft.reference(variable).map_err(fault)?);
                }
                let body = [
                    self.marked(Mark::Support, relation, place, &operands)
                        .map_err(fault)?,
                    self.marked(Mark::Opposition, relation, place, &operands)
                        .map_err(fault)?,
                ];
                let head = self.glut(place).map_err(fault)?;
                self.draft.rule(&variables, &body, head).map_err(fault)?;
            }
        }
        Ok(())
    }

    /// States each bridge as a rule that also reads the witness of the
    /// bridge, so that a derivation names the bridges it crossed.
    fn bridges(&mut self) -> Result<(), String> {
        let theory = self.theory;
        for bridge in &theory.bridges {
            let witness = self
                .symbol(format!("b:{}", bridge.name), self.prop)
                .map_err(fault)?;
            let origin = SourceRef::new(&format!("bridge\t{}", bridge.name));
            self.draft
                .claim(
                    Literal::positive(witness),
                    self.ask,
                    Force::Asserted,
                    origin,
                )
                .map_err(fault)?;
            for &mark in &bridge.marks {
                let body = [
                    self.ground(mark, &bridge.atom, bridge.from)?,
                    Literal::positive(witness),
                ];
                let head = self.ground(mark, &bridge.atom, bridge.to)?;
                self.draft.rule(&[], &body, head).map_err(fault)?;
            }
        }
        Ok(())
    }

    /// States what the bridges into the one reading carried, each as a
    /// claim that names its bridge and its mark.
    fn imports(&mut self, reading: usize, carried: &[(usize, Mark)]) -> Result<(), String> {
        let theory = self.theory;
        for &(bridge, mark) in carried {
            let bridge = theory.bridges.get(bridge).ok_or("no such bridge")?;
            let content = self.ground(mark, &bridge.atom, reading)?;
            let origin = SourceRef::new(&format!("bridge\t{}\t{}", bridge.name, mark.sign()));
            self.draft
                .claim(content, self.ask, Force::Asserted, origin)
                .map_err(fault)?;
        }
        Ok(())
    }

    /// Whether a request of the layout selects claims by their reading.
    const fn selects(layout: Layout) -> bool {
        matches!(layout, Layout::Column | Layout::Encoded)
    }

    /// States the claims, each in the scope of its source, or of its
    /// source and its reading where the layout selects by reading.
    fn claims(&mut self) -> Result<(), String> {
        let theory = self.theory;
        for claim in &theory.claims {
            if matches!(self.layout, Layout::Separate(only) if only != claim.reading) {
                continue;
            }
            let content = self.ground(claim.mark, &claim.atom, claim.reading)?;
            let key = (
                claim.source.clone(),
                Self::selects(self.layout).then_some(claim.reading),
            );
            let scope = if let Some(&scope) = self.scopes.get(&key) {
                scope
            } else {
                let scope = self.draft.scope(&scoped(&key)).map_err(fault)?;
                self.scopes.insert(key, scope);
                scope
            };
            let reading = theory
                .readings
                .get(claim.reading)
                .map(|at| at.name.as_str());
            let origin = SourceRef::new(&format!(
                "claim\t{}\t{}\t{}{}",
                reading.unwrap_or_default(),
                claim.source,
                claim.mark.sign(),
                claim.atom.text()
            ));
            self.draft
                .claim(content, scope, Force::Asserted, origin)
                .map_err(fault)?;
        }
        Ok(())
    }

    /// The queries of a probe: one, or one for each mark when the layout
    /// names the mark in the relation.
    fn queries(&mut self, probe: &Probe) -> Result<Vec<(Option<Mark>, QueryRef)>, String> {
        let goals = match probe {
            Probe::Glut(reading) => {
                vec![(None, self.glut(Place::Reading(*reading)).map_err(fault)?)]
            }
            Probe::Marks(reading, atom) if self.layout == Layout::Encoded => {
                let mut goals = Vec::with_capacity(2);
                for mark in [Mark::Support, Mark::Opposition] {
                    goals.push((Some(mark), self.ground(mark, atom, *reading)?));
                }
                goals
            }
            Probe::Marks(reading, atom) => {
                vec![(None, self.ground(Mark::Support, atom, *reading)?)]
            }
        };
        goals
            .into_iter()
            .map(|(mark, goal)| Ok((mark, self.draft.query(goal.atom).map_err(fault)?)))
            .collect()
    }
}

/// What one question established.
#[derive(Debug, Clone)]
pub(crate) struct Ran {
    /// The checked answer, or none when the attempt stopped.
    pub(crate) information: Option<Information>,
    /// The steps of the attempt.
    pub(crate) steps: u64,
    /// The steps of the attempt by what they paid for.
    pub(crate) charges: Spend,
    /// The entries of the evidence that the attempt delivered.
    pub(crate) entries: u64,
    /// The steps of a resume of the completed attempt under the same
    /// request, where the run asks for it. The resume finds nothing new
    /// to derive, proposes the evidence again and checks it again.
    pub(crate) again: u64,
    /// The source of each claim that a derivation of the answer uses.
    pub(crate) depends: BTreeSet<String>,
}

/// A prepared theory of one layout with the queries of its probes.
#[derive(Debug)]
pub(crate) struct Bench {
    engine: Engine,
    prepared: PreparedTheory,
    queries: BTreeMap<(Probe, Option<Mark>), QueryRef>,
    /// The scopes that hold a claim in this layout: the source, and the
    /// reading where the layout selects by reading.
    sources: Vec<(String, Option<usize>)>,
    /// For each reading, the readings that reach it through the bridges,
    /// itself included.
    reach: Vec<BTreeSet<usize>>,
}

/// For each reading, the readings whose claims a judgment in it can rest
/// on: itself and every origin of a chain of bridges into it.
fn reach(theory: &Theory) -> Vec<BTreeSet<usize>> {
    (0..theory.readings.len())
        .map(|reading| {
            let mut reached = BTreeSet::from([reading]);
            loop {
                let more: Vec<usize> = theory
                    .bridges
                    .iter()
                    .filter(|bridge| {
                        reached.contains(&bridge.to) && !reached.contains(&bridge.from)
                    })
                    .map(|bridge| bridge.from)
                    .collect();
                if more.is_empty() {
                    break reached;
                }
                reached.extend(more);
            }
        })
        .collect()
}

impl Bench {
    /// States and prepares a theory in a layout, with the queries of the
    /// probes that the layout holds. `carried` is read by the separate
    /// layout alone.
    pub(crate) fn new(
        theory: &Theory,
        layout: Layout,
        probes: &BTreeSet<Probe>,
        carried: &[(usize, Mark)],
    ) -> Result<Self, String> {
        let mut builder = Builder::new(theory, layout).map_err(fault)?;
        builder.rules()?;
        if probes.iter().any(|probe| matches!(probe, Probe::Glut(_))) {
            builder.gluts()?;
        }
        match layout {
            Layout::Separate(reading) => builder.imports(reading, carried)?,
            Layout::Merged => {}
            Layout::Column | Layout::Wide | Layout::Encoded | Layout::Partition => {
                builder.bridges()?;
            }
        }
        builder.claims()?;
        let mut queries = BTreeMap::new();
        for probe in probes {
            if matches!(layout, Layout::Separate(only) if only != probe.reading()) {
                continue;
            }
            for (mark, query) in builder.queries(probe)? {
                queries.insert((probe.clone(), mark), query);
            }
        }
        let engine = Engine::new(HostGrant {
            resource: resource(u64::MAX),
            scopes: ScopeGrant::Any,
        });
        let prepared = engine
            .prepare(&builder.draft, &Selection::signed_rules())
            .map_err(|rejection| format!("the engine refuses the layout: {rejection}"))?;
        Ok(Self {
            engine,
            prepared,
            queries,
            sources: builder.scopes.into_keys().collect(),
            reach: reach(theory),
        })
    }

    /// Asks one query of a probe while reading every source but the
    /// withdrawn one, under a step ceiling. Where the layout selects by
    /// reading, it reads the claims of the readings that reach the
    /// reading of the probe.
    pub(crate) fn run(
        &self,
        probe: &Probe,
        mark: Option<Mark>,
        withdrawn: Option<&str>,
        steps: u64,
        split: bool,
    ) -> Result<Ran, String> {
        let question = *self
            .queries
            .get(&(probe.clone(), mark))
            .ok_or("the layout holds no query of the probe")?;
        let reached = self.reach.get(probe.reading());
        let mut scopes: BTreeSet<Box<str>> = self
            .sources
            .iter()
            .filter(|(source, _)| Some(source.as_str()) != withdrawn)
            .filter(|(_, reading)| {
                reading.is_none_or(|reading| reached.is_some_and(|set| set.contains(&reading)))
            })
            .map(|key| scoped(key).into())
            .collect();
        scopes.insert(ASK.into());
        let request = Request {
            question,
            scope: ASK.into(),
            contract: Selection::signed_rules(),
            envelopes: Envelopes {
                resource: resource(steps),
                epistemic: EpistemicEnvelope { scopes },
                value: ValueEnvelope::default(),
            },
        };
        let mut report = self
            .engine
            .investigate(&self.prepared, &request, &Cancellation::new());
        if let Input::Invalid(rejection) = &report.input {
            return Err(format!("the request was refused: {rejection}"));
        }
        let mut again = 0;
        if split && matches!(report.evaluation, Evaluation::Completed) {
            let held = report.continuation.take().ok_or("no continuation")?;
            let resumed = self
                .engine
                .resume(&self.prepared, &request, held, &Cancellation::new());
            let attempt = resumed.attempt.ok_or("the resume made no attempt")?;
            if resumed.information != report.information {
                return Err("a resume of a completed attempt changes its answer".to_owned());
            }
            again = attempt.work.steps.saturating_sub(attempt.carried.steps);
        }
        let attempt = report.attempt.ok_or("no attempt ran")?;
        let stopped = match report.evaluation {
            Evaluation::Completed => false,
            Evaluation::Stopped(_) => true,
            other => return Err(format!("the attempt ended as {other:?}")),
        };
        let (proof, counterproof) = (report.proof.as_ref(), report.counterproof.as_ref());
        let delivered = [proof, counterproof, report.countermodel.as_ref()];
        let entries = delivered.into_iter().flatten().map(Evidence::entries).sum();
        let model = report.countermodel.is_some();
        let checked = match report.information {
            Information::Supported => proof.is_some() && model,
            Information::Opposed => counterproof.is_some() && model,
            Information::Both => proof.is_some() && counterproof.is_some(),
            Information::Neither => model,
            Information::Undetermined => stopped,
            Information::NotEvaluated => false,
        };
        if !checked {
            return Err(format!(
                "{:?} without its evidence or its stop",
                report.information
            ));
        }
        let mut depends = BTreeSet::new();
        for evidence in [proof, counterproof].into_iter().flatten() {
            self.sources_of(evidence, &mut depends)?;
        }
        Ok(Ran {
            information: (!stopped).then_some(report.information),
            steps: attempt.work.steps,
            charges: charges(&attempt)?,
            entries,
            again,
            depends,
        })
    }

    /// Adds the source of each claim that a derivation uses.
    fn sources_of(
        &self,
        evidence: &Evidence,
        depends: &mut BTreeSet<String>,
    ) -> Result<(), String> {
        let Body::Derivation(derivation) = &evidence.body else {
            return Err("a proof that is no derivation".to_owned());
        };
        for step in &derivation.steps {
            if let Step::Claim(position) = step {
                let claim = usize::try_from(*position)
                    .ok()
                    .and_then(|position| self.prepared.claims().get(position))
                    .ok_or("a derivation names no claim of the theory")?;
                depends.insert(claim.source.as_str().to_owned());
            }
        }
        Ok(())
    }
}

/// The steps of an attempt that starts from nothing, by what they paid
/// for. Only an investigation pays for admission, output and a stop, so the
/// five other charges are all of its steps.
fn charges(attempt: &Attempt) -> Result<Spend, String> {
    let (spend, steps) = (attempt.spend, attempt.work.steps);
    if spend.total() == steps && spend.work().steps == steps {
        Ok(spend)
    } else {
        Err("the charges of an attempt are not its steps".to_owned())
    }
}

/// The ceilings with this step ceiling. No input reaches the others.
const fn resource(steps: u64) -> ResourceEnvelope {
    ResourceEnvelope {
        source_units: u64::MAX,
        expanded_occurrences: u64::MAX,
        steps,
    }
}
