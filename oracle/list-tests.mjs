// Lists every upstream test by loading the test files with a `node:test` stand-in that only records names.
import { spawnSync } from "node:child_process";
import { readdirSync, writeFileSync } from "node:fs";
import { registerHooks } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { inkRoot } from "./load.mjs";

const stub = `
const names = [];
const add = (options) => (name, a) => { names.push({ name, ...((options ?? a)?.skip && { skip: true }) }); };
const test = Object.assign(add(), { skip: add({ skip: true }), todo: add({ skip: true }), only: add() });
const noop = () => {};
export { test, test as it, noop as before, noop as after, noop as beforeEach, noop as afterEach };
export const describe = (_, run) => run?.();
export const mock = {};
export default test;
globalThis.__recordedTests = names;`;

if (process.argv[2] === "--file") {
  registerHooks({
    resolve: (specifier, context, next) =>
      specifier === "node:test" ? { url: `data:text/javascript,${encodeURIComponent(stub)}`, shortCircuit: true } : next(specifier, context),
  });
  await import(pathToFileURL(join(inkRoot, "test", process.argv[3])));
  process.stdout.write(`\n@@${JSON.stringify(globalThis.__recordedTests ?? [])}`, () => process.exit(0));
} else {
  const files = readdirSync(join(inkRoot, "test")).filter((f) => /\.tsx?$/.test(f));
  const tests = {};
  for (const file of files) {
    const { stdout, stderr } = spawnSync(process.execPath, ["--import=tsx", import.meta.filename, "--file", file], {
      cwd: inkRoot,
      encoding: "utf8",
      timeout: 20_000,
      env: { ...process.env, NODE_NO_WARNINGS: "1", FORCE_COLOR: "true" },
    });
    const recorded = stdout.split("@@").at(-1);
    try {
      tests[file] = JSON.parse(recorded);
    } catch {
      console.log(`could not list ${file}: ${stderr.trim().split("\n").at(-1)}`);
    }
  }
  writeFileSync(join(import.meta.dirname, "upstream-tests.json"), `${JSON.stringify(tests, null, 1)}\n`);
  const all = Object.values(tests).flat();
  console.log(`${all.length} tests in ${Object.keys(tests).length} files, ${all.filter((t) => t.skip).length} skipped upstream`);
}
