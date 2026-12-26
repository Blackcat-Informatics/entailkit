// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

// Runs the measurement built for WebAssembly under the WASI host of Node.
// The module receives the arguments and no directory.
// Usage: node wasi.mjs MODULE (check | arms [INPUT [ARM]])

import { readFileSync } from "node:fs";
import { WASI } from "node:wasi";

const [path, ...rest] = process.argv.slice(2);
if (path === undefined) {
  throw new Error("usage: node wasi.mjs MODULE (check | arms [INPUT [ARM]])");
}
const host = new WASI({ version: "preview1", args: ["provenance-columns", ...rest] });
const module = new WebAssembly.Module(readFileSync(path));
process.exitCode = host.start(new WebAssembly.Instance(module, host.getImportObject()));
