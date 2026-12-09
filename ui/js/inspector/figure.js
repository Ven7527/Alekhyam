// @ts-check
// The figure itself: the page, the layout grid, the base font, and how
// panels are labelled. Each panel's own settings are in panel.js.

import { h } from "../dom.js";
import { app, edit, call, updateSettings, requestRender, figureSettings } from "../store.js";
import { section, prop, note, numberInput, segmented, toggle, columnPicker, slider } from "../controls.js";
import { binder, setter } from "./common.js";

export const SIZES = [
  ["Journal, single column", 3.5, 2.6],
  ["Journal, double column", 7.2, 4.5],
  ["Slide, 16:9", 10, 5.625],
  ["Square", 4, 4],
];

const LABEL_STYLES = [{ value: "(a)", label: "(a)" }, { value: "a)", label: "a)" }, { value: "a", label: "a" }, { value: "A", label: "A" }, { value: "(A)", label: "(A)" }];

export function figurePanel() {
  const b = binder();
  const ui = (key, make) => b.bind(make(setter(key)), (u) => u[key]);
  const docEdit = (fn) => edit(fn, { force: true });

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

  // Page size: fill the window, or a fixed size in inches.
  const sizeMode = segmented([{ value: "fit", label: "Fit window" }, { value: "fixed", label: "Fixed" }], "fit", (v) => docEdit((d) => {
    if (v === "fit") d.page.width = d.page.height = 0;
    else if (!d.page.width) [d.page.width, d.page.height] = [6.4, 4.8];
  }));
  const dims = prop("Size (in)", h("div", { class: "pair figureSize" },
    ui("figureWidth", (set) => numberInput({ min: 1, max: 40, step: 0.1, decimals: 2, unit: "w", onCommit: set })),
    ui("figureHeight", (set) => numberInput({ min: 1, max: 40, step: 0.1, decimals: 2, unit: "h", onCommit: set }))));
  const presets = h("div", { class: "chips" }, SIZES.map(([label, w, hh]) => h("button", { class: "chip", "data-tip": `${w} × ${hh} in`, onclick: () => docEdit((d) => {
    d.page.width = w;
    d.page.height = hh;
  }) }, label)));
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

  // Layout: rows and columns go through the engine, which adds or removes
  // panels; gaps are plain edits.
  const grid = () => app.view.doc.grid;
  const rows = numberInput({ min: 1, max: 6, step: 1, decimals: 0, onCommit: (v) => call("setLayout", { rows: v, cols: grid().cols, rowRatios: [], colRatios: grid().colRatios }) });
  const cols = numberInput({ min: 1, max: 6, step: 1, decimals: 0, onCommit: (v) => call("setLayout", { rows: grid().rows, cols: v, rowRatios: grid().rowRatios, colRatios: [] }) });
  const gap = (key) => numberInput({ min: 0, max: 72, step: 1, decimals: 0, unit: "pt", onCommit: (v) => docEdit((d) => void (d.grid[key] = v)) });
  const hGap = gap("hGap");
  const wGap = gap("wGap");
  const ratios = h("div", { class: "note" });
  b.on((_u, view) => {
    const g = view.doc.grid;
    rows.set(g.rows);
    cols.set(g.cols);
    hGap.set(g.hGap);
    wGap.set(g.wGap);
    const fmt = (r, n) => (r.length === n ? r.map((x) => Number(x.toPrecision(3))).join(" : ") : "equal");
    ratios.textContent = `Row heights ${fmt(g.rowRatios, g.rows)}, column widths ${fmt(g.colRatios, g.cols)}.`;
  });

  // Panel labels, for figures with several panels.
  const labels = () => app.view.doc.panelLabels;
  const setLabels = (key) => (v) => docEdit((d) => void (d.panelLabels[key] = v));
  const showLabels = toggle("", true, setLabels("show"));
  const labelStyle = segmented(LABEL_STYLES, "(a)", setLabels("style"));
  const labelBold = toggle("Bold", true, setLabels("bold"));
  const labelSize = slider({ min: 6, max: 32, value: 12, onCommit: setLabels("size") });
  const labelPlace = segmented([{ value: false, label: "Above" }, { value: true, label: "Inside" }], false, setLabels("inside"));
  b.on(() => {
    const l = labels();
    showLabels.set(l.show);
    labelStyle.set(l.style);
    labelBold.set(l.bold);
    labelSize.set(l.size);
    labelPlace.set(l.inside);
  });

  const el = h("div", {},
    section("Page", [
      prop("Size", sizeMode.el),
      dims,
      presets,
      transparent.el,
    ]),
    section("Layout", [
      prop("Grid", h("div", { class: "pair" }, h("div", { class: "row" }, rows.el, h("span", { class: "dim" }, "rows")), h("div", { class: "row" }, cols.el, h("span", { class: "dim" }, "cols")))),
      prop("Gaps", h("div", { class: "pair" }, hGap.el, wGap.el), { tip: "Between rows, between columns" }),
      ratios,
      note("Or pick a layout from the grid button in the top bar."),
    ]),
    section("Type", [prop("Font", fontHost)]),
    section("Panel labels", [
      prop("Show", showLabels.el),
      prop("Style", labelStyle.el),
      prop("Weight", labelBold.el),
      prop("Size", labelSize.el),
      prop("Place", labelPlace.el),
      note("Panels are lettered in reading order when there are two or more."),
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
