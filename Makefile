# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

.PHONY: build precommit check test clippy clippy-all wasm policy portable documents census census-shrink book

build:
	cargo build --locked --release --workspace

precommit: documents policy census

documents:
	@test "$$(git config --get core.hooksPath)" = .githooks && test -x .githooks/pre-commit || \
		{ echo 'Install the tracked hook with git config core.hooksPath .githooks' >&2; exit 1; }
	python3 -B tools/check.py documents

policy:
	python3 -B -m unittest discover -s tools
	python3 -B tools/check.py workspace
	python3 -B tools/release.py
	python3 -B tools/book.py
	cargo fmt --all --check
	cargo deny --locked check bans sources

# RAF captures the production Clippy invocation and binds it to the checked inputs.
clippy: census

census:
	python3 -B tools/census.py

census-shrink:
	python3 -B tools/census.py --shrink

clippy-all:
	cargo clippy --locked --workspace --all-targets --features entailkit/construction-exercise -- -D warnings

wasm:
	cargo check --locked --release --workspace --target wasm32-unknown-unknown

portable: policy census clippy-all wasm

check: precommit portable

test: export RUSTFLAGS = -D warnings
test:
	cargo test --locked --workspace --release --features entailkit/construction-exercise

# The policy gate assembles the site source; mdBook renders it into site/book.
book:
	python3 -B tools/book.py
	mdbook build site
