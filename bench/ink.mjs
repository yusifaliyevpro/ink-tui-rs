// The same screen as in `ink_tui.rs` and `iocraft.rs`, with the real Ink from oracle/.upstream.
// Usage: NODE_ENV=production FORCE_COLOR=3 node bench/ink.mjs
import { EventEmitter } from "node:events";
import { createRequire } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const ink = join(import.meta.dirname, "../oracle/.upstream/ink");
const require = createRequire(join(ink, "package.json"));
const { createElement: h } = require("react");
const { Box, Text, render, renderToString } = await import(pathToFileURL(join(ink, "build/index.js")).href);

const ROWS = 40;

const Row = ({ index, isSelected }) =>
  h(
    Box,
    { gap: 2 },
    h(Text, { color: "greenBright" }, isSelected ? "❯" : " "),
    h(Box, { width: 28 }, h(Text, { bold: isSelected, color: isSelected ? "whiteBright" : "white" }, "package-", index)),
    h(Box, { width: 14 }, h(Text, { color: "red" }, "1.0.", index)),
    h(Box, { width: 14 }, h(Text, { color: "greenBright" }, "2.0.", index)),
  );
const Screen = ({ selected }) =>
  h(
    Box,
    { flexDirection: "column", borderStyle: "round", borderColor: "gray", paddingX: 1 },
    Array.from({ length: ROWS }, (_, index) => h(Row, { key: index, index, isSelected: index === selected })),
  );

if (process.argv[2] === "print") {
  console.log(renderToString(h(Screen, { selected: 3 }), { columns: 100 }));
  process.exit(0);
}

function measure(name, times, run) {
  // More than in Rust, so that the JIT is done.
  for (let i = 0; i < times; i++) run(i);
  const start = performance.now();
  for (let i = 0; i < times; i++) run(i);
  console.log(`${name}: ${(((performance.now() - start) * 1000) / times).toFixed(1)} µs`);
}

measure("render to string", 300, (i) => renderToString(h(Screen, { selected: i % ROWS }), { columns: 100 }));
for (const incrementalRendering of [false, true]) {
  let frames = 0;
  const stdout = Object.assign(new EventEmitter(), { columns: 100, rows: 60, isTTY: true, write: (text) => { if (text.length > 20) frames++; return true; } });
  const app = render(h(Screen, { selected: 0 }), { stdout, interactive: true, maxFps: 0, incrementalRendering, patchConsole: false });
  measure(incrementalRendering ? "update, incremental" : "update", 300, (i) => app.rerender(h(Screen, { selected: i % ROWS })));
  if (frames < 600) throw new Error(`only ${frames} frames were drawn`);
  app.unmount();
}
process.exit(0);
