// @ts-check
// The figure itself: labels, axes, type, legend, layout and size.

import { h } from "../dom.js";
import { app, edit, updateSettings, requestRender, activePanel, figureSettings } from "../store.js";
import { section, prop, note, textInput, numberInput, slider, segmented, toggle, selectInput, columnPicker, button } from "../controls.js";
import { binder, setter } from "./common.js";

const LEGEND_POSITIONS = ["best", "upper right", "upper left", "lower left", "lower right", "center", "upper center", "lower center"];
export const SIZES = [
  ["Journal, single column", 3.5, 2.6],
  ["Journal, double column", 7.2, 4.5],
  ["Slide, 16:9", 10, 5.625],
  ["Square", 4, 4],
];

export function figurePanel() {
  const b = binder();
  const ui = (key, make) => b.bind(make(setter(key)), (u) => u[key]);
  const text = (key, placeholder) => ui(key, (set) => textInput({ placeholder, onCommit: set }));
  const range = (minKey, maxKey) => h("div", { class: "pair" }, text(minKey, "auto"), text(maxKey, "auto"));
  const size = (key, min, max) => ui(key, (set) => slider({ min, max, value: min, onCommit: set }));
  const scale = (key) => ui(key, (set) => segmented([{ value: false, label: "Linear" }, { value: true, label: "Log" }], false, set));

  // Font list from the system; a missing family from another machine stays listed.
  const fontHost = h("div", {});
  let fontSig = "";
  b.on((u) => {
    const fams = app.fonts.includes(u.fontFamily) || !u.fontFamily ? app.fonts : [u.fontFamily, ...app.fonts];
    if (fams.length + u.fontFamily === fontSig) return;
    fontSig = fams.length + u.fontFamily;
    const picker = columnPicker({ options: fams.map((f) => ({ value: f, label: f })), value: u.fontFamily, onChange: setter("fontFamily") });
    fontHost.replaceChildren(picker.el);
  });

  const legendPos = selectInput(LEGEND_POSITIONS.map((p) => ({ value: p, label: p === "best" ? "Automatic (clear of data)" : p[0].toUpperCase() + p.slice(1) })), "best", (v) => edit((d) => {
    activePanel(d).legend.position = v;
    activePanel(d).legend.at = null;
  }));
  const customLegend = h("div", { class: "row" }, note("Placed by hand on the figure."), button("Reset", () => edit((d) => void (activePanel(d).legend.at = null)), { cls: "small" }));
  b.on((u, v) => {
    legendPos.set(u.legendPos);
    customLegend.classList.toggle("hidden", !activePanel(v.doc).legend.at);
  });

  // Aspect: automatic, equal units, or a fixed box ratio.
  const aspect = segmented([{ value: "auto", label: "Auto" }, { value: "equal", label: "Equal" }, { value: "box", label: "Box" }], "auto", (v) => edit((d) => {
    activePanel(d).axes.equalAspect = v === "equal";
    activePanel(d).axes.boxAspect = v === "box";
  }));
  const boxRow = prop("Width : height", h("div", { class: "pair" }, ui("boxAspectW", (set) => numberInput({ min: 0.1, max: 20, step: 0.1, decimals: 2, onCommit: set })), ui("boxAspectH", (set) => numberInput({ min: 0.1, max: 20, step: 0.1, decimals: 2, onCommit: set }))));
  b.on((u) => {
    aspect.set(u.boxAspect ? "box" : u.equalAspect ? "equal" : "auto");
    boxRow.classList.toggle("hidden", !u.boxAspect);
  });

  // Figure size: fill the window, or a fixed size in inches.
  const sizeMode = segmented([{ value: "fit", label: "Fit window" }, { value: "fixed", label: "Fixed" }], "fit", (v) => edit((d) => {
    if (v === "fit") d.page.width = d.page.height = 0;
    else if (!d.page.width) [d.page.width, d.page.height] = [6.4, 4.8];
  }, { force: true }));
  const dims = prop("Size (in)", h("div", { class: "pair figureSize" },
    ui("figureWidth", (set) => numberInput({ min: 1, max: 40, step: 0.1, decimals: 2, unit: "w", onCommit: set })),
    ui("figureHeight", (set) => numberInput({ min: 1, max: 40, step: 0.1, decimals: 2, unit: "h", onCommit: set }))));
  const presets = h("div", { class: "chips" }, SIZES.map(([label, w, hh]) => h("button", { class: "chip", "data-tip": `${w} × ${hh} in`, onclick: () => edit((d) => {
    d.page.width = w;
    d.page.height = hh;
  }, { force: true }) }, label)));
  b.on((u) => {
    const fixed = u.figureWidth > 0;
    sizeMode.set(fixed ? "fixed" : "fit");
    dims.classList.toggle("hidden", !fixed);
  });

  const transparent = toggle("Transparent background", false, async (v) => {
    await updateSettings({ exportTransparent: v });
    requestRender(true);
  });
  b.on(() => transparent.set(app.settings.exportTransparent));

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
    section("Type", [
      prop("Font", fontHost),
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
    section("Layout", [
      prop("Aspect", aspect.el),
      boxRow,
      prop("Figure size", sizeMode.el),
      dims,
      presets,
      transparent.el,
    ]),
  );
  return { el, update: (_e, view) => b.update(figureSettings(view.doc), view) };
}

// "Custom size…" from the size chip: switch to a fixed size if needed and
// put the cursor in the width field.
document.addEventListener("show-figure-size", async () => {
  if (!(app.view.doc.page.width > 0)) {
    await edit((d) => {
      [d.page.width, d.page.height] = [6.4, 4.8];
    }, { force: true });
  }
  requestAnimationFrame(() => {
    const input = /** @type {HTMLInputElement|null} */ (document.querySelector("#inspector .figureSize input"));
    if (!input) return;
    input.closest(".section")?.classList.add("open");
    input.scrollIntoView({ block: "center" });
    input.focus();
    input.select();
  });
});
