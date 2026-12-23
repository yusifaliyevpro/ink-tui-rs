// Records all of Ink's test files with session-recorder.mjs, several at a time.
import { spawn } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { inkRoot } from "./load.mjs";

const listed = JSON.parse(readFileSync(join(import.meta.dirname, "upstream-tests.json"), "utf8"));
// These drive real terminals, which is of no use here.
const skipped = new Set(["render.tsx", "exit.tsx", "hooks-use-input.tsx", "hooks-use-input-kitty.tsx", "hooks-use-input-navigation.tsx", "hooks-use-paste.tsx", "build-output.ts", "alternate-screen-example.tsx"]);
const only = process.argv.slice(2);
const queue = (only.length ? only : Object.keys(listed)).filter((file) => !skipped.has(file));

const record = (file, platform) =>
  new Promise((resolve) => {
    const child = spawn(process.execPath, ["--import=tsx", join(import.meta.dirname, "session-recorder.mjs"), file], {
      cwd: inkRoot,
      timeout: 60_000,
      env: { ...process.env, FORCE_COLOR: "true", NODE_NO_WARNINGS: "1", RECORD_PLATFORM: platform },
    });
    let [out, err] = ["", ""];
    child.stdout.on("data", (d) => (out += d));
    child.stderr.on("data", (d) => (err += d));
    child.on("close", () => {
      try {
        resolve(JSON.parse(out.split("\n@@").at(-1)));
      } catch {
        console.log(`could not record ${file}: ${err.trim().split("\n").slice(-6).join(" | ").slice(0, 300)}`);
        resolve([]);
      }
    });
  });

const sessions = { win32: {}, linux: {} };
const jobs = queue.flatMap((file) => Object.keys(sessions).map((platform) => [file, platform]));
await Promise.all(
  Array.from({ length: 16 }, async () => {
    for (let job; (job = jobs.shift()); ) sessions[job[1]][job[0]] = await record(...job);
  }),
);
const target = join(import.meta.dirname, ".upstream", "sessions.json");
if (only.length) {
  const previous = JSON.parse(readFileSync(target, "utf8"));
  for (const platform of Object.keys(sessions)) sessions[platform] = { ...previous[platform], ...sessions[platform] };
}
writeFileSync(target, JSON.stringify(sessions, null, 1));
const all = Object.values(sessions.linux).flat();
console.log(`${all.filter((t) => !t.manual).length} of ${all.length} tests only render and compare`);
const reasons = {};
for (const { manual } of all) if (manual) reasons[manual] = (reasons[manual] ?? 0) + 1;
console.log(Object.entries(reasons).toSorted((a, b) => b[1] - a[1]).slice(0, 30).map(([r, n]) => `${n}\t${r}`).join("\n"));
