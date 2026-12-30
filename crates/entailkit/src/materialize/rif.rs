// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The materialization of a graph under the RIF regime.

use entailkit_contract::ResourceEnvelope;
use entailkit_core::Digest;
use entailkit_datalog::Halt;
use entailkit_entailment::{Program, Results, RifRules, Tally, Triple, Triples, Unread};
use entailkit_evidence::{
    Completeness, Evaluation, Information, Meter, Mismatch, Preservation, Work,
};
use entailkit_ir::PreparedTheory;
use entailkit_session::Cancellation;

use super::{Certificate, End, Grounds, Kept, Lawful, Ran, Run, Unfinished, account, coverage};
use crate::engine::{Engine, STRATEGY};
use crate::partial::{PartialFacts, StratumStatus};
use crate::report::Input;

/// What a materialization under the rules of a caller did.
///
/// The fields `input`, `evaluation`, `completeness`, `preservation` and
/// `information` are the five independent fields of a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RifReport {
    /// Whether the graph and the ceilings were admitted.
    pub input: Input,
    /// How the run ended.
    pub evaluation: Evaluation,
    /// Whether the output is every triple of [`RifRules::FRAGMENT`], besides
    /// the conclusions that `tally` counts as withheld. It is complete only
    /// when the checker accepted the closure and the output was delivered.
    pub completeness: Completeness,
    /// How the closure of the evaluated theory transfers to the graph.
    pub preservation: Preservation,
    /// Always [`Information::NotEvaluated`]: a materialization is asked no
    /// question. The absence of a triple decides no negation.
    pub information: Information,
    /// The identity of the rule contract, which is [`RifRules::identity`].
    pub rules: Digest,
    /// Where the triples of the output come from, with the count of each
    /// rule by its position. It is present exactly when the output is. The
    /// regime has no axiom and creates no blank node, so those counts are
    /// zero.
    pub tally: Option<Tally<u32>>,
    /// What remains of a run that stopped.
    pub unfinished: Option<Unfinished>,
    /// The content identity of the closure that the certificate holds, when
    /// the output is present.
    pub closure: Option<Digest>,
    /// The identities and the work of the run, or `None` when none ran.
    pub run: Option<Run>,
}

/// The result of a materialization under the rules of a caller.
#[derive(Debug)]
pub struct RifMaterialized<'g, 'a> {
    /// The triples of the closure, the graph included, as
    /// [`Materialized::triples`](crate::Materialized::triples) lists them.
    /// It is `None` for a run that did not end with a checked closure.
    pub triples: Option<Triples<'a>>,
    /// The evidence of the closure, when `triples` is present.
    /// [`Engine::verify_closure`] checks it again.
    pub certificate: Option<Certificate>,
    /// What the run did.
    pub report: RifReport,
    /// What a later run continues from. It is present when the run stopped,
    /// and when a resumed run was refused, which returns the continuation it
    /// was given.
    pub continuation: Option<RifContinuation<'g, 'a>>,
}

impl RifMaterialized<'_, '_> {
    /// The coverage of the output stratum, or `None` when the run was
    /// refused or failed.
    #[must_use]
    pub fn stratum_status(&self) -> Option<StratumStatus> {
        coverage(self.certificate.as_ref(), self.partial())
    }

    /// The facts of a stopped run, as
    /// [`Materialized::partial`](crate::Materialized::partial) gives them.
    #[must_use]
    pub fn partial(&self) -> Option<PartialFacts<'_>> {
        let RifContinuation { kept, .. } = self.continuation.as_ref()?;
        let RifReport {
            evaluation,
            run,
            rules,
            ..
        } = &self.report;
        kept.partial(evaluation, run.as_ref(), *rules)
    }
}

/// What a later run under the rules of a caller continues from.
///
/// It holds the graph and the rules of the first run, so
/// [`Engine::resume_rif`] takes neither. It is a value of one process and
/// has no stored form. Holding one proves nothing: a resumed run checks its
/// whole result.
#[derive(Debug)]
pub struct RifContinuation<'g, 'a> {
    rules: RifRules<'a>,
    kept: Kept<'g, 'a>,
}

impl<'a> RifContinuation<'_, 'a> {
    /// The RDF term of a constant from the partial record, or `None` before
    /// admission and for a term with no RDF spelling.
    ///
    /// # Errors
    ///
    /// Returns a term store error for a handle outside the admitted theory.
    pub fn rdf_term(
        &self,
        term: crate::TermId,
    ) -> Result<Option<crate::entailment::Term<'a>>, crate::TermError> {
        self.kept.rdf_term(term)
    }

    /// The admitted theory of the partial facts, or `None` before admission.
    #[must_use]
    pub fn theory(&self) -> Option<&PreparedTheory> {
        self.kept.theory()
    }

    /// The rules of every run.
    #[must_use]
    pub const fn rules(&self) -> &RifRules<'a> {
        &self.rules
    }

    /// The steps the runs so far took. A resumed run starts its account from
    /// it.
    #[must_use]
    pub const fn work(&self) -> Work {
        self.kept.carried.work
    }
}

impl<'a> Lawful<'a> for RifRules<'a> {
    type Rule = u32;

    fn program(&self, graph: &[Triple<'a>], meter: &mut dyn Meter) -> Result<Program<'a>, Unread> {
        Program::of_rules(*self, graph, meter)
    }

    fn results(
        program: &Program<'a>,
        theory: &PreparedTheory,
        grounds: &Grounds,
        meter: &mut dyn Meter,
    ) -> Result<Results<'a, u32>, Halt> {
        match grounds {
            Grounds::Closure(closure) => program.ruled(theory, closure, meter),
            // No rule of the regime creates a node.
            Grounds::Chase(_) => Err(Halt::Failed(Mismatch::Foreign)),
        }
    }
}

impl Engine {
    /// Returns the RDF projection of the checked closure of a graph under
    /// the rules of a caller.
    ///
    /// Each triple of the graph is a frame. The graph and the rules are
    /// admitted as one theory, the evaluator derives its least model, and
    /// the checker accepts the result only when no triple is missing and a
    /// step concludes every triple. No rule or axiom of another regime runs.
    /// A conclusion that RDF syntax cannot state, such as a frame whose
    /// object is a literal, takes part in the closure and is withheld from
    /// the output and counted.
    ///
    /// The ceilings, the stops and the refusals are those of
    /// [`Engine::materialize`]. A stopped run returns a continuation for
    /// [`Engine::resume_rif`].
    #[must_use]
    pub fn materialize_rif<'g, 'a>(
        &self,
        graph: &'g [Triple<'a>],
        rules: &RifRules<'a>,
        resource: &ResourceEnvelope,
        cancellation: &Cancellation,
    ) -> RifMaterialized<'g, 'a> {
        let ran = self.start(rules, resource, graph, cancellation);
        conclude(rules, resource, ran)
    }

    /// Continues a stopped materialization under the rules of a caller.
    ///
    /// The output, the counts, the snapshot and the closure identity are
    /// those of a run that was never interrupted. The steps that the
    /// continuation records count toward the step ceiling. Ceilings above
    /// the host grant or below the size of the admitted theory give an
    /// invalid report that returns the continuation unchanged.
    #[must_use]
    pub fn resume_rif<'g, 'a>(
        &self,
        resource: &ResourceEnvelope,
        continuation: RifContinuation<'g, 'a>,
        cancellation: &Cancellation,
    ) -> RifMaterialized<'g, 'a> {
        let RifContinuation { rules, kept } = continuation;
        let graph = kept.graph;
        let (ran, kept) = self.resume_run(&rules, resource, graph, kept, None, cancellation);
        let mut done = conclude(&rules, resource, ran);
        if let Some(kept) = kept {
            done.continuation = Some(RifContinuation { rules, kept });
        }
        done
    }
}

/// The result of a run under the rules of a caller.
fn conclude<'g, 'a>(
    rules: &RifRules<'a>,
    resource: &ResourceEnvelope,
    ran: Ran<'g, 'a, u32>,
) -> RifMaterialized<'g, 'a> {
    let Ran {
        read,
        end,
        begun,
        meter,
    } = ran;
    let mut report = RifReport {
        input: Input::Valid,
        evaluation: Evaluation::Completed,
        completeness: Completeness::Unknown,
        preservation: Preservation::Exact,
        information: Information::NotEvaluated,
        rules: rules.identity(),
        tally: None,
        unfinished: None,
        closure: None,
        run: account(resource, STRATEGY, &read, &meter),
    };
    let (mut triples, mut certificate, mut continuation) = (None, None, None);
    match end {
        Ok(done) => {
            report.completeness = Completeness::Complete {
                fragment: RifRules::FRAGMENT,
            };
            report.tally = Some(done.results.tally);
            report.closure = Some(done.identity);
            triples = Some(done.results.triples);
            let grounds = done.grounds;
            certificate = begun.map(|begun| Certificate {
                theory: begun.theory,
                grounds,
                clash: None,
            });
        }
        Err(End::Rejected(rejection)) => {
            report.input = Input::Invalid(rejection);
            report.evaluation = Evaluation::Inapplicable;
            report.preservation = Preservation::Inapplicable;
            report.run = None;
        }
        Err(End::Halted(Halt::Stopped(stop))) => {
            report.evaluation = Evaluation::Stopped(stop);
            report.completeness = Completeness::Incomplete;
            let charge = meter.charge;
            report.unfinished = Some(Unfinished { stop, charge });
            continuation = Some(RifContinuation {
                rules: *rules,
                kept: Kept::of(read.graph, begun, &meter),
            });
        }
        Err(End::Halted(Halt::Unsupported(part))) => {
            report.evaluation = Evaluation::Unsupported(part);
            report.preservation = Preservation::Inapplicable;
        }
        Err(End::Halted(Halt::Failed(mismatch))) => {
            report.evaluation = Evaluation::Failed(mismatch);
        }
    }
    RifMaterialized {
        triples,
        certificate,
        report,
        continuation,
    }
}
