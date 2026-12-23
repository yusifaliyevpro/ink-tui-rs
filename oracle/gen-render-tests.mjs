// Turns recorded sessions into Rust tests: crates/ink-tui-rs/tests/ink/rendering/*.rs.
// Run record-sessions.mjs first.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { rustString, testName } from "./rust.mjs";

const { win32, linux } = JSON.parse(readFileSync(join(import.meta.dirname, ".upstream", "sessions.json"), "utf8"));
const outDir = join(import.meta.dirname, "../crates/ink-tui-rs/tests/ink/rendering");

const COLORS = /^(black|red|green|yellow|blue|magenta|cyan|white|gray|grey|(black|red|green|yellow|blue|magenta|cyan|white)Bright|#([0-9a-f]{3}|[0-9a-f]{6})|rgb\(\s*\d{1,3}\s*,\s*\d{1,3}\s*,\s*\d{1,3}\s*\)|ansi256\(\s*\d{1,3}\s*\))$/i;
const KEYWORDS = {
  position: "absolute relative static", flexDirection: "row column row-reverse column-reverse", flexWrap: "nowrap wrap wrap-reverse",
  alignItems: "flex-start center flex-end stretch baseline", alignSelf: "auto flex-start center flex-end stretch baseline",
  alignContent: "flex-start flex-end center stretch space-between space-around space-evenly",
  justifyContent: "flex-start flex-end center space-between space-around space-evenly", display: "flex none",
  overflow: "visible hidden", overflowX: "visible hidden", overflowY: "visible hidden",
  wrap: "wrap hard truncate truncate-end truncate-start truncate-middle",
  borderStyle: "single double round bold singleDouble doubleSingle classic arrow",
};
const LENGTHS = /^(width|height|minHeight|maxHeight|flexBasis|top|right|bottom|left)$/;

class Unsupported extends Error {}

const isKnown = (name, value) => {
  if (/color$/i.test(name)) return COLORS.test(value) && !/^[A-Z]/.test(value);
  if (KEYWORDS[name]) return KEYWORDS[name].split(" ").includes(value);
  if (LENGTHS.test(name)) return /^\d+(\.\d+)?%$/.test(value);
  return /^(aria-label|aria-role|accessibilityLabel)$/.test(name);
};

const prop = (name, value) => {
  if (value === null) return "";
  if (value === true) return ` ${name}`;
  if (typeof value === "boolean" || typeof value === "number") return ` ${name}={${value}}`;
  if (typeof value === "string") {
    if (isKnown(name, value)) return ` ${name}=${rustString(value)}`;
    if (/^(padding|margin|gap|columnGap|rowGap|flexGrow|flexShrink|m(in|ax)Width|aspectRatio|contentOffset|dim|bold)/.test(name)) throw new Unsupported(`${name}="${value}"`);
    return ` ${name}={unchecked(${rustString(value)})}`;
  }
  if (value.special) return ` ${name}={${{ NaN: "f64::NAN", Infinity: "f64::INFINITY", "-Infinity": "f64::NEG_INFINITY" }[value.special]}}`;
  const fields = Object.entries(value).filter(([, v]) => v !== undefined && v !== null);
  const literal = (field, v) => (typeof v === "string" ? (name === "style" && !isKnown(field, v) ? `unchecked(${rustString(v)})` : rustString(v)) : String(v));
  return ` ${name}={{ ${fields.map(([k, v]) => `${k}: ${literal(k, v)}`).join(", ")} }}`;
};

const render = (node, depth) => {
  const pad = "    ".repeat(depth);
  if (node.text !== undefined) return `${pad}${rustString(node.text)}\n`;
  if (node.number !== undefined) return `${pad}{${Number.isFinite(node.number) ? node.number : `f64::${node.number}`}}\n`;
  const props = Object.entries(node.props).map(([name, value]) => prop(name, value)).join("");
  const key = node.key === undefined ? "" : ` key=${rustString(node.key)}`;
  if (node.tag === "Static") {
    const items = node.items.map((item) => `jsx! {\n${wrap(item, depth + 3)}${pad}        },\n`).join("");
    return `${pad}<Static${key}${props} items={vec![${items ? `\n${pad}        ${items}${pad}    ` : ""}] as Vec<Element>}>\n${pad}    {|item: Element, _| item}\n${pad}</Static>\n`;
  }
  const children = node.children.map((child) => render(child, depth + 1)).join("");
  const open = `${pad}<${node.tag}${key}${props}`;
  if (!children) return node.tag === "" ? `${pad}<></>\n` : `${open} />\n`;
  const single = node.children.length === 1 && node.children[0].tag === undefined && !children.includes("\\\n");
  if (single) return `${open}>${children.trim()}</${node.tag}>\n`;
  return `${open}>\n${children}${pad}</${node.tag}>\n`;
};

/** Several nodes need a fragment around them. */
const wrap = (nodes, depth) => {
  if (nodes.length === 0) return "";
  if (nodes.length === 1) return render(nodes[0], depth);
  return `${"    ".repeat(depth)}<>\n${nodes.map((n) => render(n, depth + 1)).join("")}${"    ".repeat(depth)}</>\n`;
};
const jsx = (nodes) => (nodes.length === 0 ? "jsx! {}" : `jsx! {\n${wrap(nodes, 2)}    }`);

const writes = (list) => (list.length === 0 ? "[] as [&str; 0]" : `[${list.map((w) => rustString(w)).join(", ")}]`);

const options = ({ columns, rows, isTTY, ...rest }) => {
  const names = { debug: "debug", maxFps: "max_fps", incrementalRendering: "incremental_rendering", concurrent: "concurrent", interactive: "interactive", alternateScreen: "alternate_screen", isScreenReaderEnabled: "is_screen_reader_enabled", patchConsole: "patch_console", exitOnCtrlC: "exit_on_ctrl_c" };
  const optional = new Set(["interactive", "isScreenReaderEnabled"]);
  const fields = Object.entries(rest).map(([k, v]) => {
    if (!names[k]) throw new Unsupported(`option ${k}`);
    return `${names[k]}: ${optional.has(k) ? `Some(${v})` : v}`;
  });
  return `Session::new(${columns ?? "None"}, ${rows ?? "None"}, ${Boolean(isTTY)}, RenderOptions { ${[...fields, "..RenderOptions::default()"].join(", ")} })`;
};

const body = (steps, test) => {
  let code = "";
  let level = 3;
  let settle = () => "";
  const isLive = steps.some((s) => s.kind === "render");
  for (const step of steps) {
    if (step.level !== level) {
      level = step.level;
      code += `    set_color_level(ColorLevel::${["None", "Basic", "Ansi256", "TrueColor"][level]});\n`;
    }
    if (isLive && step.waited > 3) code += `    app.wait(${step.waited});\n`;
    switch (step.kind) {
      case "toString":
      case "toStringAsync": {
        const reader = step.options.isScreenReaderEnabled ? "_for_screen_reader" : "";
        const name = step.kind === "toString" ? `render_debug${reader}` : `render_concurrent${reader}`;
        code += `    let output = ${name}(${step.options.columns}, ${jsx(step.nodes)});\n    assert_eq!(output, ${rustString(step.output)});\n`;
        break;
      }
      case "renderToString":
        code += `    let output = render_plain(${jsx(step.nodes)}, ${step.options.columns});\n`;
        code += step.error === undefined ? `    assert_eq!(output.unwrap(), ${rustString(step.output)});\n` : `    assert_eq!(output.unwrap_err().to_string(), ${rustString(step.error)});\n`;
        break;
      case "render":
        if (code.includes("let app =")) throw new Unsupported("several apps");
        settle = (s) => (step.options.concurrent && s.hasYielded ? "    settle();\n" : "");
        code += `    let app = ${options(step.options)};\n    app.render(${jsx(step.nodes)});\n${settle(step)}    app.expect(${writes(step.writes)});\n`;
        break;
      case "rerender":
        code += `    app.render(${jsx(step.nodes)});\n${settle(step)}    app.expect(${writes(step.writes)});\n`;
        break;
      case "waitUntilRenderFlush":
        code += `    app.flush();\n    app.expect(${writes(step.writes)});\n`;
        break;
      case "resize":
        code += `    app.resize(${step.columns}, ${step.rows});\n    app.expect(${writes(step.writes)});\n`;
        break;
      case "end":
        code += `    app.expect(${writes(step.writes)});\n`;
        break;
      default:
        code += `    app.${step.kind === "cleanup" ? "unmount" : step.kind}();\n    app.expect(${writes(step.writes)});\n`;
    }
  }
  void test;
  return code;
};

rmSync(outDir, { recursive: true, force: true });
mkdirSync(outDir, { recursive: true });
const modules = [];
const skipped = {};
let count = 0;
for (const [file, tests] of Object.entries(linux)) {
  let code = "";
  const names = new Set();
  for (const [index, test] of tests.entries()) {
    const other = win32[file][index];
    const isLiveOnly = test.manual === "live app" || !test.manual;
    if (!isLiveOnly || !(other.manual === "live app" || !other.manual)) continue;
    try {
      const unix = body(test.steps);
      const windows = body(other.steps.map((s, i) => ({ ...s, waited: test.steps[i]?.waited ?? s.waited })));
      const name = testName(test.name, names);
      const emit = (cfg, code) => `\n/// ${test.name.replaceAll("\n", " ").replaceAll("\u001b", "ESC")}\n#[test]\n${cfg}fn ${name}() {\n${code}}\n`;
      code += unix === windows ? emit("", unix) : emit("#[cfg(not(windows))]\n", unix) + emit("#[cfg(windows)]\n", windows);
      count++;
    } catch (error) {
      if (!(error instanceof Unsupported)) throw error;
      (skipped[error.message] ??= []).push(`${file}: ${test.name}`);
    }
  }
  if (!code) continue;
  const module = file.replace(/\.tsx?$/, "").replaceAll("-", "_");
  modules.push(module);
  writeFileSync(join(outDir, `${module}.rs`), `// Generated by oracle/gen-render-tests.mjs from Ink's test/${file}. Do not edit.\n\nuse crate::support::*;\n${code}`);
}
writeFileSync(join(outDir, "mod.rs"), `//! Ink's tests that render something and compare the output. See oracle/gen-render-tests.mjs.\n\n${modules.map((m) => `mod ${m};`).join("\n")}\n`);
console.log(`${count} tests in ${modules.length} files`);
for (const [reason, tests] of Object.entries(skipped)) console.log(`${tests.length}\t${reason}\t${tests[0]}`);
