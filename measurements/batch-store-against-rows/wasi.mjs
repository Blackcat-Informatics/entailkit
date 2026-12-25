// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

// Runs the measurement built for WebAssembly under the WASI host of Node.
// Usage: node wasi.mjs MODULE [ARGUMENT...]

import { readFile } from "node:fs/promises";
import { argv, exit } from "node:process";
import { WASI } from "node:wasi";

const [module, ...rest] = argv.slice(2);
if (module === undefined) {
  console.error("usage: node wasi.mjs MODULE [ARGUMENT...]");
  exit(2);
}
const wasi = new WASI({
  version: "preview1",
  args: ["batch-store-against-rows", ...rest],
  returnOnExit: true,
});
const compiled = await WebAssembly.compile(await readFile(module));
const instance = await WebAssembly.instantiate(compiled, wasi.getImportObject());
exit(wasi.start(instance));
