// Turns recorded sessions into Rust tests: crates/ink-tui-rs/tests/ink/recorded/*.rs.
// Run record-sessions.mjs first.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { rustString, testName } from "./rust.mjs";

const { win32, linux } = JSON.parse(readFileSync(join(import.meta.dirname, ".upstream", "sessions.json"), "utf8"));
const outDir = join(import.meta.dirname, "../crates/ink-tui-rs/tests/ink/recorded");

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

// ── Function calls ──────────────────────────────────────────────────

const KEY_FIELDS = { super: "super_", capsLock: "caps_lock", numLock: "num_lock", eventType: "event_type", isKittyProtocol: "is_kitty_protocol", isPrintable: "is_printable" };
const option = (value, write = rustString) => (value === null || value === undefined ? "None" : `Some(${write(value)})`);
const position = (value) => option(value, ({ x, y }) => `CursorPosition { x: ${x}, y: ${y} }`);
const text = (value) => {
  if (typeof value !== "string") throw new Unsupported("bytes as input");
  if (!value.isWellFormed()) throw new Unsupported("half of a surrogate pair");
  return rustString(value);
};
const upper = (value) => value.replace(/(^|-)(\w)/g, (_, dash, c) => c.toUpperCase());

const call = ({ module, name, target, args, result, writes: written, columns }) => {
  const [a, b, c] = args;
  const check = (actual, expected) => (typeof expected === "boolean" ? `    assert!(${expected ? "" : "!"}${actual});\n` : `    assert_eq!(${actual}, ${expected});\n`);
  switch (`${module}.${name}`) {
    case "sanitize-ansi.default":
      return check(`sanitize_ansi(${text(a)})`, text(result));
    case "ansi-tokenizer.tokenizeAnsi": {
      const token = (t) => {
        if (t.type === "csi") return `AnsiToken::Csi { value: ${text(t.value)}, parameters: ${text(t.parameterString)}, intermediates: ${text(t.intermediateString)}, final_char: '${t.finalCharacter}' }`;
        if (t.type === "esc") return `AnsiToken::Esc { value: ${text(t.value)}, intermediates: ${text(t.intermediateString)}, final_char: '${t.finalCharacter.replace("\\", "\\\\")}' }`;
        return `AnsiToken::${upper(t.type)}(${text(t.value)})`;
      };
      return check(`tokenize_ansi(${text(a)})`, `[${result.map(token).join(", ")}]`);
    }
    case "parse-keypress.default": {
      const fields = Object.entries(result).filter(([k, v]) => v !== undefined && v !== false && k !== "raw" && v !== "").map(([k, v]) => {
        if (k === "eventType") return `event_type: Some(KeyEventType::${upper(v)})`;
        if (k === "name") return `name: ${text(v)}.into()`;
        if (k === "sequence") return `sequence: ${text(v)}.into()`;
        if (k === "code" || k === "text") return `${k}: Some(${text(v)}.into())`;
        return `${KEY_FIELDS[k] ?? k}: ${v}`;
      });
      return check(`parse_keypress(${text(a)})`, `Keypress { ${[...fields, "..Default::default()"].join(", ")} }`);
    }
    case "input-parser.create":
      return `    let mut parser_${target} = InputParser::default();\n`;
    case "input-parser.push":
      return check(`parser_${target}.push(${text(a)})`, result.length ? `[${result.map((e) => (typeof e === "string" ? `key(${text(e)})` : `paste(${text(e.paste)})`)).join(", ")}]` : "[]");
    case "input-parser.hasPendingEscape":
      return check(`parser_${target}.has_pending_escape()`, result);
    case "input-parser.flushPendingEscape":
      return check(`parser_${target}.flush_pending_escape().as_deref()`, option(result, text));
    case "input-parser.reset":
      return `    parser_${target}.reset();\n`;
    case "input-parser.isCompleteControlSequence":
      return check(`is_complete_control_sequence(${text(a)})`, result);
    case "line-update.default":
      return check(`line_update(${text(a)}, ${text(b)}, ${Number.isFinite(c) ? `Some(${c})` : "None"})`, text(result));
    case "colorize.default":
      return check(`colorize(${text(a)}, Color::parse(${rustString(b ?? "")}), Layer::${upper(c)})`, text(result));
    case "wrap-text.default":
      return check(`&*wrap_text(&${text(a)}.into(), ${b === null ? "f64::NAN" : b.toFixed(1)}, TextWrap::parse(${rustString(c)}).unwrap())`, text(result));
    case "measure-text.default":
      return check(`measure_text(&${text(a)}.into())`, `TextSize { width: ${result.width}, height: ${result.height} }`);
    case "write-synchronized.shouldSynchronize":
      if (b === null) throw new Unsupported("CI detection inside of shouldSynchronize");
      return check(`should_synchronize(&*TestStdout::${a.isTTY ? "new" : "piped"}(80), ${b})`, result);
    case "cursor-helpers.cursorPositionChanged":
      return check(`has_moved(${position(a)}, ${position(b)})`, result);
    case "cursor-helpers.buildCursorSuffix":
      return check(`cursor_suffix(${a}, ${position(b)})`, text(result));
    case "cursor-helpers.buildReturnToBottom":
      return check(`return_to_bottom(${a}, ${position(b)})`, text(result));
    case "cursor-helpers.buildReturnToBottomPrefix":
      return check(`return_to_bottom_prefix(${a}, ${b}, ${position(c)})`, text(result));
    case "cursor-helpers.buildCursorOnlySequence":
      return check(`cursor_only_sequence(${a.cursorWasShown}, ${a.previousLineCount}, ${position(a.previousCursorPosition)}, ${position(a.cursorPosition)})`, text(result));
    case "cursor-helpers.buildEraseFrame":
      return check(`erase_frame(${a}, ${position(b)})`, text(result));
    case "log-update.create":
      return `    let log_${target} = Log::new(${a.columns ?? "None"}, ${a.isTTY}, ${Boolean(b.incremental)}, ${Boolean(b.showCursor)});\n`;
  }
  if (module !== "log-update") throw new Unsupported(`${module}.${name}`);
  const log = `log_${target}`;
  const size = `    ${log}.set_columns(${columns ?? "None"});\n`;
  const after = written.length || name === "render" ? `    ${log}.expect(${writes(written)});\n` : "";
  switch (name) {
    case "render":
      return size + check(`${log}.render(${text(a)})`, result) + after;
    case "sync":
      return `${size}    ${log}.sync(${text(a)});\n${after}`;
    case "setCursorPosition":
      return `    ${log}.set_cursor_position(${position(a)});\n`;
    case "isCursorDirty":
      return check(`${log}.is_cursor_dirty()`, result);
    case "willRender":
      return check(`${log}.will_render(${text(a)})`, result);
    case "getCursorPosition":
      return check(`${log}.cursor_position()`, position(result));
    default:
      return `    ${log}.${name}();\n${after}`;
  }
};

const body = (steps, test) => {
  let code = "";
  // Apps start out with all colors, but functions called directly don't.
  let level = steps.some((s) => s.module === "colorize") ? undefined : 3;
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
        settle = (s) => (step.options.concurrent && s.wasAwaited ? "    settle();\n" : "");
        code += `    let app = ${options(step.options)};\n    app.render(${jsx(step.nodes)});\n${settle(step)}    app.expect(${writes(step.writes)});\n`;
        break;
      case "rerender":
        code += `    app.render(${jsx(step.nodes)});\n${settle(step)}    app.expect(${writes(step.writes)});\n`;
        break;
      case "call":
        code += call(step);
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
  // Only mention the size where it changes.
  const sizes = {};
  return code.replace(/ {4}(log_\d+)\.set_columns\((.*)\);\n/g, (line, log, size) => {
    const isSame = (sizes[log] ?? size) === size;
    sizes[log] = size;
    return isSame ? "" : line;
  });
};

const imports = (source) => {
  const code = source.replace(/"(?:\\.|[^"\\])*"|fn \w+/gs, '""');
  const uses = (names) => new RegExp(`(^|[^\\w.:"])(${names})(?!\\w)`, "m").test(code);
  const internals = uses("key\\(|paste\\(\"|sanitize_ansi|tokenize_ansi|AnsiToken|parse_keypress|InputParser|is_complete_control_sequence|line_update|colorize|wrap_text|measure_text|should_synchronize|has_moved|cursor_suffix|return_to_bottom|return_to_bottom_prefix|cursor_only_sequence|erase_frame|Log");
  const support = uses("jsx|TestStdout|set_color_level|CursorPosition") && !(internals && !uses("jsx|TestStdout|set_color_level"));
  return [internals && "use crate::internals::*;\n", support && "use crate::support::*;\n"].filter(Boolean).join("");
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
      const emit = (code, suffix = "") => `\n/// ${test.name.replaceAll("\n", " ").replaceAll("\u001b", "ESC")}\n#[test]\nfn ${name}${suffix}() {\n${code}}\n`;
      code += emit(unix);
      if (unix !== windows) code += emit(`    use_windows();\n${windows}`, "_on_windows");
      count++;
    } catch (error) {
      if (!(error instanceof Unsupported)) throw error;
      (skipped[error.message] ??= []).push(`${file}: ${test.name}`);
    }
  }
  if (!code) continue;
  const module = file.replace(/\.tsx?$/, "").replaceAll("-", "_");
  modules.push(module);
  writeFileSync(join(outDir, `${module}.rs`), `// Generated by oracle/gen-tests.mjs from Ink's test/${file}. Do not edit.\n\n${imports(code)}\n${code}`);
}
writeFileSync(join(outDir, "mod.rs"), `//! Ink's tests that render something or call a function, and compare the result. See\n//! oracle/gen-tests.mjs.\n\n${modules.map((m) => `mod ${m};`).join("\n")}\n`);
console.log(`${count} tests in ${modules.length} files`);
for (const [reason, tests] of Object.entries(skipped)) console.log(`${tests.length}\t${reason}\t${tests[0]}`);
