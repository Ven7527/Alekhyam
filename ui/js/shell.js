// @ts-check
// Top bar (app menu, project, search, undo/redo, export) and the command
// palette.

import { h, setChildren, fromHtml, fileName, plainText } from "./dom.js";
import { icon, layerIcon } from "./icons.js";
import { app, on, select, entryName } from "./store.js";
import { menu, popover, closePopovers } from "./overlays.js";
import { iconButton } from "./controls.js";
import { COMMANDS, paletteCommands, menuItems, run, isEnabled, applyLayout, applyPreset, LAYOUT_PRESETS } from "./commands.js";

export function buildTopBar() {
  const brand = h("div", { class: "brand", "data-menu-anchor": "1" }, h("img", { src: "assets/alekhyam.svg", alt: "" }), h("span", { class: "name" }, "Alekhyam"), fromHtml(icon("chevronDown")));
  brand.addEventListener("click", () => {
    brand.classList.add("open");
    const recent = (app.settings.recentFiles || []).map((p) => ({ label: fileName(p), tip: p, onClick: () => run("file.openRecent", p) }));
    menu(menuItems([
      "file.open", "file.openProject",
      { label: "Open recent", icon: "file", submenu: recent.length ? [...recent, { separator: true }, { label: "Clear list", onClick: async () => (app.settings = await import("./api.js").then((m) => m.invoke("clearRecent"))) }] : [{ label: "Nothing yet", disabled: true }] },
      null, "file.save", "file.saveAs", null,
      "file.newColumn", "file.reload", "file.clear", null,
      { label: "Style templates", icon: "palette", submenu: menuItems(["template.save", "template.load"]) },
      null, "export.open", "export.copy", "export.data", null,
      { label: "Theme", icon: "moon", submenu: [["dark", "Dark"], ["light", "Light"], ["system", "Follow system"]].map(([t, label]) => ({ label, checked: app.settings.theme === t, onClick: () => run(`view.theme.${t}`) })) },
      "app.settings",
      { label: "Help", icon: "help", submenu: menuItems(["help.guide", "help.shortcuts", "help.about"]) },
      null, "app.quit",
    ]), brand.getBoundingClientRect(), { onClose: () => brand.classList.remove("open") });
  });

  const project = h("div", { class: "project" });
  const layoutBtn = iconButton("grid", "Layout: panels and grid", () => openLayoutPicker(layoutBtn));
  layoutBtn.setAttribute("data-menu-anchor", "1");
  const search = h("div", { class: "search", onclick: () => openPalette() }, fromHtml(icon("search")), h("span", {}, "Search commands, layers, files…"), h("kbd", {}, "Ctrl K"));
  const undo = iconButton("undo", "Undo", () => run("edit.undo"), { keys: "Ctrl+Z" });
  const redo = iconButton("redo", "Redo", () => run("edit.redo"), { keys: "Ctrl+Y" });
  const exportBtn = h("button", { class: "btn primary", onclick: () => run("export.open"), "data-tip": "Export the figure", "data-keys": "Ctrl+E" }, fromHtml(icon("export")), "Export");

  on("view", () => {
    const v = app.view;
    undo.disabled = !v.canUndo;
    redo.disabled = !v.canRedo;
    exportBtn.disabled = !v.files.length;
    layoutBtn.classList.toggle("hidden", !v.files.length);
    if (!v.files.length) return setChildren(project);
    const name = v.projectName || "Untitled";
    setChildren(project, h("span", { class: "sep" }, "/"), h("span", { class: "title", "data-tip": v.dirty ? "Unsaved changes" : "Saved" }, name), v.dirty ? h("span", { class: "dirty" }) : null);
    const title = `${v.dirty ? "• " : ""}${name} — Alekhyam`;
    if (document.title !== title) {
      document.title = title;
      // @ts-ignore — Tauri global
      window.__TAURI__?.window?.getCurrentWindow?.().setTitle(title).catch(() => {});
    }
  });

  document.addEventListener("open-palette", () => openPalette());
  return h("header", { id: "topbar" }, brand, project, layoutBtn, search, h("div", { class: "topActions" }, undo, redo, exportBtn));
}

// ── Layout picker ────────────────────────────────────────────────────

const PICK = 4;

/** Hover over a grid to choose rows × columns (as in a word processor's
 * table picker), or pick a preset. Larger grids are set in Figure › Layout. */
function openLayoutPicker(anchor) {
  const g = app.view.doc.grid;
  const caption = h("div", { class: "pickCaption" }, `${g.rows} × ${g.cols}`);
  const cells = [];
  const paint = (r, c) => {
    cells.forEach((el) => el.classList.toggle("on", +el.dataset.r <= r && +el.dataset.c <= c));
    caption.textContent = `${r + 1} × ${c + 1}`;
  };
  const grid = h("div", { class: "pickGrid" });
  for (let r = 0; r < PICK; r++) {
    for (let c = 0; c < PICK; c++) {
      const cell = h("button", { class: "pickCell", "data-r": String(r), "data-c": String(c) });
      cell.addEventListener("pointerenter", () => paint(r, c));
      cell.addEventListener("click", () => {
        closePopovers();
        applyLayout(r + 1, c + 1);
      });
      cells.push(cell);
      grid.append(cell);
    }
  }
  grid.addEventListener("pointerleave", () => paint(g.rows - 1, g.cols - 1));
  paint(Math.min(g.rows, PICK) - 1, Math.min(g.cols, PICK) - 1);
  const presets = LAYOUT_PRESETS.map((p) => h("div", { class: "menuItem", onclick: () => {
    closePopovers();
    applyPreset(p);
  } }, fromHtml(icon(p.icon)), p.label));
  popover(h("div", { class: "layoutPicker" }, h("div", { class: "menuLabel" }, "Grid"), grid, caption, h("div", { class: "menuSep" }), h("div", { class: "menuLabel" }, "Presets"), presets), anchor.getBoundingClientRect());
}

// ── Command palette ──────────────────────────────────────────────────

/**
 * Rank an entry against the query: prefix beats substring beats the
 * initials of its words ("ahl" → "Add horizontal line"). Anything else
 * does not match — scattered letters make for noisy results.
 */
function score(text, query) {
  const t = text.toLowerCase();
  const q = query.toLowerCase().trim();
  if (!q) return 1;
  if (t.startsWith(q)) return 100;
  const words = t.split(/[^a-z0-9]+/).filter(Boolean);
  if (words.some((w) => w.startsWith(q))) return 90;
  const i = t.indexOf(q);
  if (i >= 0) return 70 - Math.min(i, 60);
  if (q.length >= 2 && words.map((w) => w[0]).join("").startsWith(q.replace(/\s+/g, ""))) return 50;
  return 0;
}

function paletteEntries() {
  const items = [...COMMANDS.filter((c) => !c.hidden), ...paletteCommands()].map((c) => ({
    title: c.title, group: c.group, icon: c.icon, keys: c.keys, disabled: !isEnabled(c), run: () => c.run(),
  }));
  const doc = app.view?.doc;
  if (doc) {
    for (const p of doc.panels) {
      for (const e of p.layers) {
        items.push({ title: plainText(entryName(e.kind, e)), group: "Layer", icon: layerIcon(e.kind, e), keys: null, disabled: false, run: () => select(e.kind, e.id) });
      }
    }
  }
  for (const p of app.settings?.recentFiles || []) items.push({ title: `Open ${fileName(p)}`, group: "Recent", icon: "file", keys: null, disabled: false, run: () => run("file.openRecent", p) });
  return items;
}

export function openPalette() {
  closePopovers();
  if (document.querySelector(".palette")) return;
  const input = /** @type {HTMLInputElement} */ (h("input", { placeholder: "Type a command, a layer, or a file…", spellcheck: false }));
  const list = h("div", { class: "paletteList" });
  const box = h("div", { class: "palette" }, input, list);
  const backdrop = h("div", { class: "backdrop", style: { background: "rgba(8,9,12,0.35)", placeItems: "start center" } }, box);
  document.body.append(backdrop);
  const all = paletteEntries();
  let shown = [];
  let active = 0;
  const close = () => backdrop.remove();
  const paint = () => [...list.children].forEach((c, i) => c.classList.toggle("active", i === active));
  const refresh = () => {
    shown = all.map((it) => ({ it, s: score(`${it.title} ${it.group}`, input.value) })).filter((x) => x.s > 0 && !x.it.disabled).sort((a, b) => b.s - a.s).slice(0, 60).map((x) => x.it);
    active = 0;
    setChildren(list, shown.length ? shown.map((it, i) => {
      const row = h("div", { class: "menuItem" }, it.icon ? fromHtml(icon(it.icon)) : h("span", { style: { width: "15px" } }), it.title, h("span", { class: "group" }, it.group), it.keys ? h("span", { class: "keys" }, it.keys) : null);
      row.addEventListener("pointerenter", () => {
        active = i;
        paint();
      });
      row.addEventListener("click", () => {
        close();
        it.run();
      });
      return row;
    }) : h("div", { class: "menuLabel" }, "Nothing matches."));
    paint();
  };
  input.addEventListener("input", refresh);
  input.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") active = Math.min(shown.length - 1, active + 1);
    else if (e.key === "ArrowUp") active = Math.max(0, active - 1);
    else if (e.key === "Enter") {
      const it = shown[active];
      close();
      it?.run();
      return;
    } else if (e.key === "Escape") return close();
    else return;
    e.preventDefault();
    paint();
    list.children[active]?.scrollIntoView({ block: "nearest" });
  });
  backdrop.addEventListener("pointerdown", (e) => e.target === backdrop && close());
  refresh();
  input.focus();
}
