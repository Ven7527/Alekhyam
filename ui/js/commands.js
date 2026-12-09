// @ts-check
// Every action in the app, in one registry. The app menu, the command
// palette, the Add menu and keyboard shortcuts all read from here.

import { invoke } from "./api.js";
import { app, call, edit, select, selected, setTool, updateSettings, toast, hasData, requestRender, LISTS, byId } from "./store.js";
import { alertError, message, confirm } from "./overlays.js";
import { figureSize, axesAspect, resetView, forgetView } from "./canvas.js";
import { openExport } from "./dialogs/export.js";
import { openNewColumn } from "./dialogs/newColumn.js";
import { openHelp, openShortcuts, openAbout } from "./dialogs/help.js";
import { openSettings } from "./dialogs/settings.js";

const SHAPES = [["rect", "Rectangle"], ["roundrect", "Rounded rectangle"], ["ellipse", "Ellipse"], ["triangle", "Triangle"], ["pentagon", "Pentagon"], ["hexagon", "Hexagon"], ["star", "Star"]];

/** Tell the user what an open did. */
export async function reportOpen(result) {
  if (!result) return;
  if (result.loaded.length || result.project) {
    forgetView();
    select(null);
  }
  if (result.project) toast(`Opened ${result.project}`, "ok");
  else if (result.loaded.length) toast(`Loaded ${result.loaded.join(", ")}`, "ok");
  if (result.skipped) message({ title: "Opened with problems", kind: "warning", text: `${result.skipped} damaged item(s) in ${result.project} could not be read and were skipped.` });
  if (result.errors.length) alertError("Could not open", result.errors.join("\n\n"));
  app.settings = await invoke("updateSettings", { patch: {} });
}

async function guarded(fn) {
  try {
    return await fn();
  } catch (e) {
    alertError("Something went wrong", String(e));
  }
}

/** Add a row and select it. */
function addRow(kind, row) {
  return edit((d) => {
    d[LISTS[kind]].push({ id: 0, show: true, ...row });
  }, { force: true }).then(() => {
    const list = app.view.doc[LISTS[kind]];
    select(kind, list[list.length - 1].id);
  });
}

async function addAndSelect(kind, command, args = {}) {
  try {
    const before = new Set(app.view.doc[LISTS[kind]].map((e) => e.id));
    await call(command, args);
    const added = app.view.doc[LISTS[kind]].find((e) => !before.has(e.id));
    if (added) select(kind, added.id);
  } catch (e) {
    toast(String(e), "error");
  }
}

function deleteSelection() {
  const s = app.selection;
  if (!s) return;
  edit((d) => {
    const list = LISTS[s.kind];
    const n = d[list].length;
    d[list] = d[list].filter((e) => e.id !== s.id);
    return d[list].length !== n;
  }, { force: true });
  select(null);
}

async function duplicateSelection() {
  const s = app.selection;
  if (s?.kind === "shape") {
    const id = await call("duplicateShape", { id: s.id });
    if (id) select("shape", id);
  } else if (s && s.kind !== "comparison") {
    const list = LISTS[s.kind];
    await edit((d) => {
      const i = d[list].findIndex((e) => e.id === s.id);
      if (i < 0) return false;
      d[list].splice(i + 1, 0, { ...structuredClone(d[list][i]), id: 0 });
    }, { force: true });
    const rows = app.view.doc[list];
    const i = rows.findIndex((e) => e.id === s.id);
    if (rows[i + 1]) select(s.kind, rows[i + 1].id);
  }
}

/**
 * Restack the selected layer. `to` is "front", "back", "forward",
 * "backward", or a position counted from the back of the stack.
 */
export function moveLayer(to, layer = app.selection) {
  if (!layer || !(layer.kind in LISTS)) return;
  return call("moveLayer", { kind: layer.kind, id: layer.id, to }).catch((e) => toast(String(e), "error"));
}

const isLayer = () => !!app.selection && app.selection.kind in LISTS;

const toggleUi = (key) => edit((d) => void (d.ui[key] = !d.ui[key]), { force: true });

/**
 * @typedef {{id: string, title: string, group: string, keys?: string, icon?: string,
 *   run: (arg?: any) => any, enabled?: () => boolean, hidden?: boolean}} Command
 * @type {Command[]}
 */
export const COMMANDS = [
  { id: "file.open", title: "Open data files…", group: "File", keys: "Ctrl+O", icon: "open", run: async () => reportOpen(await guarded(() => call("openDataFiles"))) },
  { id: "file.openProject", title: "Open project…", group: "File", keys: "Ctrl+Shift+O", icon: "file", run: async () => reportOpen(await guarded(() => call("openProject"))) },
  { id: "file.openRecent", title: "Open recent file", group: "File", hidden: true, run: async (path) => reportOpen(await guarded(() => call("openPaths", { paths: [path] }))) },
  { id: "file.save", title: "Save project", group: "File", keys: "Ctrl+S", icon: "save", enabled: hasData, run: async () => {
    const name = await guarded(() => call("saveProject", { saveAs: false }));
    if (name) toast(`Saved ${name}`, "ok");
  } },
  { id: "file.saveAs", title: "Save project as…", group: "File", keys: "Ctrl+Shift+S", enabled: hasData, run: async () => {
    const name = await guarded(() => call("saveProject", { saveAs: true }));
    if (name) toast(`Saved ${name}`, "ok");
  } },
  { id: "file.reload", title: "Reload changed files", group: "File", keys: "Ctrl+R", icon: "reload", enabled: hasData, run: async () => toast(`Reloaded ${await call("reloadAll")} file(s)`, "ok") },
  { id: "file.newColumn", title: "New computed column…", group: "Data", icon: "function", enabled: hasData, run: (label) => openNewColumn(label) },
  { id: "file.clear", title: "Close all data", group: "File", enabled: hasData, run: async () => {
    if (app.view.dirty && !(await confirm("Close all data?", "Unsaved changes will be lost. This cannot be undone.", "Close", true))) return;
    await call("clearFiles");
    select(null);
    forgetView();
  } },
  { id: "template.save", title: "Save style template…", group: "File", run: async () => {
    const path = await guarded(() => call("saveTemplate"));
    if (path) toast("Template saved", "ok");
  } },
  { id: "template.load", title: "Apply style template…", group: "File", run: async () => {
    const name = await guarded(() => call("loadTemplate"));
    if (name) toast(`Applied ${name}`, "ok");
  } },
  { id: "app.quit", title: "Quit", group: "File", keys: "Ctrl+Q", run: async () => {
    if (app.view?.dirty && !(await confirm("Quit Alekhyam?", "You have unsaved changes.", "Quit", true))) return;
    invoke("quitApp");
  } },

  { id: "edit.undo", title: "Undo", group: "Edit", keys: "Ctrl+Z", icon: "undo", enabled: () => app.view?.canUndo, run: () => call("undo") },
  { id: "edit.redo", title: "Redo", group: "Edit", keys: "Ctrl+Y", icon: "redo", enabled: () => app.view?.canRedo, run: () => call("redo") },
  { id: "edit.delete", title: "Delete selection", group: "Edit", keys: "Delete", icon: "trash", enabled: () => !!app.selection, run: deleteSelection },
  { id: "edit.duplicate", title: "Duplicate selection", group: "Edit", keys: "Ctrl+D", icon: "copy", enabled: () => !!app.selection && app.selection.kind !== "comparison", run: duplicateSelection },
  { id: "edit.deselect", title: "Select the figure", group: "Edit", keys: "Escape", icon: "figure", run: () => select(null) },
  { id: "layer.front", title: "Bring to front", group: "Arrange", keys: "]", icon: "toFront", enabled: isLayer, run: () => moveLayer("front") },
  { id: "layer.forward", title: "Bring forward", group: "Arrange", keys: "Ctrl+]", icon: "forwardOne", enabled: isLayer, run: () => moveLayer("forward") },
  { id: "layer.backward", title: "Send backward", group: "Arrange", keys: "Ctrl+[", icon: "backwardOne", enabled: isLayer, run: () => moveLayer("backward") },
  { id: "layer.back", title: "Send to back", group: "Arrange", keys: "[", icon: "toBack", enabled: isLayer, run: () => moveLayer("back") },

  { id: "add.series", title: "Add series", group: "Add", icon: "line", enabled: hasData, run: () => addAndSelect("series", "addSeries") },
  { id: "add.allColumns", title: "Add a series for every column", group: "Add", icon: "layers", enabled: hasData, run: async () => {
    try {
      toast(`Added ${await call("addAllColumns")} series`, "ok");
    } catch (e) {
      toast(String(e));
    }
  } },
  { id: "add.fit", title: "Add curve fit", group: "Add", icon: "fitCurve", enabled: hasData, run: () => addAndSelect("fit", "addFit") },
  { id: "add.comparison", title: "Add comparison", group: "Add", icon: "compare", enabled: hasData, run: () => addAndSelect("comparison", "addComparison") },
  { id: "add.hLine", title: "Add horizontal line", group: "Add", icon: "hLine", enabled: hasData, run: () => addRow("refLine", { orientation: "horizontal", position: 0, color: null, linestyle: "--", linewidth: 1.5, alpha: 0.8, zorder: 2 }) },
  { id: "add.vLine", title: "Add vertical line", group: "Add", icon: "vLine", enabled: hasData, run: () => addRow("refLine", { orientation: "vertical", position: 0, color: null, linestyle: "--", linewidth: 1.5, alpha: 0.8, zorder: 2 }) },
  { id: "add.hBand", title: "Add horizontal band", group: "Add", icon: "band", enabled: hasData, run: () => addRow("fill", { orientation: "horizontal", start: 0, end: 1, color: null, alpha: 0.2, legendLabel: "", zorder: 1 }) },
  { id: "add.vBand", title: "Add vertical band", group: "Add", icon: "vBand", enabled: hasData, run: () => addRow("fill", { orientation: "vertical", start: 0, end: 1, color: null, alpha: 0.2, legendLabel: "", zorder: 1 }) },
  { id: "add.text", title: "Add text", group: "Add", icon: "text", enabled: hasData, run: () => addRow("annotation", { text: "Text", coordType: "axes", x: 0.5, y: 0.5, fontSize: 12, fontWeight: "normal", color: "#000000", rotation: 0, ha: "center", va: "center", zorder: 4 }).then(() => document.dispatchEvent(new CustomEvent("focus-inspector"))) },
  ...SHAPES.map(([kind, title]) => ({ id: `add.shape.${kind}`, title: `Add ${title.toLowerCase()}`, group: "Add", icon: kind, enabled: hasData, run: () => addAndSelect("shape", "addShape", { kind, aspect: axesAspect(), at: null }) })),
  { id: "add.image", title: "Add image…", group: "Add", icon: "image", enabled: hasData, run: () => addAndSelect("shape", "importImage", { aspect: axesAspect() }) },

  { id: "view.select", title: "Select tool", group: "View", keys: "V", icon: "cursor", run: () => setTool("select") },
  { id: "view.pan", title: "Pan tool", group: "View", keys: "H", icon: "hand", run: () => setTool("pan") },
  { id: "view.zoom", title: "Zoom tool", group: "View", keys: "Z", icon: "zoom", run: () => setTool("zoom") },
  { id: "view.reset", title: "Reset view", group: "View", keys: "0", icon: "fit", run: () => resetView() },
  { id: "view.redraw", title: "Redraw now", group: "View", keys: "Ctrl+Enter", icon: "reload", enabled: hasData, run: () => requestRender(true) },
  { id: "view.drawer", title: "Show / hide data table", group: "View", keys: "Ctrl+J", icon: "table", enabled: hasData, run: () => document.dispatchEvent(new CustomEvent("toggle-drawer")) },
  { id: "view.grid", title: "Toggle grid", group: "Figure", keys: "G", enabled: hasData, run: () => toggleUi("showGrid") },
  { id: "view.legend", title: "Toggle legend", group: "Figure", keys: "L", enabled: hasData, run: () => toggleUi("showLegend") },
  { id: "view.logX", title: "Toggle log scale on x", group: "Figure", enabled: hasData, run: () => toggleUi("xLog") },
  { id: "view.logY", title: "Toggle log scale on y", group: "Figure", enabled: hasData, run: () => toggleUi("yLog") },
  { id: "view.theme.dark", title: "Theme: dark", group: "Settings", icon: "moon", run: () => updateSettings({ theme: "dark" }) },
  { id: "view.theme.light", title: "Theme: light", group: "Settings", icon: "sun", run: () => updateSettings({ theme: "light" }) },
  { id: "view.theme.system", title: "Theme: follow system", group: "Settings", run: () => updateSettings({ theme: "system" }) },

  { id: "export.open", title: "Export figure…", group: "Export", keys: "Ctrl+E", icon: "export", enabled: () => app.hasPlot, run: () => openExport() },
  { id: "export.copy", title: "Copy figure to clipboard", group: "Export", keys: "Ctrl+Shift+C", icon: "clipboard", enabled: () => app.hasPlot, run: async () => {
    try {
      await invoke("copyPlot", figureSize());
      toast("Figure copied", "ok");
    } catch (e) {
      toast(`Copy failed: ${e}`, "error");
    }
  } },
  { id: "export.data", title: "Export plotted data as CSV…", group: "Export", icon: "table", enabled: hasData, run: async () => {
    try {
      const name = await invoke("exportData");
      if (name) toast(`Saved ${name}`, "ok");
    } catch (e) {
      toast(String(e));
    }
  } },

  { id: "app.settings", title: "Settings…", group: "Settings", keys: "Ctrl+,", icon: "settings", run: () => openSettings() },
  { id: "app.palette", title: "Search commands", group: "Help", keys: "Ctrl+K", icon: "search", hidden: true, run: () => document.dispatchEvent(new CustomEvent("open-palette")) },
  { id: "help.guide", title: "User guide", group: "Help", keys: "F1", icon: "help", run: () => openHelp() },
  { id: "help.shortcuts", title: "Keyboard shortcuts", group: "Help", keys: "?", run: () => openShortcuts() },
  { id: "help.about", title: "About Alekhyam", group: "Help", run: () => openAbout() },
];

export function command(id) {
  return COMMANDS.find((c) => c.id === id);
}

export function isEnabled(c) {
  return !c.enabled || !!c.enabled();
}

/** Run a command by id (ignored while disabled). */
export function run(id, arg) {
  const c = command(id);
  if (c && isEnabled(c)) return c.run(arg);
}

/** Palette-only extras: one entry per colour palette. */
export function paletteCommands() {
  return app.palettes.map((p) => ({
    id: `palette.${p}`, title: `Colour all series: ${p}`, group: "Figure", icon: "palette", enabled: hasData,
    run: () => call("applyPalette", { name: p }),
  }));
}

/** Menu items for a list of command ids (null = separator). */
export function menuItems(ids) {
  return ids.map((id) => {
    if (id === null) return { separator: true };
    if (typeof id === "object") return id;
    const c = command(id);
    return { label: c.title.replace(/…$/, "…"), icon: c.icon, keys: c.keys, disabled: !isEnabled(c), onClick: () => c.run() };
  });
}

// ── Keyboard ─────────────────────────────────────────────────────────

function matches(e, keys) {
  return keys.split(" / ").some((k) => {
    const parts = k.split("+");
    const key = parts.pop();
    const want = { ctrl: parts.includes("Ctrl"), shift: parts.includes("Shift"), alt: parts.includes("Alt") };
    if ((e.ctrlKey || e.metaKey) !== want.ctrl || e.altKey !== want.alt) return false;
    const pressed = e.key.length === 1 ? e.key.toUpperCase() : e.key;
    const target = key.length === 1 ? key.toUpperCase() : key;
    // Shifted symbols (?, ]) already encode Shift in the key itself.
    if (key.length === 1 && !/[A-Z0-9]/.test(target)) return pressed === target;
    return pressed === target && e.shiftKey === want.shift;
  });
}

export function installShortcuts(isTyping) {
  const extra = [{ keys: "Ctrl+Shift+Z", id: "edit.redo" }, { keys: "Backspace", id: "edit.delete" }, { keys: "PageUp", id: "layer.forward" }, { keys: "PageDown", id: "layer.backward" }, { keys: "Home", id: "view.reset" }];
  document.addEventListener("keydown", (e) => {
    if (document.querySelector(".backdrop")) return;
    const typing = isTyping(e);
    const all = [...COMMANDS.filter((c) => c.keys).map((c) => ({ keys: c.keys, id: c.id })), ...extra];
    for (const { keys, id } of all) {
      if (!matches(e, keys)) continue;
      const plain = !keys.includes("Ctrl") && keys !== "F1";
      // Plain keys and text-editing chords belong to a focused text field.
      if (typing && (plain || ["edit.undo", "edit.redo", "edit.duplicate"].includes(id))) return;
      if (id === "edit.deselect" && document.querySelector(".popover")) return;
      e.preventDefault();
      run(id);
      return;
    }
  });
}

export { selected, byId };
