// @ts-check
// A data series: what is plotted, how it looks, and its extras.

import { h } from "../dom.js";
import { invoke } from "../api.js";
import { app, columnOptions } from "../store.js";
import { section, prop, note, textInput, numberInput, slider, segmented, toggle, selectInput, columnPicker, colorInput } from "../controls.js";
import { binder, setter, patch, MARKERS, LINE_STYLES } from "./common.js";

export function seriesPanel(entry) {
  const b = binder();
  const kind = entry.kind;
  const all = columnOptions();
  const numeric = columnOptions({ numericOnly: true });
  const field = (key, make) => b.bind(make(setter(key)), (e) => e[key]);

  const type = segmented([
    { value: "line", label: "Line" },
    { value: "scatter", label: "Scatter" },
    { value: "histogram", label: "Histogram" },
  ], kind, setter("kind"));
  b.bind(type, (e) => e.kind);

  const data = [
    prop("Type", type.el),
    prop(kind === "histogram" ? "Values" : "Y", field("yData", (set) => columnPicker({ options: all, value: entry.yData, onChange: set }))),
    kind === "histogram" ? null : prop("X", field("xData", (set) => columnPicker({ options: all, value: entry.xData, onChange: set }))),
    kind === "histogram" ? null : prop("Axis", field("useRightAxis", (set) => segmented([{ value: false, label: "Left" }, { value: true, label: "Right" }], false, set))),
    prop("Legend", field("legendLabel", (set) => textInput({ placeholder: "Automatic", onCommit: set }))),
  ];

  const color = field("color", (set) => colorInput({ value: entry.color, autoColor: app.view.swatches[entry.id], onChange: set }));
  const opacity = prop("Opacity", field("alpha", (set) => slider({ min: 0.05, max: 1, step: 0.05, decimals: 2, value: entry.alpha, onCommit: set })));
  const layer = prop("Layer", field("zorder", (set) => numberInput({ min: 0, max: 20, step: 1, decimals: 1, onCommit: set })), { tip: "Higher layers draw in front" });
  const outline = prop("Outline", field("markerEdge", (set) => toggle("", true, set)));
  let style;
  if (kind === "line") {
    style = [
      prop("Colour", color),
      prop("Line", field("linestyle", (set) => segmented(LINE_STYLES, entry.linestyle, set))),
      prop("Width", field("linewidth", (set) => slider({ min: 0.5, max: 6, step: 0.25, decimals: 2, value: entry.linewidth, onCommit: set }))),
      prop("Markers", field("marker", (set) => selectInput(MARKERS, entry.marker, set))),
      outline, opacity, layer,
    ];
  } else if (kind === "scatter") {
    style = [
      prop("Colour", color),
      prop("Marker", field("marker", (set) => selectInput(MARKERS.slice(1), entry.marker || "o", set))),
      prop("Size", field("scatterSize", (set) => slider({ min: 10, max: 500, step: 5, value: entry.scatterSize, onCommit: set }))),
      outline, opacity, layer,
    ];
  } else {
    style = [
      prop("Colour", color),
      prop("Bins", field("bins", (set) => slider({ min: 2, max: 200, step: 1, value: entry.bins, onCommit: set }))),
      outline, opacity, layer,
    ];
  }

  const sections = [section("Data", data), section("Style", style)];

  // An optional column (error bars, colour scale) is "on" when set.
  const optionalColumn = (title, key, label) => {
    const on = toggle("", entry[key] !== null, (v) => patch((e) => void (e[key] = v ? numeric.find((o) => o.value[0] === e.yData?.[0])?.value || numeric[0]?.value || null : null)));
    const picker = columnPicker({ options: numeric, value: entry[key], onChange: setter(key) });
    const row = prop(label, picker.el);
    b.on((e) => {
      on.set(e[key] !== null);
      picker.set(e[key]);
      row.classList.toggle("disabled", e[key] === null);
    });
    return section(title, [prop("Show", on.el), row], { open: entry[key] !== null });
  };
  if (kind !== "histogram") sections.push(optionalColumn("Error bars", "errData", "± column"));
  if (kind === "scatter") sections.push(optionalColumn("Colour by column", "colorByCol", "Column"));
  if (kind === "line") {
    const win = prop("Window", field("smoothWindow", (set) => numberInput({ min: 2, max: 500, step: 1, decimals: 0, unit: "pts", onCommit: set })));
    b.on((e) => win.classList.toggle("disabled", !e.smoothing));
    sections.push(section("Rolling average", [prop("Show", field("smoothing", (set) => toggle("", false, set))), win], { open: entry.smoothing }));
  }

  const filterNote = note("");
  const checkFilter = async (text) => {
    try {
      await invoke("checkFilter", { filter: text });
      filterNote.className = "note";
      filterNote.textContent = text.trim() ? "Only matching rows are plotted." : "Use x and y, e.g.  y > 0 and x < 5";
    } catch (e) {
      filterNote.className = "note error";
      filterNote.textContent = String(e);
    }
  };
  const filter = textInput({ value: entry.filterExpr, placeholder: "y > 0 and x < 5", mono: true, onCommit: setter("filterExpr") });
  filter.el.addEventListener("input", () => checkFilter(/** @type {HTMLInputElement} */ (filter.el).value));
  b.on((e) => filter.set(e.filterExpr));
  checkFilter(entry.filterExpr);
  sections.push(section("Row filter", [filter.el, filterNote], { open: !!entry.filterExpr }));

  return { el: h("div", {}, sections), update: b.update, structure: (e) => e.kind + JSON.stringify(app.view.files.map((f) => f.columns.length)) };
}
