// @ts-check
// The right-hand inspector: whatever is selected, edited in place. Panels
// are built once per selection and refreshed as the document changes.

import { h, setChildren, mathText } from "../dom.js";
import { icon, layerIcon } from "../icons.js";
import { app, on, selected, entryName, hasData } from "../store.js";
import { iconButton } from "../controls.js";
import { run } from "../commands.js";
import { figurePanel } from "./figure.js";
import { seriesPanel } from "./series.js";
import { fitPanel, comparisonPanel } from "./analysis.js";
import { refLinePanel, fillPanel, textPanel, shapePanel } from "./elements.js";

const TITLES = { series: "Series", fit: "Curve fit", metric: "Comparison", refLine: "Reference line", band: "Band", text: "Text", shape: "Shape", image: "Image" };
const PANELS = { series: seriesPanel, fit: fitPanel, metric: comparisonPanel, refLine: refLinePanel, band: fillPanel, text: textPanel, shape: shapePanel, image: shapePanel };

export function buildInspector() {
  const glyph = h("div", { class: "glyph" });
  const kind = h("div", { class: "kind" });
  const name = h("div", { class: "name" });
  const actions = h("div", { class: "row" });
  const body = h("div", { class: "inspBody" });
  const el = h("aside", { id: "inspector" }, h("div", { class: "inspHeader" }, glyph, h("div", { class: "titles" }, kind, name), actions), body);

  let panel = null;
  let key = "";

  const refresh = () => {
    if (!app.view || !hasData()) return;
    const s = app.selection;
    const entry = selected();
    const structure = panel?.structure && entry ? panel.structure(entry) : "";
    const k = s && entry ? `${s.kind}:${s.id}:${structure}` : "figure";
    if (k !== key) {
      key = k;
      const scroll = body.scrollTop;
      panel = s && entry ? PANELS[s.kind](entry) : figurePanel();
      if (s && entry && panel.structure) key = `${s.kind}:${s.id}:${panel.structure(entry)}`;
      setChildren(body, panel.el);
      body.scrollTop = scroll;
      setChildren(actions, s
        ? [s.kind !== "metric" ? iconButton("copy", "Duplicate", () => run("edit.duplicate"), { keys: "Ctrl+D", small: true }) : null,
            iconButton("trash", "Delete", () => run("edit.delete"), { keys: "Del", small: true })]
        : []);
    }
    glyph.innerHTML = icon(s && entry ? layerIcon(s.kind, entry) : "figure");
    glyph.style.color = s?.kind === "series" ? app.view.swatches[entry.id] || "" : "";
    kind.textContent = s && entry ? TITLES[s.kind] : "Figure";
    setChildren(name, s && entry ? mathText(entryName(s.kind, entry)) : app.view.projectName || "Axes, labels & layout");
    panel.update(entry, app.view);
  };
  on("view", refresh);
  on("selection", refresh);
  on("settings", refresh);
  document.addEventListener("focus-inspector", () => requestAnimationFrame(() => {
    const t = /** @type {HTMLInputElement|null} */ (body.querySelector(".focusTarget"));
    t?.focus();
    t?.select();
  }));
  return el;
}

