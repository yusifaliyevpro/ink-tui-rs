// Draws the logo and all charts again. Run it after `node bench/run.mjs`.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { barChart, save, saveThemes, testChart } from "./draw.mjs";
import { drawLogos, rainbow } from "./logo.mjs";
import { animate } from "./terminal.mjs";

const dir = import.meta.dirname;
const read = (file) => JSON.parse(readFileSync(join(dir, "..", file), "utf8"));
const { microseconds, ripen } = read("bench/results.json");
const times = (before, after) => `${before / after < 10 ? Number((before / after).toFixed(1)) : Math.round(before / after)}×`;

drawLogos(dir);

const compare = (title, metric, unit, word) => {
  const { typescript, rust } = ripen[metric];
  const bars = [
    { name: "TypeScript, Ink", value: typescript, label: `${typescript} ${unit}` },
    { name: "Rust, ink-tui-rs", value: rust, label: `${rust} ${unit}`, isOurs: true },
  ];
  return { title, note: `${times(typescript, rust)} ${word}`, bars };
};
saveThemes(dir, "app", (theme) =>
  barChart(theme, {
    title: "The same app, moved from Ink to ink-tui-rs",
    subtitle: "ripen, a dependency updater with lists, dialogs and network requests",
    groups: [
      compare("Time to the first screen", "first screen (ms)", "ms", "faster"),
      compare("Key press to updated screen", "key press (ms)", "ms", "faster"),
      compare("Peak memory", "peak memory (MB)", "MB", "less"),
    ],
    caption: "Medians in a real terminal. Windows 11, i7-12700H, Node.js 26. Shorter is better.",
  }),
);

const milliseconds = (value) => `${(value / 1000).toFixed(value < 1000 ? 2 : 1)} ms`;
const library = (title, metric) => {
  const all = microseconds[metric];
  const bars = ["Ink", "iocraft", "ink-tui-rs"]
    .filter((name) => all[name])
    .map((name) => ({ name, value: all[name], label: milliseconds(all[name]), isOurs: name === "ink-tui-rs" }));
  return { title, note: `${times(all.Ink, all["ink-tui-rs"])} faster than Ink`, bars };
};
saveThemes(dir, "library", (theme) =>
  barChart(theme, {
    title: "Drawing a list with 40 rows",
    subtitle: "Only the library, without starting a program or a terminal",
    groups: [library("First render", "render to string"), library("Update", "update")],
    caption: "iocraft has no way to wait for a single update. Windows 11, i7-12700H, Node.js 26. Shorter is better.",
  }),
);

// The parity check knows best: "1617 ported, 29 not applicable, 0 missing of 1646"
const parity = execFileSync(process.execPath, [join(dir, "../oracle/parity.mjs")], { encoding: "utf8" });
const [ported, impossible, missing, total] = parity.match(/(\d+) ported, (\d+) not applicable, (\d+) missing of (\d+)/).slice(1).map(Number);
if (missing > 0) throw new Error(parity);
const number = (value) => value.toLocaleString("en-US");
saveThemes(dir, "tests", (theme) =>
  testChart(theme, {
    title: `${number(ported)} of Ink's ${number(total)} tests pass in Rust`,
    subtitle: "Each square is one test from Ink's own test suite.",
    caption: `Gray: ${impossible} tests about things that don't exist in Rust, like React DevTools and the npm package.`,
    total,
    done: ported,
    colors: rainbow,
  }),
);

const recording = execFileSync("cargo", ["run", "--quiet", "--example", "showcase", "--", "--record"], { cwd: join(dir, ".."), encoding: "utf8" });
const frames = recording.trim().split(/\r?\n/).map((line) => JSON.parse(line));
save(join(dir, "demo.svg"), animate("A project generator with a menu, spinners and progress bars", "cargo run --example showcase", frames));
