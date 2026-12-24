// Builds and runs the benchmark in all frameworks, taking turns, and writes the medians to results.json.
// Usage: node run.mjs [rounds]     (needs oracle/setup.sh)
import { execFileSync } from "node:child_process";
import { readFileSync, statSync, writeFileSync } from "node:fs";
import { cpus } from "node:os";
import { join } from "node:path";

const rounds = Number(process.argv[2] ?? 3);
const dir = import.meta.dirname;
const file = join(dir, "results.json");
const exe = (name) => join(dir, `target/release/${name}${process.platform === "win32" ? ".exe" : ""}`);
const env = { ...process.env, NODE_ENV: "production", FORCE_COLOR: "3" };
const run = (command, args) => execFileSync(command, args, { cwd: dir, encoding: "utf8", env, stdio: ["ignore", "pipe", "inherit"] });

run("cargo", ["build", "--release", "--quiet"]);
const programs = { Ink: [process.execPath, "ink.mjs"], iocraft: [exe("iocraft")], "ink-tui-rs": [exe("ink_tui")] };
const times = {};
for (let round = 0; round < rounds; round++) {
  for (const [program, [command, ...args]] of Object.entries(programs)) {
    for (const [, name, time] of run(command, args).matchAll(/^(.+): ([\d.]+) µs$/gm)) {
      ((times[name] ??= {})[program] ??= []).push(Number(time));
    }
  }
}
const median = (values) => values.sort((a, b) => a - b)[values.length >> 1];
const microseconds = Object.fromEntries(
  Object.entries(times).map(([name, all]) => [name, Object.fromEntries(Object.entries(all).map(([program, values]) => [program, median(values)]))]),
);
const kilobytes = { iocraft: exe("hello_iocraft"), "ink-tui-rs": exe("hello_ink_tui") };
for (const [name, path] of Object.entries(kilobytes)) kilobytes[name] = Math.round(statSync(path).size / 1024);

// `ripen` holds what `rust/bench/compare.mjs` in the repository of ripen measures. It is copied by hand.
const { ripen } = JSON.parse(readFileSync(file, "utf8"));
const results = { machine: cpus()[0].model.trim(), platform: process.platform, date: new Date().toISOString().slice(0, 10), microseconds, kilobytes, ripen };
writeFileSync(file, `${JSON.stringify(results, null, 2)}\n`);
console.log(results);
