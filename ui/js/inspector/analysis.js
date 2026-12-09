// @ts-check
// Curve fits and comparisons.

import { h, setChildren, fmtG } from "../dom.js";
import { invoke } from "../api.js";
import { app, columnOptions } from "../store.js";
import { section, prop, note, textInput, numberInput, segmented, toggle, selectInput, columnPicker, colorInput } from "../controls.js";
import { binder, setter, patch, orderRow } from "./common.js";
import { columnRef, insertSnippet } from "../formula.js";

const FUNCTIONS = ["exp", "log", "sqrt", "sin", "cos", "tan", "abs", "log10", "arctan", "sinh", "cosh", "tanh", "floor", "ceil", "mean"];
const OPERATORS = [["+", " + "], ["−", " - "], ["×", " * "], ["÷", " / "], ["xⁿ", "**"], ["(", "("], [")", ")"], ["π", "pi"]];

export function fitPanel(entry) {
  const b = binder();
  const numeric = columnOptions({ numericOnly: true });
  const field = (key, make) => b.bind(make(setter(key)), (e) => e[key]);
  const columns = app.view.fits[entry.id]?.columns || [];

  const model = textInput({ value: entry.model, placeholder: "a * exp(-b * x) + c", mono: true, onCommit: setter("model") });
  b.on((e) => model.set(e.model));
  const modelInput = /** @type {HTMLInputElement} */ (model.el);
  const insert = (s, back = 0) => insertSnippet(modelInput, s, back);
  const params = note("");
  const check = async () => {
    const text = modelInput.value.trim();
    if (!text) {
      params.className = "note";
      params.textContent = "Write y in terms of x and free parameters (any names: a, b, tau…).";
      return;
    }
    try {
      const r = await invoke("checkModel", { model: text, columns });
      params.className = r.params.length ? "note ok" : "note warn";
      params.textContent = r.params.length
        ? `Fits ${r.params.join(", ")}${r.columnsUsed.length ? ` · uses ${r.columnsUsed.join(", ")}` : ""}`
        : "No free parameters yet — add names like a, b, c.";
    } catch (e) {
      params.className = "note error";
      params.textContent = String(e);
    }
  };
  modelInput.addEventListener("input", check);
  check();

  const chips = h("div", { class: "chips" },
    ["x", ...columns].map((c) => h("button", { class: "chip", onclick: () => insert(c === "x" ? "x" : columnRef(c)) }, c)),
    OPERATORS.map(([l, s]) => h("button", { class: "chip", onclick: () => insert(s) }, l)));
  const fns = h("div", { class: "fnGrid" }, FUNCTIONS.map((f) => h("button", { onclick: () => insert(`${f}()`, 1) }, f)));
  // Commit snippets typed via the palette once focus leaves the field.
  modelInput.addEventListener("blur", () => modelInput.dispatchEvent(new Event("change")));

  const result = h("div", { style: { display: "flex", flexDirection: "column", gap: "8px" } });
  b.on((e, v) => {
    const fv = v.fits[e.id];
    if (!fv?.result) {
      setChildren(result, note(fv?.error || "Pick X and Y and write a model.", fv?.error && e.model ? "error" : ""));
      return;
    }
    const r = fv.result;
    setChildren(result,
      h("div", { class: "row" }, h("span", { class: "note ok", style: { fontSize: "12.5px", fontWeight: 600 } }, "Converged"), h("span", { class: "grow" }), h("span", { class: "mono" }, `R² = ${Number.isFinite(r.r2) ? r.r2.toFixed(5) : "nan"}`)),
      r.warning ? note(r.warning, "warn") : null,
      h("div", { class: "results" },
        h("span", { class: "head" }, "Parameter"), h("span", { class: "head" }, "Value"), h("span", { class: "head" }, "± 1σ"),
        r.paramNames.map((n, i) => [h("b", {}, n), h("span", { class: "mono" }, fmtG(r.popt[i], 6)), h("span", { class: "mono dim" }, Number.isFinite(r.perr[i]) ? fmtG(r.perr[i], 3) : "—")])),
      h("div", { class: "equation" }, `y = ${r.equation}`));
  });

  const sections = [
    section("Data", [
      prop("X", field("xData", (set) => columnPicker({ options: numeric, value: entry.xData, allowNone: "(none)", onChange: set }))),
      prop("Y", field("yData", (set) => columnPicker({ options: numeric, value: entry.yData, allowNone: "(none)", onChange: set }))),
    ]),
    section("Model", [
      h("div", { class: "row" }, h("span", { class: "mono dim" }, "y ="), h("div", { class: "grow" }, model.el)),
      params,
      chips,
      fns,
      prop("Initial guesses", field("p0", (set) => textInput({ placeholder: "optional: 1, 0.5, 0", mono: true, onCommit: set })), { tip: "One per parameter, in the order listed above" }),
    ]),
    section("Result", [result]),
    section("On the figure", [
      prop("Show curve", field("overlay", (set) => toggle("", true, set))),
      prop("Equation", field("showEq", (set) => toggle("In the legend", true, set))),
      prop("Colour", field("color", (set) => colorInput({ value: entry.color, onChange: set }))),
      orderRow(b, "fit"),
    ]),
  ];
  return { el: h("div", {}, sections), update: b.update, structure: () => JSON.stringify([app.view.fits[entry.id]?.columns || [], app.view.files.map((f) => f.columns.length)]) };
}

const METRICS = [["RMSD", "Root-mean-square deviation"], ["MAE", "Mean absolute error"], ["MSE", "Mean squared error"]];

export function comparisonPanel(entry) {
  const b = binder();
  const numeric = columnOptions({ numericOnly: true });
  const field = (key, make) => b.bind(make(setter(key)), (e) => e[key]);
  const count = note("");
  b.on((e, v) => {
    const m = v.comparisons[e.id];
    count.textContent = m ? `${m.n.toLocaleString()} paired values` : "Pick two numeric columns with the same number of rows.";
  });

  const setMetric = (key, change) => patch((e) => change(e.metrics[key]), { coalesce: `cmp:${entry.id}:${key}` });
  const metricBlocks = METRICS.map(([key, help]) => {
    const value = h("span", { class: "value" });
    const add = toggle("On figure", entry.metrics[key].add, (v) => setMetric(key, (m) => void (m.add = v)));
    const s = entry.metrics[key].settings;
    const set = (k) => (v) => setMetric(key, (m) => void (m.settings[k] = v));
    const style = section(`${key} label`, [
      prop("Decimals", numberInput({ value: s.decimals, min: 0, max: 10, step: 1, decimals: 0, onCommit: set("decimals") }).el),
      prop("Unit", textInput({ value: s.unit, placeholder: "none", onCommit: set("unit") }).el),
      prop("Position", h("div", { class: "pair" }, numberInput({ value: s.x, min: 0, max: 1, step: 0.01, decimals: 3, unit: "x", onCommit: set("x") }).el, numberInput({ value: s.y, min: 0, max: 1, step: 0.01, decimals: 3, unit: "y", onCommit: set("y") }).el)),
      prop("Size", numberInput({ value: s.fontSize, min: 6, max: 48, step: 1, decimals: 0, unit: "pt", onCommit: set("fontSize") }).el),
      prop("Weight", segmented([{ value: "normal", label: "Regular" }, { value: "bold", label: "Bold" }], s.fontWeight, set("fontWeight")).el),
      prop("Colour", colorInput({ value: s.color, allowAuto: false, onChange: set("color") }).el),
      prop("Align", selectInput([["left", "Left"], ["center", "Centre"], ["right", "Right"]].map(([v, l]) => ({ value: v, label: l })), s.ha, set("ha")).el),
    ], { open: false });
    b.on((e, v) => {
      const m = v.comparisons[e.id];
      const st = e.metrics[key].settings;
      value.textContent = m ? m[key].toFixed(Math.round(st.decimals)) + (st.unit ? ` ${st.unit}` : "") : "—";
      add.set(e.metrics[key].add);
    });
    return h("div", {}, h("div", { class: "metric", "data-tip": help }, h("b", {}, key), value, add.el), style);
  });

  return {
    el: h("div", {},
      section("Columns", [
        prop("Reference", field("refData", (set) => columnPicker({ options: numeric, value: entry.refData, allowNone: "(none)", onChange: set }))),
        prop("Compare", field("cmpData", (set) => columnPicker({ options: numeric, value: entry.cmpData, allowNone: "(none)", onChange: set }))),
        count,
      ]),
      section("Metrics", [...metricBlocks, orderRow(b, "comparison")])),
    update: b.update,
    structure: () => JSON.stringify(app.view.files.map((f) => f.columns.length)),
  };
}
