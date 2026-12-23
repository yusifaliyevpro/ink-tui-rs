// Records the steps that build and lay out Yoga trees, together with the layouts that came out.
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { join } from "node:path";
import { load } from "./load.mjs";

export const Yoga = (await load("yoga-layout")).default;

// Yoga measures text with this function in its tests. Its file imports the unbuilt package, so only the body is used.
const utils = readFileSync(join(import.meta.dirname, ".upstream/yoga/javascript/tests/tools/utils.ts"), "utf8");
const body = stripTypeScriptTypes(utils.replace(/^import.*$/m, "").replace("export ", ""));
const measureWords = new Function("MeasureMode", body + "; return instrinsicSizeMeasureFunc;")({
  Undefined: Yoga.MEASURE_MODE_UNDEFINED,
  Exactly: Yoga.MEASURE_MODE_EXACTLY,
  AtMost: Yoga.MEASURE_MODE_AT_MOST,
});

const setters = Object.getOwnPropertyNames(Object.getPrototypeOf(Yoga.Node.create())).filter((n) => /^set/.test(n) && !/Func|Context|Baseline|Always/.test(n));
const plain = (value) => (value === undefined || Number.isNaN(value) ? null : value);

/** A recording is a list of nodes and `[node, method, ...arguments]` steps. */
export class Recording {
  nodes = [];
  steps = [];

  createNode() {
    const recording = this;
    const real = Yoga.Node.create();
    const id = this.nodes.push(real) - 1;
    const node = { id, real, children: [] };
    for (const name of setters) {
      node[name] = (...args) => {
        recording.steps.push([id, name, ...args.map(plain)]);
        real[name](...args);
      };
    }
    node.setText = (text) => {
      recording.steps.push([id, "setText", text]);
      real.setMeasureFunc(measureWords.bind(text));
    };
    node.setMeasureFunc = (measure) => node.setText(measure.text);
    node.insertChild = (child, index) => {
      recording.steps.push([id, "insertChild", child.id, index]);
      node.children.splice(index, 0, child);
      real.insertChild(child.real, index);
    };
    node.removeChild = (child) => {
      recording.steps.push([id, "removeChild", child.id]);
      node.children.splice(node.children.indexOf(child), 1);
      real.removeChild(child.real);
    };
    node.calculateLayout = (width, height, direction) => {
      recording.steps.push([id, "calculateLayout", plain(width), plain(height), direction]);
      real.calculateLayout(width, height, direction);
      recording.steps.push([id, "expectLayout", ...node.layouts()]);
    };
    node.layouts = () => {
      const { left, top, width, height } = real.getComputedLayout();
      return [[id, left, top, width, height], ...node.children.flatMap((child) => child.layouts())];
    };
    for (const name of ["Left", "Top", "Width", "Height"]) node[`getComputed${name}`] = () => ({ id, name, value: real[`getComputed${name}`]() });
    node.freeRecursive = () => {};
    return node;
  }

  free() {
    for (const node of this.nodes) node.free();
  }

  toJSON() {
    return { nodes: this.nodes.length, steps: this.steps };
  }
}
