// @ts-check
// One panel: its labels, axes, type sizes, legend, aspect and label.

import { h } from "../dom.js";
import { app, edit, panelSettings, panelLetter } from "../store.js";
import { section, prop, note, textInput, numberInput, slider, segmented, toggle, selectInput, button } from "../controls.js";
import { binder, setter } from "./common.js";
import { run } from "../commands.js";

const LEGEND_POSITIONS = ["best", "upper right", "upper left", "lower left", "lower right", "center", "upper center", "lower center"];

export function panelPanel(entry) {
  const id = entry.id;
  const b = binder();
  const withPanel = (fn) => edit((d) => {
    const p = d.panels.find((x) => x.id === id);
    if (!p) return false;
    return fn(p, d);
  }, { force: true });
  const ui = (key, make) => b.bind(make(setter(key)), (u) => u[key]);
  const text = (key, placeholder) => ui(key, (set) => textInput({ placeholder, onCommit: set }));
  const range = (minKey, maxKey) => h("div", { class: "pair" }, text(minKey, "auto"), text(maxKey, "auto"));
  const size = (key, min, max) => ui(key, (set) => slider({ min, max, value: min, onCommit: set }));
  const scale = (key) => ui(key, (set) => segmented([{ value: false, label: "Linear" }, { value: true, label: "Log" }], false, set));

  const legendPos = selectInput(LEGEND_POSITIONS.map((p) => ({ value: p, label: p === "best" ? "Automatic (clear of data)" : p[0].toUpperCase() + p.slice(1) })), "best", (v) => withPanel((p) => {
    p.legend.position = v;
    p.legend.at = null;
  }));
  const customLegend = h("div", { class: "row" }, note("Placed by hand on the figure."), button("Reset", () => withPanel((p) => void (p.legend.at = null)), { cls: "small" }));

  // Aspect: automatic, equal units, or a fixed box ratio.
  const aspect = segmented([{ value: "auto", label: "Auto" }, { value: "equal", label: "Equal" }, { value: "box", label: "Box" }], "auto", (v) => withPanel((p) => {
    p.axes.equalAspect = v === "equal";
    p.axes.boxAspect = v === "box";
  }));
  const boxRow = prop("Width : height", h("div", { class: "pair" }, ui("boxAspectW", (set) => numberInput({ min: 0.1, max: 20, step: 0.1, decimals: 2, onCommit: set })), ui("boxAspectH", (set) => numberInput({ min: 0.1, max: 20, step: 0.1, decimals: 2, onCommit: set }))));

  // The panel's label: automatic (its letter), its own text, or none.
  const labelMode = segmented([{ value: "auto", label: "Auto" }, { value: "custom", label: "Custom" }, { value: "none", label: "None" }], "auto", (v) => withPanel((p) => {
    p.label = v === "auto" ? null : v === "none" ? " " : p.label?.trim() || "(x)";
  }));
  const labelText = textInput({ placeholder: "(a)", onCommit: (v) => withPanel((p) => void (p.label = v.trim() ? v : null)) });
  const labelRow = prop("Text", labelText.el);

  b.on((u, view) => {
    const p = view.doc.panels.find((x) => x.id === id);
    legendPos.set(u.legendPos);
    customLegend.classList.toggle("hidden", !p?.legend.at);
    aspect.set(u.boxAspect ? "box" : u.equalAspect ? "equal" : "auto");
    boxRow.classList.toggle("hidden", !u.boxAspect);
    const own = p?.label;
    const mode = own == null ? "auto" : own.trim() ? "custom" : "none";
    labelMode.set(mode);
    labelText.set(mode === "custom" ? own : "");
    labelRow.classList.toggle("hidden", mode !== "custom");
  });

  const cells = app.view.doc.panels.filter((p) => p.place.type === "cell");
  const several = cells.length > 1;
  const auto = several ? panelLetter(app.view.doc, cells.sort((a, c) => a.place.row - c.place.row || a.place.col - c.place.col).findIndex((p) => p.id === id)) : "";

  const el = h("div", {},
    section("Labels", [
      prop("Title", text("title", "Automatic")),
      prop("X label", text("xLabel", "Automatic")),
      prop("Y label", text("yLabel", "Automatic")),
      note("Type #none to hide one. Math works: m$^2$, $\\mu$s, $x_{max}$."),
    ]),
    section("Axes", [
      prop("X range", range("xMin", "xMax")),
      prop("Y range", range("yMin", "yMax")),
      prop("X scale", scale("xLog")),
      prop("Y scale", scale("yLog")),
      prop("Reverse", h("div", { class: "row" }, ui("reverseX", (set) => toggle("X", false, set)), ui("reverseY", (set) => toggle("Y", false, set)))),
      prop("X ticks", size("xTickCount", 2, 30)),
      prop("Y ticks", size("yTickCount", 2, 30)),
      prop("Grid", ui("showGrid", (set) => toggle("", false, set))),
    ]),
    section("Type sizes", [
      prop("Title", size("titleSize", 6, 48)),
      prop("Axis labels", size("axisLabelSize", 6, 40)),
      prop("X tick labels", size("xTickSize", 6, 24)),
      prop("Y tick labels", size("yTickSize", 6, 24)),
    ]),
    section("Legend", [
      prop("Show", ui("showLegend", (set) => toggle("", true, set))),
      prop("Frame", ui("legendFrame", (set) => toggle("", true, set))),
      prop("Position", legendPos.el),
      customLegend,
      prop("Text size", size("legendSize", 6, 32)),
    ]),
    section("Aspect", [prop("Shape", aspect.el), boxRow]),
    several || entry.place.type === "inset"
      ? section("Panel", [
          prop("Label", labelMode.el, { tip: auto ? `Automatic: ${auto}` : "" }),
          labelRow,
          h("div", { class: "row wrap" },
            button("Split right", () => run("panel.splitRight"), { cls: "small", iconName: "splitRight" }),
            button("Split below", () => run("panel.splitBelow"), { cls: "small", iconName: "splitBelow" }),
            button("Add inset", () => run("panel.inset"), { cls: "small", iconName: "inset" }),
            button("Delete", () => run("panel.delete"), { cls: "small danger", iconName: "trash" })),
        ])
      : section("Panel", [
          note("Split the figure into panels from the layout button in the top bar, or here."),
          h("div", { class: "row wrap" },
            button("Split right", () => run("panel.splitRight"), { cls: "small", iconName: "splitRight" }),
            button("Split below", () => run("panel.splitBelow"), { cls: "small", iconName: "splitBelow" }),
            button("Add inset", () => run("panel.inset"), { cls: "small", iconName: "inset" })),
        ]),
  );
  return { el, update: (e, view) => b.update(panelSettings(e), view), structure: () => String(app.view.doc.panels.length) };
}
