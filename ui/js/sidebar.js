// @ts-check
// Left column: data files (with their columns) and the figure as a tree:
// Figure › panels › layers. Each panel's layers are listed in drawing
// order: the top row is drawn first (at the back), as the legend reads.
// Drag a row to restack it, or onto another panel to move it there;
// selecting anything opens it in the inspector.

import { h, setChildren, mathText } from "./dom.js";
import { icon, layerIcon } from "./icons.js";
import { app, on, edit, call, select, entryName, hasData, layersOf, findLayer, panelName } from "./store.js";
import { menu } from "./overlays.js";
import { iconButton, cssColor } from "./controls.js";
import { menuItems, run, moveLayer } from "./commands.js";

const KIND_TAG = { numeric: "#", datetime: "t", text: "Aa" };
const expanded = new Set();

export const ADD_MENU = ["add.series", "add.allColumns", null, "add.fit", "add.comparison", null, "add.hLine", "add.vLine", "add.hBand", "add.vBand", "add.text", null,
  { label: "Shape", icon: "star", submenu: menuItems(["add.shape.rect", "add.shape.roundrect", "add.shape.ellipse", "add.shape.triangle", "add.shape.pentagon", "add.shape.hexagon", "add.shape.star"]) }, "add.image"];

function glyphFor(kind, e, view) {
  const el = h("span", { class: "glyph", html: icon(layerIcon(kind, e)) });
  const color = kind === "series" ? view.swatches[e.id] : kind === "band" || kind === "refLine" || kind === "shape" ? e.color : null;
  if (color) el.style.color = cssColor(color);
  return el;
}

export function buildSidebar() {
  const fileList = h("div", { class: "fileList" });
  const layerList = h("div", { class: "layerList", tabindex: "0" });
  const addBtn = h("button", { class: "btn ghost small addMenuBtn", "data-menu-anchor": "1", html: `${icon("plus")}<span>Add</span>` });
  addBtn.addEventListener("click", () => menu(menuItems(ADD_MENU), addBtn.getBoundingClientRect(), { align: "end" }));

  const el = h("aside", { id: "sidebar" },
    h("div", { class: "paneHeader" }, h("span", { class: "label" }, "Files"), h("span", { class: "spacer" }),
      iconButton("function", "New computed column", () => run("file.newColumn"), { small: true }),
      iconButton("plus", "Open data files", () => run("file.open"), { small: true, keys: "Ctrl+O" })),
    fileList,
    h("div", { class: "paneHeader", style: { borderTop: "1px solid var(--line)" } }, h("span", { class: "label" }, "Layers"), h("span", { class: "spacer" }), addBtn),
    layerList);

  let filesSig = "";
  let layersSig = "";
  const refresh = () => {
    const v = app.view;
    if (!v) return;
    const fs = JSON.stringify([v.files, [...expanded], app.activeFile]);
    if (fs !== filesSig) {
      filesSig = fs;
      setChildren(fileList, v.files.map((f) => fileItem(f)));
    }
    const ls = JSON.stringify([v.doc.panels, v.doc.panelLabels, v.swatches, v.fits, v.comparisons, app.selection, app.activePanelId]);
    if (ls !== layersSig) {
      layersSig = ls;
      renderLayers();
    }
  };
  on("view", refresh);
  on("selection", refresh);

  function fileItem(f) {
    const open = expanded.has(f.label);
    const chev = h("span", { class: "chev", html: icon("chevron") });
    const row = h("div", { class: `item${open ? " expanded" : ""}${f.label === app.activeFile ? " selected" : ""}`, "data-tip": f.path || "Embedded in the project" },
      chev, h("span", { class: "glyph", html: icon("table") }), h("span", { class: "text" }, f.label), h("span", { class: "meta" }, `${f.nRows}×${f.nCols}`));
    row.addEventListener("click", (e) => {
      if (e.target === chev || chev.contains(/** @type {Node} */ (e.target)) || app.activeFile === f.label) {
        open ? expanded.delete(f.label) : expanded.add(f.label);
      }
      app.activeFile = f.label;
      document.dispatchEvent(new CustomEvent("show-file", { detail: f.label }));
      refresh();
    });
    row.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      menu([
        { label: "Show data", icon: "table", onClick: () => { app.activeFile = f.label; document.dispatchEvent(new CustomEvent("show-file", { detail: f.label, bubbles: false })); } },
        { label: "New computed column…", icon: "function", onClick: () => run("file.newColumn", f.label) },
      ], { x: e.clientX, y: e.clientY });
    });
    if (!open) return row;
    const cols = h("div", { class: "columns" }, f.columns.map((c) => h("div", { class: "item columnItem" },
      h("span", { class: "glyph" }, KIND_TAG[c.kind] || ""), h("span", { class: "text" }, c.name),
      c.kind === "text" ? null : h("span", { class: "tools" }, iconButton("plus", `Plot ${c.name}`, () => plotColumn(f, c), { small: true })))));
    return h("div", {}, row, cols);
  }

  /** Quick-plot a column against the X the figure already uses. */
  function plotColumn(f, c) {
    const first = layersOf("series").find((s) => s.xData && s.xData[0] === f.label);
    const x = first ? first.xData : [f.label, f.columns[0].name];
    edit((d) => {
      // The engine fills every other field with its defaults.
      activePanel(d).layers.push({ kind: "series", id: 0, show: true, xData: x, yData: [f.label, c.name] });
    }, { force: true }).then(() => {
      const s = layersOf("series");
      select("series", s[s.length - 1].id);
    });
  }

  function renderLayers() {
    const v = app.view;
    const d = v.doc;
    const figure = h("div", { class: `item figureItem${app.selection ? "" : " selected"}`, onclick: () => select(null) },
      h("span", { class: "glyph", html: icon("figure") }), h("span", { class: "text" }, "Figure"));
    const several = d.panels.length > 1;
    const blocks = [figure];
    let anyLayers = 0;
    for (const p of d.panels) {
      const isSel = app.selection?.kind === "panel" && app.selection.id === p.id;
      const active = several && p.id === app.activePanelId;
      const header = h("div", { class: `item panelItem${isSel ? " selected" : ""}${active ? " active" : ""}`, "data-panel": String(p.id), "data-tip": active ? "Active panel: new layers go here" : null },
        h("span", { class: "glyph", html: icon("panel") }), h("span", { class: "text" }, panelName(d, p)),
        h("span", { class: "meta" }, p.layers.length ? String(p.layers.length) : "empty"));
      header.addEventListener("click", () => select("panel", p.id));
      header.addEventListener("contextmenu", (ev) => {
        ev.preventDefault();
        select("panel", p.id);
        menu(menuItems(["panel.splitRight", "panel.splitBelow", "panel.inset", null, "panel.duplicate", "panel.duplicateEmpty", "panel.delete"]), { x: ev.clientX, y: ev.clientY });
      });
      const rows = p.layers.map((e, i) => layerItem(e.kind, e, i, p.id));
      anyLayers += rows.length;
      blocks.push(h("div", { class: "panelGroup" }, header, h("div", { class: "stack", "data-panel": String(p.id) }, rows)));
    }
    if (hasData() && !d.panels.some((p) => p.layers.some((l) => l.kind === "series"))) blocks.push(h("div", { class: "note", style: { padding: "12px 10px" } }, "No series yet — use Add, or the + next to a column."));
    else if (anyLayers > 1) blocks.push(h("div", { class: "stackHint" }, "Lower rows draw in front"));
    setChildren(layerList, blocks);
  }

  function layerItem(kind, e, index, panelId) {
    const v = app.view;
    const isSel = app.selection?.kind === kind && app.selection.id === e.id;
    const tools = h("span", { class: "tools" });
    if (kind === "shape" || kind === "image") {
      tools.append(h("button", { class: `iconBtn${e.locked ? " on" : ""}`, "data-tip": e.locked ? "Unlock" : "Lock", html: icon(e.locked ? "lock" : "unlock"), onclick: (ev) => {
        ev.stopPropagation();
        edit((d) => void (findLayer(d, e.id).locked = !e.locked), { force: true });
      } }));
    }
    tools.append(h("button", { class: `iconBtn${e.show ? "" : " on"}`, "data-tip": e.show ? "Hide" : "Show", html: icon(e.show ? "eye" : "eyeOff"), onclick: (ev) => {
      ev.stopPropagation();
      edit((d) => void (findLayer(d, e.id).show = !e.show), { force: true });
    } }));
    let meta = null;
    if (kind === "fit") {
      const r = v.fits[e.id]?.result;
      meta = r ? `R² ${r.r2.toFixed(3)}` : "—";
    } else if (kind === "metric") {
      const m = v.comparisons[e.id];
      meta = m ? `RMSD ${Number(m.RMSD.toPrecision(3))}` : "—";
    } else if (kind === "series" && e.useRightAxis && e.plot !== "histogram") meta = "right";
    const row = h("div", { class: `item${isSel ? " selected" : ""}${!e.show ? " off" : ""}`, "data-id": String(e.id) },
      glyphFor(kind, e, v), h("span", { class: "text" }, mathText(entryName(kind, e))), meta ? h("span", { class: "meta" }, meta) : null, tools);
    row.addEventListener("click", () => select(kind, e.id));
    row.addEventListener("contextmenu", (ev) => {
      ev.preventDefault();
      select(kind, e.id);
      const items = [];
      if (kind !== "metric") items.push({ label: "Duplicate", icon: "copy", keys: "Ctrl+D", onClick: () => run("edit.duplicate") });
      if (kind === "series") {
        const allSeries = (d) => activePanel(d).layers.filter((s) => s.kind === "series");
        items.push({ label: "Show only this", icon: "eye", onClick: () => edit((d) => allSeries(d).forEach((s) => (s.show = s.id === e.id)), { force: true }) });
        items.push({ label: "Show all series", onClick: () => edit((d) => allSeries(d).forEach((s) => (s.show = true)), { force: true }) });
      }
      items.push({ separator: true }, ...menuItems(["layer.front", "layer.forward", "layer.backward", "layer.back"]));
      items.push({ separator: true }, { label: "Delete", icon: "trash", keys: "Del", danger: true, onClick: () => run("edit.delete") });
      menu(items, { x: ev.clientX, y: ev.clientY });
    });
    enableReorder(row, e.id, index, panelId);
    return row;
  }

  /** Drag a row up or down the stack to change drawing order. */
  /**
   * Drag a row up or down its panel's stack to restack it, or into another
   * panel's group (or onto its header) to move it there.
   */
  function enableReorder(row, id, index, panelId) {
    row.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || /** @type {HTMLElement} */ (e.target).closest("button")) return;
      const y0 = e.clientY;
      let dragging = false;
      /** @type {{panel: number, index: number} | null} */
      let drop = null;
      const marks = () => layerList.querySelectorAll(".dropBefore, .dropAfter, .dropInto");
      const clear = () => marks().forEach((r) => r.classList.remove("dropBefore", "dropAfter", "dropInto"));
      const move = (ev) => {
        if (!dragging && Math.abs(ev.clientY - y0) < 5) return;
        dragging = true;
        row.classList.add("dragging");
        clear();
        const over = /** @type {HTMLElement|null} */ (document.elementFromPoint(ev.clientX, ev.clientY))?.closest(".panelItem, .stack > .item");
        if (over?.classList.contains("panelItem")) {
          // Onto a panel's header: to the front of that panel.
          const pid = Number(over.dataset.panel);
          drop = { panel: pid, index: layerList.querySelectorAll(`.stack[data-panel="${pid}"] > .item`).length };
          over.classList.add("dropInto");
          return;
        }
        const all = [...layerList.querySelectorAll(".stack > .item")];
        let i = all.findIndex((r) => ev.clientY < r.getBoundingClientRect().top + r.getBoundingClientRect().height / 2);
        const at = i < 0 ? all[all.length - 1] : all[i];
        if (!at) return;
        const stack = /** @type {HTMLElement} */ (at.parentElement);
        const inStack = [...stack.children].indexOf(at);
        drop = { panel: Number(stack.dataset.panel), index: i < 0 ? inStack + 1 : inStack };
        at.classList.add(i < 0 ? "dropAfter" : "dropBefore");
      };
      const up = () => {
        removeEventListener("pointermove", move);
        removeEventListener("pointerup", up);
        removeEventListener("pointercancel", up);
        clear();
        row.classList.remove("dragging");
        if (!dragging || !drop) return;
        if (drop.panel === panelId) {
          const to = drop.index > index ? drop.index - 1 : drop.index;
          if (to !== index) moveLayer(to, { id });
        } else {
          call("moveLayerToPanel", { id, panel: drop.panel, index: drop.index });
        }
      };
      addEventListener("pointermove", move);
      addEventListener("pointerup", up);
      addEventListener("pointercancel", up);
    });
  }

  return el;
}
