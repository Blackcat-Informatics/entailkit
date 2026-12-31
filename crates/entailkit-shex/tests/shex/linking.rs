// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Imports and external declarations, and the resolver that supplies them.

use entailkit_core::Digest;
use entailkit_rdf::Term;
use entailkit_shex::{
    Action, Actions, Interrupted, Occasion, Plan, Refusal, Request, Resolver, Schema, ShapeExpr,
};

use super::support::{action, among, arc, bounded, check, graph, shape};

/// Supplies schemas by name, and external definitions by label.
#[derive(Default)]
struct Library {
    imports: Vec<(&'static str, Schema)>,
    externals: Vec<(&'static str, Schema)>,
}

#[cfg(test)]
fn found(list: &[(&str, Schema)], name: &str) -> Option<Schema> {
    let entry = list.iter().find(|(known, _)| *known == name);
    entry.map(|(_, schema)| schema.clone())
}

impl Resolver for Library {
    fn identity(&self) -> Digest {
        let mut text = String::new();
        for (name, schema) in self.imports.iter().chain(&self.externals) {
            text.push_str(name);
            text.extend(
                schema
                    .digest()
                    .as_bytes()
                    .iter()
                    .map(|byte| format!("{byte:02x}")),
            );
        }
        Digest::of(text.as_bytes())
    }

    fn import(&self, name: &str) -> Option<Schema> {
        found(&self.imports, name)
    }

    fn external(&self, label: &str) -> Option<Schema> {
        found(&self.externals, label)
    }
}

#[cfg(test)]
fn admit<'a>(schema: &'a Schema, library: &Library) -> Result<Plan<'a>, Refusal> {
    let request = Request {
        resolver: library,
        ..Request::default()
    };
    request.admit(schema, &mut bounded(u64::MAX, u64::MAX))
}

/// A schema that imports others and defines each label as a choice of IRIs.
#[cfg(test)]
fn library(imports: &[&str], shapes: &[(&str, &[&str])]) -> Schema {
    let mut builder = Schema::builder();
    for import in imports {
        builder.import(import);
    }
    for (label, iris) in shapes {
        let shape = builder.declare(label).unwrap();
        let definition = among(&mut builder, iris);
        builder.define(shape, definition).unwrap();
    }
    builder.finish()
}

/// The shape `s`, whose `p` leads to the shape `t` that it does not define.
#[cfg(test)]
fn open(imports: &[&str], external: bool) -> Schema {
    let mut builder = Schema::builder();
    for import in imports {
        builder.import(import);
    }
    let s = builder.declare("s").unwrap();
    let t = builder.declare("t").unwrap();
    if external {
        builder.define_external(t).unwrap();
    }
    let value = builder.expr(ShapeExpr::Ref(t)).unwrap();
    let constraint = arc(&mut builder, "p", Some(value));
    let definition = shape(&mut builder, &[], constraint);
    builder.define(s, definition).unwrap();
    builder.finish()
}

#[cfg(test)]
fn leads_to(plan: &Plan<'_>, value: &str) -> bool {
    let graph = graph(&[("n", "p", value)]);
    check(plan, &graph, Term::Iri("n")).unwrap().conforms()
}

/// Records the names of the actions that run.
#[derive(Default)]
struct Recorder(Vec<String>);

impl Actions for Recorder {
    fn run(&mut self, action: &Action, _: &Occasion<'_>) -> Result<bool, Interrupted> {
        self.0.push(action.name.to_string());
        Ok(true)
    }
}

#[test]
fn a_root_that_only_imports_keeps_its_own_start_actions() {
    let mut imported = Schema::builder();
    imported.start_action(action("imported"));
    let imported = imported.finish();
    let mut root = Schema::builder();
    root.import("lib");
    root.start_action(action("root"));
    let root = root.finish();
    let library = Library {
        imports: vec![("lib", imported)],
        externals: Vec::new(),
    };
    let plan = admit(&root, &library).unwrap();
    let mut host = Recorder::default();
    let outcome = plan.validate(
        &graph(&[]),
        &[],
        &mut host,
        &mut bounded(u64::MAX, u64::MAX),
    );
    assert!(outcome.is_ok());
    assert_eq!(host.0, ["root"]);
}

#[test]
fn imports_that_name_each_other_supply_the_shapes_of_both() {
    let library = Library {
        imports: vec![
            ("one", library(&["two"], &[("u", &["u"])])),
            ("two", library(&["one"], &[("t", &["ok"])])),
        ],
        ..Library::default()
    };
    let schema = open(&["one"], false);
    let plan = admit(&schema, &library).unwrap();
    assert!(leads_to(&plan, "ok"));
    assert!(!leads_to(&plan, "u"));
}

#[test]
fn a_shape_defined_twice_alike_is_one_and_otherwise_a_conflict() {
    let with = |iris: &'static [&'static str]| Library {
        imports: vec![
            ("one", library(&[], &[("t", &["ok"])])),
            ("two", library(&[], &[("t", iris)])),
        ],
        ..Library::default()
    };
    let schema = open(&["one", "two"], false);
    assert!(leads_to(&admit(&schema, &with(&["ok"])).unwrap(), "ok"));
    assert_eq!(
        admit(&schema, &with(&["other"])).err(),
        Some(Refusal::Conflict("t".into()))
    );
}

#[test]
fn an_external_declaration_takes_its_own_definition_alone() {
    let supplied = library(&[], &[("s", &["n"]), ("t", &["ok"])]);
    let library = Library {
        externals: vec![("t", supplied)],
        ..Library::default()
    };
    let schema = open(&[], true);
    let plan = admit(&schema, &library).unwrap();
    assert!(leads_to(&plan, "ok"));
    assert!(!leads_to(&plan, "no"));
}

#[test]
fn a_name_that_the_resolver_does_not_know_refuses_the_schema() {
    let empty = Library::default();
    assert_eq!(
        admit(&open(&["one"], false), &empty).err(),
        Some(Refusal::Import("one".into()))
    );
    assert_eq!(
        admit(&open(&[], true), &empty).err(),
        Some(Refusal::External("t".into()))
    );
    let unlabelled = Library {
        externals: vec![("t", library(&[], &[("u", &["ok"])]))],
        ..Library::default()
    };
    assert_eq!(
        admit(&open(&[], true), &unlabelled).err(),
        Some(Refusal::External("t".into()))
    );
}

#[test]
fn a_plan_does_not_serve_a_resolver_that_supplies_something_else() {
    let of = |iri: &'static [&'static str]| Library {
        externals: vec![("t", library(&[], &[("t", iri)]))],
        ..Library::default()
    };
    let (old, new) = (of(&["ok"]), of(&["new"]));
    let schema = open(&[], true);
    let plan = admit(&schema, &old).unwrap();
    let serves = |library: &Library| {
        let request = Request {
            resolver: library,
            ..Request::default()
        };
        plan.serves(&request, &schema)
    };
    assert!(serves(&old));
    assert!(!serves(&new));
    assert!(leads_to(&admit(&schema, &new).unwrap(), "new"));
}
