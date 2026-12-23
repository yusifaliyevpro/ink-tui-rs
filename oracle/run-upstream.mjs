// Runs pinned Ink's own test suite, several files at a time, and records which tests pass on this machine.
// Usage: node run-upstream.mjs [file...]
import { spawn } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { inkRoot } from "./load.mjs";

const WORKERS = 8;
const FILE_TIMEOUT = 100_000;
const listed = JSON.parse(readFileSync(join(import.meta.dirname, "upstream-tests.json"), "utf8"));

const entities = { lt: "<", gt: ">", quot: '"', apos: "'", amp: "&" };
const decode = (s) =>
  s.replace(/&(?:(lt|gt|quot|apos|amp)|#(\d+)|#x([0-9a-f]+));/gi, (_, name, dec, hex) =>
    name ? entities[name] : String.fromCodePoint(dec ? +dec : parseInt(hex, 16)),
  );

const runFile = (file) =>
  new Promise((resolve) => {
    // Pseudo-terminals keep the test process alive, so it has to be told to exit.
    const args = ["--import=tsx", "--test", "--test-force-exit", "--test-concurrency=1", "--test-reporter=junit", `test/${file}`];
    const child = spawn(process.execPath, args, {
      cwd: inkRoot,
      env: { ...process.env, FORCE_COLOR: "true", NODE_NO_WARNINGS: "1" },
      timeout: FILE_TIMEOUT,
    });
    let xml = "";
    child.stdout.on("data", (d) => (xml += d));
    child.stderr.resume();
    child.on("close", () => {
      const results = {};
      for (const [, name, , body = ""] of xml.matchAll(/<testcase name="([^"]*)"[^>]*?(\/>|>([\s\S]*?)<\/testcase>)/g)) {
        results[decode(name)] = body?.includes("<skipped") ? "skip" : body?.includes("<failure") ? "fail" : "pass";
      }
      resolve(results);
    });
  });

const started = Date.now();
const only = process.argv.slice(2);
const queue = (only.length ? only : Object.keys(listed)).toSorted((a, b) => listed[b].length - listed[a].length);
const results = {};
await Promise.all(
  Array.from({ length: WORKERS }, async () => {
    for (let file; (file = queue.shift()); ) results[file] = await runFile(file);
  }),
);

const counts = {};
const notPassing = {};
for (const [file, tests] of Object.entries(listed)) {
  if (!results[file]) continue;
  for (const { name } of tests) {
    const status = results[file][name] ?? "missing";
    counts[status] = (counts[status] ?? 0) + 1;
    if (status !== "pass") (notPassing[file] ??= {})[name] = status;
  }
}
console.log(counts, `in ${((Date.now() - started) / 1000).toFixed(0)}s`);
if (!only.length) {
  writeFileSync(join(import.meta.dirname, `upstream-baseline-${process.platform}.json`), `${JSON.stringify({ counts, notPassing }, null, 1)}\n`);
}
for (const [file, tests] of Object.entries(notPassing)) {
  const names = Object.entries(tests);
  console.log(`${file}: ${names.length} of ${listed[file].length} not passing`);
  for (const [name, status] of names.slice(0, 6)) console.log(`   ${status}  ${name}`);
}
