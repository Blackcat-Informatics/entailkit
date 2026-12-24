// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The `entailkit` command. It reports its version and its usage. It has no
//! engine behavior.

use std::ffi::OsString;
use std::io::Write;
use std::process::ExitCode;

const NAME: &str = "entailkit";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const USAGE_EXIT: u8 = 2;

/// What one invocation writes and how it exits.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// Text for standard output, with a successful exit.
    Report(String),
    /// A diagnostic for standard error, with the usage exit status.
    Usage(String),
}

fn help() -> String {
    format!(
        "{NAME} {VERSION}\n\
         Command-line program for the EntailKit logic engine. It has no engine behavior.\n\n\
         Usage: {NAME} [OPTION]\n\n\
         Options:\n  \
         -h, --help     Print this help\n  \
         -V, --version  Print the version\n"
    )
}

/// Decides the outcome from the arguments after the program name.
fn run(arguments: &[OsString]) -> Outcome {
    match arguments {
        [] => Outcome::Report(help()),
        [only] => match only.to_str() {
            Some("-h" | "--help") => Outcome::Report(help()),
            Some("-V" | "--version") => Outcome::Report(format!("{NAME} {VERSION}\n")),
            _ => Outcome::Usage(format!(
                "{NAME}: unknown argument '{}'\nTry '{NAME} --help'.\n",
                only.display()
            )),
        },
        [_, extra, ..] => Outcome::Usage(format!(
            "{NAME}: unexpected argument '{}'\nTry '{NAME} --help'.\n",
            extra.display()
        )),
    }
}

/// Writes the outcome to the process streams and gives the exit status.
#[expect(
    clippy::disallowed_methods,
    reason = "the binary owns the process streams; the workspace has no console"
)]
fn emit(outcome: &Outcome) -> ExitCode {
    let written = match outcome {
        Outcome::Report(text) => std::io::stdout().write_all(text.as_bytes()),
        Outcome::Usage(text) => std::io::stderr().write_all(text.as_bytes()),
    };
    match (outcome, written) {
        (Outcome::Report(_), Ok(())) => ExitCode::SUCCESS,
        (Outcome::Usage(_), Ok(())) => ExitCode::from(USAGE_EXIT),
        (_, Err(_)) => ExitCode::FAILURE,
    }
}

fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    emit(&run(&arguments))
}

#[cfg(test)]
mod tests {
    use super::{NAME, Outcome, VERSION, run};
    use std::ffi::OsString;

    fn outcome(arguments: &[&str]) -> Outcome {
        run(&arguments.iter().map(OsString::from).collect::<Vec<_>>())
    }

    #[test]
    fn version_flags_report_the_package_version() {
        let expected = Outcome::Report(format!("{NAME} {VERSION}\n"));
        assert_eq!(outcome(&["--version"]), expected);
        assert_eq!(outcome(&["-V"]), expected);
    }

    #[test]
    fn help_is_the_default_and_names_both_options() {
        let Outcome::Report(text) = outcome(&[]) else {
            panic!("no arguments must report help");
        };
        assert!(text.contains("--help") && text.contains("--version"));
        assert_eq!(outcome(&["--help"]), Outcome::Report(text.clone()));
        assert_eq!(outcome(&["-h"]), Outcome::Report(text));
    }

    #[test]
    fn unknown_and_extra_arguments_are_usage_errors() {
        for arguments in [&["query"][..], &["--verbose"], &["--version", "--help"]] {
            let Outcome::Usage(text) = outcome(arguments) else {
                panic!("{arguments:?} must be refused");
            };
            assert!(text.contains(arguments.last().copied().unwrap_or_default()));
        }
    }
}
