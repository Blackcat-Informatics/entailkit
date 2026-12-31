// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Both validators over the validation and the structure tests of shexTest.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use entailkit_core::Digest;
use entailkit_shex as ek;
use purrdf_rdf::{DatasetView, GraphMatch, RdfDataset, TermId, TermValue, parse_dataset};
use purrdf_shex as donor;

use crate::convert::{self, Engine};
use crate::unbounded;

const ROOT: &str = "https://raw.githubusercontent.com/shexSpec/shexTest/master/";
const MF: &str = "http://www.w3.org/2001/sw/DataAccess/tests/test-manifest#";
const SHT: &str = "http://www.w3.org/ns/shacl/test-suite#";
const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";

type Made<T> = Result<T, String>;

/// Reads the documents of the corpus by their published names.
struct Corpus<'a>(&'a Path);

impl Corpus<'_> {
    fn path(&self, url: &str) -> Made<PathBuf> {
        let rest = url.strip_prefix(ROOT);
        Ok(self
            .0
            .join(rest.ok_or_else(|| format!("{url} is outside the corpus"))?))
    }

    fn text(&self, url: &str) -> Made<String> {
        fs::read_to_string(self.path(url)?).map_err(|error| format!("{url}: {error}"))
    }

    fn data(&self, url: &str, base: &str) -> Made<Arc<RdfDataset>> {
        let text = self.text(url)?;
        parse_dataset(text.as_bytes(), "text/turtle", Some(base)).map_err(|e| format!("{url}: {e}"))
    }

    /// A schema by its name, which for an import has no extension.
    fn schema(&self, url: &str) -> Result<donor::Schema, donor::ShexError> {
        let missing = || donor::ShexError::shexj(format!("no schema document for {url}"));
        let path = self.path(url).map_err(|_| missing())?;
        let paths = if path.extension().is_some() {
            vec![path]
        } else {
            vec![path.with_extension("shex"), path.with_extension("json")]
        };
        for path in paths {
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            return if path
                .extension()
                .is_some_and(|extension| extension == "json")
            {
                donor::parse_shexj(&text, Some(url))
            } else {
                donor::parse_shexc(&text, Some(url))
            };
        }
        Err(missing())
    }
}

/// Supplies imports from the corpus and externals from one schema.
struct Names<'a> {
    corpus: &'a Corpus<'a>,
    externals: Option<&'a donor::Schema>,
}

impl ek::Resolver for Names<'_> {
    fn identity(&self) -> Digest {
        Digest::of(b"shexTest")
    }

    fn import(&self, name: &str) -> Option<ek::Schema> {
        let schema = self.corpus.schema(name).ok()?;
        convert::schema(&schema, &[]).ok()
    }

    fn external(&self, _: &str) -> Option<ek::Schema> {
        convert::schema(self.externals?, &[]).ok()
    }
}

/// The `Test` extension of the corpus, as the donor reads it.
struct Test(donor::SemActRegistry<'static>);

impl ek::Actions for Test {
    fn run(&mut self, action: &ek::Action, _: &ek::Occasion<'_>) -> Result<bool, ek::Interrupted> {
        let action = donor::SemAct {
            name: action.name.to_string(),
            code: action.code.as_deref().map(str::to_owned),
        };
        Ok(self.0.dispatch(&action, &donor::SemActContext::default()))
    }
}

struct Manifest(Arc<RdfDataset>);

impl Manifest {
    fn object(&self, subject: TermId, predicate: &str) -> Option<TermId> {
        let predicate = self
            .0
            .as_ref()
            .term_id_by_value(&TermValue::iri(predicate))?;
        let mut quads =
            self.0
                .quads_for_pattern(Some(subject), Some(predicate), None, GraphMatch::Any);
        quads.next().map(|quad| quad.o)
    }

    fn value(&self, subject: TermId, predicate: &str) -> Option<TermValue> {
        self.0.term_value(self.object(subject, predicate)?).ok()
    }

    fn text(&self, subject: TermId, predicate: &str) -> Option<String> {
        match self.value(subject, predicate)? {
            TermValue::Iri(text)
            | TermValue::Literal {
                lexical_form: text, ..
            } => Some(text),
            TermValue::Blank { label, .. } => Some(format!("_:{label}")),
            TermValue::Triple { .. } => None,
        }
    }

    fn entries(&self) -> Vec<TermId> {
        let first = format!("{RDF}first");
        let rest = format!("{RDF}rest");
        let entries = self
            .0
            .as_ref()
            .term_id_by_value(&TermValue::iri(format!("{MF}entries")));
        let mut lists = self
            .0
            .quads_for_pattern(None, entries, None, GraphMatch::Any);
        let mut at = lists.next().map(|quad| quad.o);
        let mut found = Vec::new();
        while let Some(entry) = at.and_then(|at| self.object(at, &first)) {
            found.push(entry);
            at = at.and_then(|at| self.object(at, &rest));
        }
        found
    }
}

/// The nodes and shapes of an entry with the result that the corpus states.
type Asked = Vec<(TermValue, donor::ShapeSelector, bool)>;

fn asked(corpus: &Corpus<'_>, manifest: &Manifest, entry: TermId, action: TermId) -> Made<Asked> {
    let positive =
        manifest.text(entry, &format!("{RDF}type")) == Some(format!("{SHT}ValidationTest"));
    let Some(map) = manifest.text(action, &format!("{SHT}map")) else {
        let focus = manifest.value(action, &format!("{SHT}focus"));
        let shape = manifest.text(action, &format!("{SHT}shape"));
        let shape = shape.map_or(donor::ShapeSelector::Start, donor::ShapeSelector::Label);
        return Ok(vec![(focus.ok_or("no focus")?, shape, positive)]);
    };
    let results = manifest
        .text(entry, &format!("{MF}result"))
        .ok_or("no result")?;
    let read = |url: &str| {
        let text = corpus.text(url)?;
        purrdf_lex::json::read(&text).map_err(|error| format!("{url}: {error}"))
    };
    let (map, results) = (read(&map)?, read(&results)?);
    let mut asked = Vec::new();
    for pair in map.as_array().ok_or("a map that is no list")? {
        let name = pair["node"].as_str().ok_or("no node")?;
        let shape = pair["shape"].as_str().ok_or("no shape")?;
        let node = name
            .strip_prefix("_:")
            .map_or_else(|| TermValue::iri(name), TermValue::blank);
        let rows = results[name].as_array().ok_or("no result for a node")?;
        let row = rows.iter().find(|row| row["shape"].as_str() == Some(shape));
        let expected = row.and_then(|row| row["result"].as_bool());
        let shape = donor::ShapeSelector::Label(shape.to_owned());
        asked.push((node, shape, expected.ok_or("no result for a shape")?));
    }
    Ok(asked)
}

/// The verdicts of the donor and of `EntailKit` for one entry.
fn verdicts(
    corpus: &Corpus<'_>,
    manifest: &Manifest,
    action: TermId,
    asked: &Asked,
) -> Made<(Vec<bool>, Vec<bool>)> {
    let named = |name: &str| manifest.text(action, &format!("{SHT}{name}"));
    let parse = |url: &str| corpus.schema(url).map_err(|error| error.to_string());
    let root = parse(&named("schema").ok_or("no schema")?)?;
    let url = named("data").ok_or("no data")?;
    let data = corpus.data(&url, &url)?;
    let externals = named("shapeExterns").map(|url| parse(&url)).transpose()?;
    let actions = match named("semActs") {
        Some(url) => parse(&url)?.start_acts,
        None => Vec::new(),
    };

    let whole = donor::resolve_imports(root.clone(), &|url| corpus.schema(url));
    let whole = whole.map_err(|error| error.to_string())?;
    let resolver = |label: &str| {
        let shapes = &externals.as_ref()?.shapes;
        let shape = shapes.iter().find(|shape| shape.id == label)?;
        Some(shape.expr.clone())
    };
    let options = donor::ValidationOptions::default()
        .with_external_resolver(&resolver)
        .with_sem_acts(donor::SemActRegistry::with_test())
        .with_extern_start_acts(&actions);
    let map: Vec<_> = asked
        .iter()
        .map(|(node, shape, _)| (node.clone(), shape.clone()))
        .collect();
    let theirs = donor::validate_with(&whole, &data, &map, &options).map_err(|e| e.to_string())?;
    let conformant =
        |entry: &donor::ResultEntry| entry.status == donor::ConformanceStatus::Conformant;
    let theirs = theirs.entries.iter().map(conformant).collect();

    let schema = convert::schema(&root, &actions)?;
    let names = Names {
        corpus,
        externals: externals.as_ref(),
    };
    let request = ek::Request {
        resolver: &names,
        patterns: Some(&Engine),
        ..ek::Request::default()
    };
    let plan = request
        .admit(&schema, &mut unbounded())
        .map_err(|refusal| format!("{refusal:?}"))?;
    let rows = convert::rows(&data);
    let graph = ek::Graph::read(&convert::triples(&rows)?, &mut unbounded())
        .map_err(|stop| format!("{stop:?}"))?;
    let mut map = Vec::new();
    for (node, shape, _) in asked {
        let shape = match shape {
            donor::ShapeSelector::Start => ek::Selector::Start,
            donor::ShapeSelector::Label(label) => ek::Selector::Shape(label),
        };
        map.push((convert::term(node)?, shape));
    }
    let mut test = Test(donor::SemActRegistry::with_test());
    let report = plan.validate(&graph, &map, &mut test, &mut unbounded());
    let report = report.map_err(|fault| format!("{fault:?}"))?;
    Ok((
        theirs,
        report
            .findings()
            .iter()
            .map(ek::Finding::conforms)
            .collect(),
    ))
}

/// Runs the validation tests and the structure tests, and returns the lines
/// of the report.
pub(crate) fn run(path: &Path) -> Made<String> {
    let corpus = Corpus(path);
    let base = format!("{ROOT}validation/manifest");
    let manifest = Manifest(corpus.data(&format!("{base}.ttl"), &base)?);
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut lines = String::new();
    for entry in manifest.entries() {
        let action = manifest
            .object(entry, &format!("{MF}action"))
            .ok_or("no action")?;
        let name = manifest
            .text(entry, &format!("{MF}name"))
            .unwrap_or_default();
        let asked = asked(&corpus, &manifest, entry, action)?;
        let expected: Vec<bool> = asked.iter().map(|&(_, _, expected)| expected).collect();
        *counts.entry("entries").or_default() += 1;
        *counts.entry("verdicts").or_default() += expected.len();
        match verdicts(&corpus, &manifest, action, &asked) {
            Ok((theirs, ours)) if theirs == expected && ours == expected => {
                *counts.entry("both as stated").or_default() += 1;
            }
            other => {
                *counts.entry("other").or_default() += 1;
                let _ = writeln!(lines, "{name}\tstated {expected:?}\t{other:?}");
            }
        }
    }
    let files = fs::read_dir(path.join("negativeStructure")).map_err(|error| error.to_string())?;
    for file in files {
        let path = file.map_err(|error| error.to_string())?.path();
        if path.extension().is_none_or(|extension| extension != "shex") {
            continue;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let schema = corpus.schema(&format!("{ROOT}negativeStructure/{name}"));
        let schema = convert::schema(&schema.map_err(|error| error.to_string())?, &[])?;
        *counts.entry("structure tests").or_default() += 1;
        match ek::Request::default().admit(&schema, &mut unbounded()) {
            Err(ek::Refusal::Structure(_)) => *counts.entry("refused as stated").or_default() += 1,
            other => {
                let _ = writeln!(lines, "{name}\tstated a refusal\t{:?}", other.err());
            }
        }
    }
    for (name, count) in counts {
        let _ = writeln!(lines, "{name}\t{count}");
    }
    Ok(lines)
}
