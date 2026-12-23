// Runs one of Ink's test files and records what it renders and what comes out, as JSON.
// Usage: node --import=tsx session-recorder.mjs <file>
//
// Every test becomes a list of steps: `render`, `rerender`, `unmount` and so on with their elements,
// each followed by what was written to stdout. Tests that need more than that are marked with `manual`.
import { registerHooks } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { inkRoot, load } from "./load.mjs";

const file = process.argv[2];
const src = (path) => pathToFileURL(join(inkRoot, "src", path)).href;
const state = (globalThis.__recorder = { tests: [], current: undefined });

const testStub = `
const recorder = globalThis.__recorder;
const queue = [];
const add = (skip) => (name, a, b) => queue.push({ name, run: typeof a === "function" ? a : b, skip: skip || Boolean(a?.skip) });
const test = Object.assign(add(false), { skip: add(true), todo: add(true), only: add(false) });
const hooks = { before: [], after: [], beforeEach: [], afterEach: [] };
const hook = (name) => (run) => hooks[name].push(run);
const [before, after, beforeEach, afterEach] = Object.keys(hooks).map(hook);
const describe = (_, run) => run();
import assert from "node:assert";
import { mock } from "node:test?real";
recorder.runAll = async () => {
  for (const run of hooks.before) await run();
  for (const { name, run, skip } of queue) {
    const record = { name, steps: [] };
    recorder.tests.push(record);
    if (/\\bconsole\\./.test(run)) record.manual = "uses the console";
    if (skip) { record.manual = "skipped upstream"; continue; }
    recorder.current = record;
    const cleanup = [];
    const context = { assert: { ...assert, snapshot() { record.manual = "snapshot" } }, after: (f) => cleanup.push(f), name, mock, diagnostic() {}, skip() { record.manual = "skipped upstream" }, test: async (_, f) => f(context) };
    try {
      for (const f of hooks.beforeEach) await f(context);
      await Promise.race([run(context), new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), 4000))]);
    } catch (error) {
      record.manual = "fails here: " + String(error?.message).split("\\n")[0];
    }
    recorder.finish(record);
    for (const f of cleanup.reverse()) { try { await f(); } catch {} }
    for (const f of hooks.afterEach) await f(context);
  }
  recorder.current = undefined;
};
export { test, test as it, before, after, beforeEach, afterEach, describe, mock };
export default test;`;

const wrapper = (path) => `
import * as real from ${JSON.stringify(`${src(path)}?real`)};
export * from ${JSON.stringify(`${src(path)}?real`)};
const recorder = globalThis.__recorder;
export const render = (node, options) => recorder.wrapRender(real.render, node, options);
export const renderToString = (node, options) => recorder.wrapRenderToString(real.renderToString, node, options);`;

/** Internal functions that Ink's tests call directly. */
const FUNCTIONS = {
  "ansi-tokenizer": ["tokenizeAnsi"],
  "sanitize-ansi": ["default"],
  "parse-keypress": ["default"],
  "input-parser": ["createInputParser", "isCompleteControlSequence"],
  "line-update": ["default"],
  "log-update": ["default"],
  "cursor-helpers": ["cursorPositionChanged", "buildCursorSuffix", "buildReturnToBottom", "buildCursorOnlySequence", "buildReturnToBottomPrefix", "buildEraseFrame"],
  colorize: ["default"],
  "wrap-text": ["default"],
  "measure-text": ["default"],
  "write-synchronized": ["shouldSynchronize"],
};
const functionWrapper = (module) => `
import * as real from ${JSON.stringify(`${src(`${module}.ts`)}?real`)};
export * from ${JSON.stringify(`${src(`${module}.ts`)}?real`)};
const wrap = (name) => globalThis.__recorder.wrapFunction(${JSON.stringify(module)}, name, real[name]);
${FUNCTIONS[module].map((name) => (name === "default" ? 'export default wrap("default");' : `export const ${name} = wrap("${name}");`)).join("\n")}`;

const dataUrl = (code) => `data:text/javascript,${encodeURIComponent(code)}`;
registerHooks({
  resolve(specifier, context, next) {
    if (specifier === "node:test") return { url: dataUrl(testStub), shortCircuit: true };
    if (specifier === "node:test?real") return { url: "node:test", shortCircuit: true };
    const fromTests = context.parentURL?.includes("/ink/test/");
    if (fromTests && /src\/index\.(js|ts)$/.test(specifier)) return { url: dataUrl(wrapper("index.ts")), shortCircuit: true };
    const module = fromTests && /src\/([\w-]+)\.js$/.exec(specifier)?.[1];
    if (FUNCTIONS[module]) return { url: dataUrl(functionWrapper(module)), shortCircuit: true };
    if (specifier.endsWith("?real")) return { ...next(specifier.slice(0, -5), context), shortCircuit: true };
    return next(specifier, context);
  },
});

const React = (await load("react")).default;
const { default: chalk } = await load("chalk");
// Ink clears full screens differently on Windows, which it finds out about when it is loaded.
const { platform } = process;
const setPlatform = (value) => Object.defineProperty(process, "platform", { value });
setPlatform(process.env.RECORD_PLATFORM ?? platform);
const ink = await import(src("index.ts"));
setPlatform(platform);
const builtins = new Map(["Box", "Text", "Static", "Transform", "Newline", "Spacer"].map((name) => [ink[name], name]));

class Manual extends Error {}
const manual = (reason) => {
  throw new Manual(reason);
};

/** Describe an element so that it can be written down as `jsx!`. Function components are called. */
const describeNode = (node) => {
  if (node === null || node === undefined || typeof node === "boolean") return [];
  if (typeof node === "string") return [{ text: node }];
  if (typeof node === "number") return [{ number: node }];
  if (Array.isArray(node)) return node.flatMap(describeNode);
  if (!React.isValidElement(node)) return manual(`child of type ${typeof node}`);
  const { type, key } = node;
  const { children, ...props } = node.props;
  const keyed = key === null ? {} : { key };
  if (type === React.Fragment) return [{ tag: "", ...keyed, props: {}, children: describeNode(children) }];
  const tag = builtins.get(type);
  if (tag) {
    if (tag === "Static") {
      const items = props.items.map((item, index) => describeNode(children(item, index)));
      const { items: _, ...rest } = props;
      return [{ tag, ...keyed, props: describeProps(rest), items }];
    }
    return [{ tag, ...keyed, props: describeProps(props), children: describeNode(children) }];
  }
  if (typeof type !== "function" || type.prototype?.isReactComponent) return manual("other component type");
  let result;
  const original = console.error;
  try {
    console.error = () => {};
    result = type(node.props);
  } catch {
    return manual(`component ${type.name || "?"} uses hooks`);
  } finally {
    console.error = original;
  }
  if (typeof result?.then === "function") return manual("async component");
  return describeNode(result);
};

const describeProps = (props) => {
  const described = {};
  for (const [name, value] of Object.entries(props)) {
    if (value === undefined) continue;
    if (name === "ref") return manual("ref");
    if (typeof value === "function") return manual(`function prop ${name}`);
    if (typeof value === "number" && !Number.isFinite(value)) described[name] = { special: String(value) };
    else described[name] = value;
  }
  return described;
};

const streams = new Map();
const step = (kind, node, details = {}) => {
  const { current } = state;
  if (!current) return;
  // Concurrent renders finish after the call, but before the test goes on.
  const previous = current.steps.at(-1);
  if (previous) previous.wasAwaited = Boolean(previous.hasYielded);
  if (current.isConcurrent && previous?.hasYielded && current.stdout) {
    const early = previous.writes;
    collect(current.stdout, previous);
    previous.writes.unshift(...early);
  }
  const now = performance.now();
  const record = { kind, level: chalk.level, waited: Math.round(now - (current.last ?? now)), ...details };
  current.last = now;
  if (node !== undefined) {
    try {
      record.nodes = describeNode(node);
    } catch (error) {
      if (!(error instanceof Manual)) throw error;
      current.manual ??= error.message;
    }
  }
  current.steps.push(record);
  // Tells apart steps that follow each other directly from ones after an `await`.
  setImmediate(() => (record.hasYielded = true));
  return record;
};

/** Note what a stream got since the last step. */
const collect = (stdout, record) => {
  if (!record) return;
  const all = (stdout.write?.args ?? []).map((args) => args[0]);
  // Empty writes only wait for the ones before.
  record.writes = all.slice(streams.get(stdout) ?? 0).filter((data) => data !== "");
  streams.set(stdout, all.length);
  if (state.current) {
    state.current.last = performance.now();
    state.current.stdout = stdout;
  }
};

const plain = (value) => {
  if (value instanceof Uint8Array) return { bytes: [...value] };
  return value === undefined ? null : value;
};
let objects = 0;
state.wrapFunction = (module, name, real) => {
  const call = (name, run, target) => (...args) => {
    const record = step("call", undefined, { module, name, target, args: args.map(plain) });
    let result;
    try {
      result = run(...args);
    } catch (error) {
      if (state.current) state.current.manual ??= `${name} throws`;
      throw error;
    }
    if (record) record.result = plain(result);
    return result;
  };
  if (module === "log-update") {
    return {
      create(stream, options = {}) {
        const target = objects++;
        const record = step("call", undefined, { module, name: "create", target, args: [{ columns: stream.columns, isTTY: Boolean(stream.isTTY) }, options] });
        collect(stream, record);
        const update = real.create(stream, options);
        const method = (name, run) => (...args) => {
          // Tests change the stream's size in between.
          const record = step("call", undefined, { module, name, target, columns: stream.columns, args: args.map(plain) });
          const result = run(...args);
          if (record) record.result = plain(result);
          collect(stream, record);
          return result;
        };
        return Object.assign(method("render", update), Object.fromEntries(Object.entries(update).map(([name, run]) => [name, method(name, run)])));
      },
    };
  }
  if (name === "createInputParser") {
    return () => {
      const target = objects++;
      step("call", undefined, { module, name: "create", target, args: [] });
      return Object.fromEntries(Object.entries(real()).map(([name, run]) => [name, call(name, run, target)]));
    };
  }
  if (module === "write-synchronized") return (stream, isInteractive) => call(name, () => real(stream, isInteractive))({ isTTY: Boolean(stream.isTTY) }, isInteractive);
  return call(name, real);
};

/** Frames can still come after the last step. */
state.finish = (record) => {
  if (record.stdout && record.steps.some((s) => s.kind === "render")) collect(record.stdout, step("end"));
  delete record.isConcurrent;
  delete record.stdout;
  delete record.last;
};

const plainOptions = ({ stdout, stdin, stderr, ...options } = {}) => {
  const { current } = state;
  const plain = { columns: stdout?.columns, rows: stdout?.rows, isTTY: stdout?.isTTY };
  if (stdin && current) current.manual ??= "custom stdin";
  if (stderr && current) current.manual ??= "custom stderr";
  for (const [name, value] of Object.entries(options)) {
    if (typeof value === "function" || typeof value === "object") {
      if (current) current.manual ??= `option ${name}`;
    } else if (value !== undefined) plain[name] = value;
  }
  return plain;
};

state.wrapRender = (render, node, options) => {
  const { current } = state;
  const stdout = options?.stdout;
  if (!stdout?.write?.args) {
    if (current) current.manual ??= "own stdout";
    return render(node, options);
  }
  if (new Error().stack.includes("render-to-string.ts")) {
    const isAsync = Boolean(options.concurrent);
    const record = step(isAsync ? "toStringAsync" : "toString", node, { options: plainOptions(options) });
    const instance = render(node, options);
    // Asynchronous rendering is done once the test goes on.
    if (record) Object.defineProperty(record, "output", { enumerable: true, get: () => stdout.get() });
    return instance;
  }
  // Would be the size of whatever terminal this runs in.
  stdout.rows ??= 24;
  const record = step("render", node, { options: plainOptions(options) });
  if (current && options.concurrent) current.isConcurrent = true;
  const { emit } = stdout;
  stdout.emit = (name, ...args) => {
    const record = name === "resize" ? step("resize", undefined, { columns: stdout.columns, rows: stdout.rows }) : undefined;
    const result = emit.call(stdout, name, ...args);
    collect(stdout, record);
    return result;
  };
  const instance = render(node, options);
  collect(stdout, record);
  const wrap = (kind, run) => (...args) => {
    const record = step(kind, kind === "rerender" ? args[0] : undefined);
    const result = run(...args);
    collect(stdout, record);
    return result;
  };
  return {
    ...instance,
    rerender: wrap("rerender", instance.rerender),
    unmount: wrap("unmount", instance.unmount),
    clear: wrap("clear", instance.clear),
    async waitUntilRenderFlush() {
      const record = step("waitUntilRenderFlush");
      await instance.waitUntilRenderFlush();
      collect(stdout, record);
    },
    cleanup: wrap("cleanup", instance.cleanup),
  };
};

state.wrapRenderToString = (renderToString, node, options) => {
  const record = step("renderToString", node, { options: { columns: options?.columns ?? 80 } });
  try {
    const output = renderToString(node, options);
    if (record) record.output = output;
    return output;
  } catch (error) {
    if (record) record.error = String(error?.message);
    throw error;
  }
};

await import(pathToFileURL(join(inkRoot, "test", file)));
await state.runAll();
const known = new Set(["toString", "toStringAsync", "renderToString", "call"]);
for (const test of state.tests) {
  if (test.steps.length > 300) {
    test.manual = "many calls";
    test.steps = [];
  }
  if (!test.manual && test.steps.length === 0) test.manual = "renders nothing";
  if (!test.manual && test.steps.some((s) => !known.has(s.kind))) test.manual = "live app";
}
process.stdout.write(`\n@@${JSON.stringify(state.tests)}`, () => process.exit(0));
