// Draws the logo and all charts again. Run it after `node bench/run.mjs`.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { list, panels, save, saveThemes, testChart } from "./draw.mjs";
import { drawLogos, rainbow } from "./logo.mjs";
import { animate } from "./terminal.mjs";

const dir = import.meta.dirname;
const read = (file) => JSON.parse(readFileSync(join(dir, "..", file), "utf8"));
const { microseconds, ripen } = read("bench/results.json");
const times = (before, after) => `${before / after < 5 ? Number((before / after).toFixed(1)) : Math.round(before / after)}×`;

drawLogos(dir);

const accent = "#ff6a3d";
const glow = [rainbow[0], rainbow[7]];
const compare = (title, metric, unit, word) => {
  const { typescript, rust } = ripen[metric];
  const bars = [
    { name: "ink-tui-rs", value: rust, label: `${rust} ${unit}`, isOurs: true },
    { name: "Ink", value: typescript, label: `${typescript} ${unit}` },
  ];
  return { title, result: times(typescript, rust), word, bars };
};
const app = [
  compare("First screen", "first screen (ms)", "ms", "faster"),
  compare("Key press", "key press (ms)", "ms", "faster"),
  compare("Memory", "peak memory (MB)", "MB", "less"),
];
/** The slowest first, as in a race. */
const asGroups = (all, titles) =>
  all.map(({ title, result, word, bars }, index) => ({ title: titles?.[index] ?? title, note: `${result} ${word}`, bars: bars.toReversed() }));
save(
  join(dir, "app.svg"),
  list({
    title: "The same app, moved from Ink to ink-tui-rs",
    subtitle: "ripen, a dependency updater with lists, dialogs and network requests",
    accent: "#ff6a3d",
    groups: asGroups(app, ["Time to the first screen", "Key press to updated screen", "Peak memory"]),
    caption: "Medians in a real terminal. Windows 11, i7-12700H, Node.js 26. Shorter is better.",
  }),
);
saveThemes(dir, "app", (theme) =>
  panels(theme, { accent, glow, panels: app, caption: "The same app, before and after. Windows 11, i7-12700H, Node.js 26." }),
);

const milliseconds = (value) => `${(value / 1000).toFixed(value < 1000 ? 2 : 1)} ms`;
const library = (title, metric) => {
  const all = microseconds[metric];
  const bars = ["ink-tui-rs", "iocraft", "Ink"]
    .filter((name) => all[name])
    .map((name) => ({ name, value: all[name], label: milliseconds(all[name]), isOurs: name === "ink-tui-rs" }));
  return { title, result: times(all.Ink, all["ink-tui-rs"]), word: "faster than Ink", bars };
};
const drawing = [library("Draw a list of 40 rows", "render to string"), library("Update it", "update")];
save(
  join(dir, "library.svg"),
  list({
    title: "Drawing a list with 40 rows",
    subtitle: "Only the library, without starting a program or a terminal",
    accent: "#ff6a3d",
    groups: asGroups(drawing, ["First render", "Update"]),
    caption: "A single update can't be measured in iocraft. Windows 11, i7-12700H, Node.js 26. Shorter is better.",
  }),
);
saveThemes(dir, "library", (theme) =>
  panels(theme, { accent, glow, panels: drawing, caption: "Windows 11, i7-12700H, Node.js 26. A single update can't be measured in iocraft." }),
);

// The parity check knows best: "1617 ported, 29 not applicable, 0 missing of 1646"
const parity = execFileSync(process.execPath, [join(dir, "../oracle/parity.mjs")], { encoding: "utf8" });
const [ported, impossible, missing, total] = parity.match(/(\d+) ported, (\d+) not applicable, (\d+) missing of (\d+)/).slice(1).map(Number);
if (missing > 0) throw new Error(parity);
const number = (value) => value.toLocaleString("en-US");
saveThemes(dir, "tests", (theme) =>
  testChart(theme, {
    result: number(ported),
    word: `of Ink's ${number(total)} tests pass in Rust`,
    caption: `Each square is a test. The ${impossible} gray ones are about things that don't exist in Rust.`,
    total,
    done: ported,
    colors: rainbow,
  }),
);

const recording = execFileSync("cargo", ["run", "--quiet", "--example", "showcase", "--", "--record"], { cwd: join(dir, ".."), encoding: "utf8" });
const frames = recording.trim().split(/\r?\n/).map((line) => JSON.parse(line));
save(join(dir, "demo.svg"), animate("A project generator with a menu, spinners and progress bars", "cargo run --example showcase", frames));
