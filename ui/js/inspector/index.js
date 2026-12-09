// @ts-check
// The right-hand inspector: whatever is selected, edited in place. Panels
// are built once per selection and refreshed as the document changes.

import { h, setChildren, mathText } from "../dom.js";
import { icon, layerIcon } from "../icons.js";
import { app, on, selected, select, entryName, hasData, panelName, panelOf } from "../store.js";
import { iconButton } from "../controls.js";
import { run } from "../commands.js";
import { figurePanel } from "./figure.js";
import { panelPanel } from "./panel.js";
import { seriesPanel } from "./series.js";
import { fitPanel, comparisonPanel } from "./analysis.js";
import { refLinePanel, fillPanel, textPanel, shapePanel } from "./elements.js";

const TITLES = { panel: "Panel", series: "Series", fit: "Curve fit", metric: "Comparison", refLine: "Reference line", band: "Band", text: "Text", shape: "Shape", image: "Image" };
const PANELS = { panel: panelPanel, series: seriesPanel, fit: fitPanel, metric: comparisonPanel, refLine: refLinePanel, band: fillPanel, text: textPanel, shape: shapePanel, image: shapePanel };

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
      setChildren(actions, !s
        ? []
        : s.kind === "panel"
          ? [iconButton("copy", "Duplicate panel", () => run("panel.duplicate"), { small: true }),
              app.view.doc.panels.length > 1 ? iconButton("trash", "Delete panel", () => run("panel.delete"), { small: true }) : null]
          : [s.kind !== "metric" ? iconButton("copy", "Duplicate", () => run("edit.duplicate"), { keys: "Ctrl+D", small: true }) : null,
              iconButton("trash", "Delete", () => run("edit.delete"), { keys: "Del", small: true })]);
    }
    const doc = app.view.doc;
    glyph.innerHTML = icon(!s || !entry ? "figure" : s.kind === "panel" ? "panel" : layerIcon(s.kind, entry));
    glyph.style.color = s?.kind === "series" ? app.view.swatches[entry.id] || "" : "";
    // Breadcrumb: Figure › Panel › layer kind; each step up is clickable.
    const crumbs = [h("button", { class: "crumb", onclick: () => select(null) }, "Figure")];
    const host = s && entry ? (s.kind === "panel" ? entry : panelOf(doc, entry.id)) : null;
    if (host) crumbs.push(h("span", { class: "sep" }, "›"), h("button", { class: "crumb", onclick: () => select("panel", host.id) }, panelName(doc, host)));
    if (s && entry && s.kind !== "panel") crumbs.push(h("span", { class: "sep" }, "›"), h("span", {}, TITLES[s.kind]));
    setChildren(kind, crumbs);
    setChildren(name, !s || !entry ? app.view.projectName || "Page, layout & labels" : s.kind === "panel" ? panelName(doc, entry) : mathText(entryName(s.kind, entry)));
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

