// @ts-check
// Left column: data files (with their columns) and every layer of the
// figure, grouped. Selecting a layer opens it in the inspector.

import { h, setChildren, mathText } from "./dom.js";
import { icon, KIND_ICON } from "./icons.js";
import { app, on, edit, select, byId, LISTS, entryName, hasData } from "./store.js";
import { menu } from "./overlays.js";
import { iconButton } from "./controls.js";
import { menuItems, run } from "./commands.js";

const KIND_TAG = { numeric: "#", datetime: "t", text: "Aa" };
const expanded = new Set();

export const ADD_MENU = ["add.series", "add.allColumns", null, "add.fit", "add.comparison", null, "add.hLine", "add.vLine", "add.hBand", "add.vBand", "add.text", null,
  { label: "Shape", icon: "star", submenu: menuItems(["add.shape.rect", "add.shape.roundrect", "add.shape.ellipse", "add.shape.triangle", "add.shape.pentagon", "add.shape.hexagon", "add.shape.star"]) }, "add.image"];

function glyphFor(kind, e, view) {
  const g = KIND_ICON[kind];
  const name = typeof g === "string" ? g : typeof g === "function" ? g(e.kind) : g[e.kind] || g[e.orientation];
  const el = h("span", { class: "glyph", html: icon(name) });
  const color = kind === "series" ? view.swatches[e.id] : kind === "fill" || kind === "refLine" ? e.color : kind === "shape" && e.kind !== "image" ? e.color : null;
  if (color) el.style.color = color;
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
    const ls = JSON.stringify([v.doc.series, v.doc.fits, v.doc.comparisons, v.doc.refLines, v.doc.fills, v.doc.annotations, v.doc.shapes, v.swatches, v.fits, v.comparisons, app.selection]);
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
    const first = app.view.doc.series.find((s) => s.xData && s.xData[0] === f.label);
    const x = first ? first.xData : [f.label, f.columns[0].name];
    edit((d) => {
      // The engine fills every other field with its defaults.
      d.series.push({ id: 0, show: true, xData: x, yData: [f.label, c.name] });
    }, { force: true }).then(() => {
      const s = app.view.doc.series;
      select("series", s[s.length - 1].id);
    });
  }

  function renderLayers() {
    const v = app.view;
    const d = v.doc;
    const figure = h("div", { class: `item${app.selection ? "" : " selected"}`, onclick: () => select(null) },
      h("span", { class: "glyph", html: icon("figure") }), h("span", { class: "text" }, "Figure & axes"));
    const groups = [
      ["Series", "series", d.series, true],
      ["Curve fits", "fit", d.fits, false],
      ["Comparisons", "comparison", d.comparisons, false],
      ["Lines", "refLine", d.refLines, false],
      ["Bands", "fill", d.fills, false],
      ["Text", "annotation", d.annotations, false],
      ["Shapes & images", "shape", d.shapes, true],
    ];
    const blocks = [figure];
    for (const [title, kind, rows, reorder] of groups) {
      if (!rows.length) continue;
      blocks.push(h("div", { class: "group" }, h("div", { class: "groupLabel" }, title), rows.map((e, i) => layerItem(kind, e, i, reorder))));
    }
    if (hasData() && !d.series.length) blocks.push(h("div", { class: "note", style: { padding: "12px 10px" } }, "No series yet — use Add, or the + next to a column."));
    setChildren(layerList, blocks);
  }

  function layerItem(kind, e, index, reorder) {
    const v = app.view;
    const isSel = app.selection?.kind === kind && app.selection.id === e.id;
    const tools = h("span", { class: "tools" });
    if (kind === "shape") {
      tools.append(h("button", { class: `iconBtn${e.locked ? " on" : ""}`, "data-tip": e.locked ? "Unlock" : "Lock", html: icon(e.locked ? "lock" : "unlock"), onclick: (ev) => {
        ev.stopPropagation();
        edit((d) => void (byId(d.shapes, e.id).locked = !e.locked), { force: true });
      } }));
    }
    if ("show" in e) {
      tools.append(h("button", { class: `iconBtn${e.show ? "" : " on"}`, "data-tip": e.show ? "Hide" : "Show", html: icon(e.show ? "eye" : "eyeOff"), onclick: (ev) => {
        ev.stopPropagation();
        edit((d) => void (byId(d[LISTS[kind]], e.id).show = !e.show), { force: true });
      } }));
    }
    let meta = null;
    if (kind === "fit") {
      const r = v.fits[e.id]?.result;
      meta = r ? `R² ${r.r2.toFixed(3)}` : "—";
    } else if (kind === "comparison") {
      const m = v.comparisons[e.id];
      meta = m ? `RMSD ${Number(m.RMSD.toPrecision(3))}` : "—";
    } else if (kind === "series" && e.useRightAxis && e.kind !== "histogram") meta = "right";
    const row = h("div", { class: `item${isSel ? " selected" : ""}${"show" in e && !e.show ? " off" : ""}`, "data-id": String(e.id) },
      glyphFor(kind, e, v), h("span", { class: "text" }, mathText(entryName(kind, e))), meta ? h("span", { class: "meta" }, meta) : null, tools);
    row.addEventListener("click", () => select(kind, e.id));
    row.addEventListener("contextmenu", (ev) => {
      ev.preventDefault();
      select(kind, e.id);
      const items = [];
      if (kind !== "comparison") items.push({ label: "Duplicate", icon: "copy", keys: "Ctrl+D", onClick: () => run("edit.duplicate") });
      if (kind === "series") {
        items.push({ label: "Show only this", icon: "eye", onClick: () => edit((d) => d.series.forEach((s) => (s.show = s.id === e.id)), { force: true }) });
        items.push({ label: "Show all series", onClick: () => edit((d) => d.series.forEach((s) => (s.show = true)), { force: true }) });
      }
      if (kind === "shape") items.push({ label: "Bring to front", icon: "front", onClick: () => run("shape.front") }, { label: "Send to back", icon: "backward", onClick: () => run("shape.back") });
      items.push({ separator: true }, { label: "Delete", icon: "trash", keys: "Del", danger: true, onClick: () => run("edit.delete") });
      menu(items, { x: ev.clientX, y: ev.clientY });
    });
    if (reorder) enableReorder(row, kind, index);
    return row;
  }

  /** Drag a row up or down within its group to change drawing order. */
  function enableReorder(row, kind, index) {
    row.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || /** @type {HTMLElement} */ (e.target).closest("button")) return;
      const y0 = e.clientY;
      let dragging = false;
      let target = index;
      const siblings = () => [...(row.parentElement?.querySelectorAll(":scope > .item") || [])];
      const move = (ev) => {
        if (!dragging && Math.abs(ev.clientY - y0) < 5) return;
        dragging = true;
        const all = siblings();
        all.forEach((r) => r.classList.remove("dropBefore", "dropAfter"));
        row.classList.add("dragging");
        target = all.findIndex((r) => ev.clientY < r.getBoundingClientRect().top + r.getBoundingClientRect().height / 2);
        if (target < 0) target = all.length;
        if (target < all.length) all[target].classList.add("dropBefore");
        else all[all.length - 1]?.classList.add("dropAfter");
      };
      const up = () => {
        removeEventListener("pointermove", move);
        removeEventListener("pointerup", up);
        siblings().forEach((r) => r.classList.remove("dropBefore", "dropAfter", "dragging"));
        if (!dragging) return;
        const to = target > index ? target - 1 : target;
        if (to === index) return;
        edit((d) => {
          const list = d[LISTS[kind]];
          const [x] = list.splice(index, 1);
          list.splice(to, 0, x);
        }, { force: true });
      };
      addEventListener("pointermove", move);
      addEventListener("pointerup", up);
    });
  }

  return el;
}
