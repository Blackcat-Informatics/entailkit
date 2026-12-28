# Comparators and data

A comparison is admitted when its opponent can be run, its result can be
published and its answer can be checked. This chapter records what each
opponent and data set named by the [experiments](experiments.md) and the
[catalogue tests](logic-families.md) allows. The terms, releases and
fragments come from each project's own pages. Nothing here was built or
run. The figures of one item are counted from published files, and the
item says so. The [source register](sources.json) holds the pages read in its
survey `comparators-and-data`.

## Rules

- A comparator enters a registered comparison only when its terms permit
  publishing the result. Where publication needs approval, hold the
  approval in writing first.
- Where a project grants no licence, its files are not copied or changed.
  An arm may implement the published method here and is named for the
  method.
- Material under a copyleft or restricted licence is fetched for
  certification and never committed to this repository.
- Report a comparator's raw output and its independently verified yield
  separately. An answer with no checkable evidence is never counted as
  settled. The same rule binds this engine.
- Pin the release or commit, every flag and each translation loss. Record
  a comparison that cannot be matched as missing, with its reason.

## Systems

| System | Terms | Release | Fragment that matters here | Evidence it emits |
|---|---|---|---|---|
| [PurRDF](https://github.com/Blackcat-Informatics/purrdf) | MIT, Apache-2.0 or MulanPSL-2.0 | rust-v5.1.3 | The entailment regimes this engine takes over, with RDF 1.2 triple terms | A run certificate with each entailment answer, and a warrant that its own verifier decides again. Its conformance record states test agreement by regime |
| [RDFox](https://www.oxfordsemantic.tech/rdfox) | Commercial. The [evaluation agreement](https://www.oxfordsemantic.tech/rdfox-evaluation-license) forbids disclosing any benchmark result, named or anonymous, without approval sought 30 days ahead | 7.7a | Datalog with negation and aggregation, equality, incremental materialization and a partial translation of OWL 2 into rules | Proof trees. No independent checker found |
| [Nemo](https://github.com/knowsys/nemo) | Apache-2.0 or MIT | 0.10.1 | Datalog with stratified negation and existential rules. Entailment regimes are written as rules | Derivation traces. A [Lean checker](https://github.com/knowsys/CertifyingDatalog) exists and its fit to these traces is unconfirmed |
| [Soufflé](https://souffle-lang.github.io/) | UPL-1.0 | 2.5 | Stratified Datalog evaluated in batch | Proof trees. No checker |
| [Leo-III](https://github.com/leoprover/Leo-III) | BSD-3-Clause | 1.7.18 | Classical higher-order logic and modal logics by embedding | Refutations in the TPTP format. No kernel check |
| [Zipperposition](https://github.com/sneeuwballen/zipperposition) | BSD-2-Clause | 2.1 | First-order and higher-order superposition | Derivations in the TPTP format. A later build entered in the [2026 prover competition](https://tptp.org/CASC/J13/WWWFiles/DivisionSummary1.html) solved 347 of 400 higher-order problems and returned no accepted proof |
| [Vampire](https://github.com/vprover/vampire) | Modified BSD-3-Clause | 5.1.2 | First-order logic with theories, and higher-order logic | Proofs with obligations for other provers to recheck. Coverage of higher-order steps is unconfirmed |
| [Isabelle/HOL](https://isabelle.in.tum.de/) | BSD-style core | 2026 | Simple type theory with interactive proof and automation | A proof kernel. A finite countermodel is not a kernel theorem |
| [LogiKEy](https://github.com/cbenzmueller/LogiKEy) | No licence | No release | Embeddings of modal, deontic and other logics in HOL. It is a set of theories and a method, and no solver | Those of the Isabelle session |
| [clingo](https://potassco.org/clingo/) | MIT | 5.8.3 | Stable models with brave and cautious reasoning | Models. No certificate found for an unsatisfiable program or a cautious consequence |
| [EFP](https://github.com/FrancescoFabiano/EFP) | No licence | No release. Marked as no longer maintained | Epistemic planning. Its guide states that lies have no precise semantics yet | Plans only |
| [ProbLog](https://github.com/ML-KULeuven/problog) | Apache-2.0 | 2.3.0 | Programs with a two-valued well-founded model | None |
| [Ganak](https://github.com/meelgroup/ganak) | MIT | 2.11.0 | Counting over clauses, weighted and projected. The default mode is probabilistic, so pin the exact mode | No proof of the count |
| [D4](https://github.com/crillab/d4) | LGPL-3.0 | No release | Counting and compilation over clauses | A decision graph, with an optional clausal proof. The [certified compilation paper](https://arxiv.org/abs/2501.12906) reports that the checking of that certificate can accept a wrong compilation |
| [Certified compilation toolchain](https://github.com/rebryant/cpog) | MIT | 1.2.0 | A separate generator turns the D4 graph into a proof of equivalence | A proof that a formally verified checker accepts. The published times for the whole toolchain use a prototype checker, and the verified checker is timed separately |
| [Popper](https://github.com/logic-and-learning-lab/Popper) | MIT | 5.0.1 | Logic programs learned from positive and negative examples | None. A hypothesis can be tested again on the examples. The release documents a mode for noisy examples |
| [ILASP](https://www.ilasp.com/) | Proprietary. Free for research and education only | 4.4.1 | Answer-set programs learned from examples | None |
| [SWI-Prolog](https://www.swi-prolog.org) | Simplified BSD | 11.0.4 | Tabled resolution with well-founded negation, variant and subsumptive tables and answer subsumption. Incremental tabling marks a table invalid after a change and evaluates it again from the start on demand. A shared table has no well-founded negation | None found |
| [XSB](https://xsb.sourceforge.net) | GNU Library General Public License 2 | 5.1 | Tabled resolution, with well-founded negation under variant tabling. Incremental tabling excludes call subsumption, answer subsumption and the multi-threaded engine | A justification package that its manual does not recommend for general use |
| [Maude linear logic prover](https://github.com/carlosolarte/Linear-Logic-Prover-in-Maude) | No licence | No release | Focused propositional intuitionistic and classical linear logic | Proof terms. No checker |

Apart from PurRDF, no page read for these systems documents RDF 1.2
triple terms. No page read for any of them documents a four-valued or
paraconsistent consequence relation, or a fourth-order fragment. That is
a limit of the pages read and proves no absence.

## Problem sets and data

| Set | Terms | Pin | Limit |
|---|---|---|---|
| [TPTP](https://tptp.tptp.org/) | Verbatim redistribution with attribution. A changed problem needs permission | 10.0.1 | Publish a translated problem only with permission. No fourth-order category |
| [Argumentation competition](https://argumentationcompetition.org/) | Terms differ by solver and are unconfirmed | The 2025 edition | Abstract and assumption-based frameworks only. No revision and no defaults |
| [LLTP](https://github.com/meta-logic/lltp) | GPL-3.0 | A commit | Intuitionistic and classical linear sequents. Its recorded statuses come from the Maude prover above |
| [Diplomacy corpus](https://github.com/DenisPeskov/2020_acl_diplomacy) | CC BY 4.0 | A commit | Labels for a sender's report and a receiver's perception. No formal obligations |
| [Wikidata structured data](https://www.wikidata.org/wiki/Wikidata:Licensing) | CC0 | A dump date and digest | Statements are reified in its own model and not as RDF 1.2 triple terms |
| [LongMemEval](https://github.com/xiaowu0162/LongMemEval) | MIT | A data revision | A language model judges the answers |
| [LoCoMo](https://github.com/snap-research/locomo) | CC BY-NC 4.0 | A commit | Commercial use is forbidden. The public file holds ten conversations |
| [ConflictBank](https://github.com/zhaochen0110/conflictbank) | Stated as CC BY-SA 4.0 in the README, with no licence file | None | Stays out until its terms are settled |

## Comparisons that cannot be matched as written

1. **Plain entailment.** RDFox is a missing comparison, because its
   terms forbid publishing a result without approval. The comparison runs
   PurRDF and Nemo on the regimes both support. A gain over those two is
   no gain over RDFox, which offers parallel and incremental
   materialization that neither result measures. PurRDF reads RDF 1.2
   triple terms, and no page read for Nemo or RDFox documents them, so
   record that capability per system.
2. **Combined task against LogiKEy.** Its theories carry no licence and
   hold no encoding of abduction, source preimages or test choice. The
   arm is a shallow embedding in Isabelle/HOL written here from the
   published method, with no file of theirs copied or translated. Before
   the arm is frozen it reproduces at least one result the LogiKEy paper
   publishes, it uses the automation an experienced Isabelle user would
   enable, and a person who did not write it reviews it.
3. **Forward lying actions.** EFP is a missing comparison. It carries no
   licence and states that its lies lack a precise semantics. Use the
   semantics of the [lying paper](https://arxiv.org/abs/1108.2115) as the
   reference. That replacement tests the predicted beliefs after one
   announcement. It does not test a planner searching over sequences of
   such actions, which EFP would have.
4. **Fourth order under full domains.** No problem set has a fourth-order
   category, and a prover's proof is sound for Henkin models. Decide
   full-domain cases by finite enumeration.
5. **Revision and argumentation.** The competition covers neither
   revision nor defaults, and clingo certifies no cautious answer. Each
   arm needs its own encoding and its own check.
6. **Rules after withdrawal.** Soufflé evaluates in batch and neither it
   nor Nemo has ordered Prolog effects. Compare those two on rebuild and
   keep ordered effects for tabled resolution.
7. **Probability.** ProbLog, Ganak and D4 take different inputs, and none
   computes bounds over several measures. Compare each on its own input
   and compute extrema over readings here.
8. **Induction.** ILASP is a missing comparison, because its terms allow
   research and education only. Popper replaces it on definite programs.
   That replacement does not test learning of choice rules, constraints
   or preferences over answer sets, which ILASP would have. Neither
   system documents a class for a disputed example, so the encoding of a
   dispute is part of the experiment.
9. **Structural proof.** No named set covers affine, relevant or ordered
   logic, and the Maude prover returns no proof net.
10. **Agent memory.** The three sets score reference answers. None scores
    a judgment about disagreement.
11. **Tabled resolution.** SWI-Prolog and XSB are the candidates. Neither
    was run, and the registered protocol pins one only when a run is
    possible. Neither emits a proof that an independent
    checker accepts, so each answer is raw output until one check, timed
    apart, is applied to the answers of every opponent. SWI-Prolog
    evaluates an invalid table again from the start, so the comparison
    measures its rebuild of that table and no maintained withdrawal. Its
    shared tables have no well-founded negation, and the incremental
    tabling of XSB excludes subsumption, so a case with negation runs on
    private variant tables in both.
12. **Published detector.** No published detector for the Diplomacy
    corpus can be run as published. The search behind that statement
    covered the corpus paper and seven later works and was not
    exhaustive. None of them releases predictions on the corpus's own
    test split, and no trained model could be fetched. The model of the
    later detector below sits behind a sign-in page. The
    [corpus paper](https://aclanthology.org/2020.acl-main.353/) releases
    code, settings and data, and no trained model and no predictions. Its
    best model on the sender's label, a context LSTM with power features,
    reports a macro F1 of 57.2 and a lie F1 of 27.0 there, and 53.3 and
    13.0 on the receiver's. Its bag of words model with power features reports
    54.9 and 20.2, and 51.6 and 13.9. Each figure is reached only by
    training again, with libraries the repository does not pin. A
    [later detector](https://aclanthology.org/2025.findings-acl.1287/)
    reports a precision of 0.950, a recall of 0.238 and an F1 of 0.380
    on a sample of 1,000 messages, and states that it mispredicts once. Its
    [released prediction file](https://github.com/ALLAN-DIP/diplomacy_cicero/blob/ac4a9e517010a8a322dfa31802c85d1e4b8eb5d4/fairdiplomacy_external/friction/results/peskov_test_1K_messages_prediction.json)
    holds four lists: 19 true positives, 4 false positives, 61 false
    negatives and 916 true negatives. Counting the members of each list
    gives a precision of 19 in 23, or 0.826, a recall of 19 in 80, or
    0.238, and an F1 of 38 in 103, or 0.369. The reported precision and
    F1 fit one false positive, and the file holds four. By exact match of
    message text, 745 of the 1,000 messages stand in the training file of
    the corpus, 88 in its validation file and 167 in its test file, read
    at commit `c28c0870a639f6f388c87d4f8eaf685e64bfb1a6`. The file was
    read at the commit in its link and has the SHA-256 digest
    `c029f6107cb04d367a473b2a3aeb889e45565a3a11c1422e02a3f1d5fb26f272`.
    No detector was run. A published score for this corpus is context
    for a result and no opponent of it.
13. **Unnamed opponents.** For the finite inspection problem in
    [reverse search](experiments.md#four-operations-on-the-same-cases),
    use clingo 5.8.3 as the independent constraint solver. Write its
    choice rules and integrity constraints directly from the finite
    problem. Each model proposes one source. Check every source and
    exclusion independently, including complete coverage when no model
    exists. The solver supplies no certificate for unsatisfiability.
    This comparison applies only to the finite inspection problem.
    Other experiments that require a separate constraint solver still
    lack one. The catalogue also names no separate tools for the combined
    task, no solver for the live guidance arm and no argumentation solver. Each
    is a missing comparison until a system is named and its terms,
    release and evidence are recorded here.

[Experiments across logics](experiments.md) · [Admitting experimental techniques](experimental-admission.md)
