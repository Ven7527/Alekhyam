// @ts-check
// The window's mirror of the session plus purely visual state (selection,
// tool, drawer). The engine is the source of truth for the document: edits
// are shown at once, committed in order, and replaced by what comes back.

import { invoke } from "./api.js";
import { deepClone } from "./dom.js";

/** Every layer kind, as the engine tags them (`layer.kind`). */
export const KINDS = ["series", "fit", "metric", "refLine", "band", "text", "shape", "image"];

/**
 * The panel new layers go to, pastes land in and pan/zoom acts on: the
 * one last clicked (outlined on the page when there are several).
 */
export const activePanel = (doc = app.view.doc) => doc.panels.find((p) => p.id === app.activePanelId) || doc.panels[0];

export function setActivePanel(id) {
  if (app.activePanelId === id) return;
  app.activePanelId = id;
  invoke("setActivePanel", { id }).catch(() => {});
  emit("selection");
}

/** A panel's name: its label, "Axes" when it is alone, "Inset in …". */
export function panelName(doc, p) {
  if (p.label && p.label.trim()) return `Panel ${p.label.trim()}`;
  if (p.place.type === "inset") {
    const host = doc.panels.find((h) => h.id === p.place.host);
    return host ? `Inset in ${panelName(doc, host).replace(/^Panel /, "")}` : "Inset";
  }
  const cells = doc.panels.filter((x) => x.place.type === "cell").sort((a, b) => a.place.row - b.place.row || a.place.col - b.place.col);
  if (cells.length < 2) return "Axes";
  return `Panel ${panelLetter(doc, cells.indexOf(p))}`;
}

/** The automatic label of the `index`-th panel, as the engine makes it. */
export function panelLetter(doc, index) {
  const style = doc.panelLabels?.style || "(a)";
  const upper = style.includes("A");
  let n = index;
  let letters = "";
  for (;;) {
    const c = String.fromCharCode(97 + (n % 26));
    letters = (upper ? c.toUpperCase() : c) + letters;
    if (n < 26) break;
    n = Math.floor(n / 26) - 1;
  }
  return /[aA]/.test(style) ? style.replace(upper ? "A" : "a", letters) : `(${letters})`;
}

/** The active panel's layers of one kind, in drawing order. */
export const layersOf = (kind, doc = app.view.doc) => activePanel(doc).layers.filter((l) => l.kind === kind);

/** Any layer by id, in any panel. */
export function findLayer(doc, id) {
  for (const p of doc.panels) {
    const l = p.layers.find((x) => x.id === id);
    if (l) return l;
  }
  return null;
}

/** The panel holding a layer. */
export const panelOf = (doc, id) => doc.panels.find((p) => p.layers.some((l) => l.id === id)) || null;

// The inspectors edit settings as flat keys (the names templates use):
// a panel's axes and legend, and the figure's page. These map the keys to
// where they live.
const PAGE_KEYS = { fontFamily: "font", figureWidth: "width", figureHeight: "height" };
const LEGEND_KEYS = { showLegend: "show", legendPos: "position", legendFrame: "frame", legendSize: "size" };

/** A panel's axes and legend settings, as flat keys. */
export function panelSettings(p) {
  const flat = { ...p.axes };
  for (const [k, v] of Object.entries(LEGEND_KEYS)) flat[k] = p.legend[v];
  return flat;
}

export function setPanelSetting(p, key, value) {
  if (key in LEGEND_KEYS) p.legend[LEGEND_KEYS[key]] = value;
  else p.axes[key] = value;
}

/** The page settings, as flat keys. */
export function figureSettings(doc = app.view.doc) {
  const flat = {};
  for (const [k, v] of Object.entries(PAGE_KEYS)) flat[k] = doc.page[v];
  return flat;
}

export function setFigureSetting(doc, key, value) {
  if (key in PAGE_KEYS) doc.page[PAGE_KEYS[key]] = value;
}

export const app = {
  /** @type {any} SessionView */
  view: null,
  /** @type {any} persisted user settings */
  settings: null,
  /** @type {string[]} */
  fonts: [],
  /** @type {string[]} */
  palettes: [],
  version: "",
  /** What the inspector edits: a layer, a panel ({kind: "panel"}), or
   * null for the figure itself. */
  selection: /** @type {{kind: string, id: number} | null} */ (null),
  /** See activePanel(). */
  activePanelId: /** @type {number|null} */ (null),
  /** File shown in the data drawer. */
  activeFile: /** @type {string|null} */ (null),
  /** Canvas tool: select | pan | zoom. */
  tool: "select",
  hasPlot: false,
};

const listeners = { view: new Set(), selection: new Set(), settings: new Set(), tool: new Set() };
/** @param {"view"|"selection"|"settings"|"tool"} what */
export function on(what, fn) {
  listeners[what].add(fn);
}
function emit(what) {
  for (const fn of listeners[what]) {
    try {
      fn(app);
    } catch (e) {
      console.error(e);
    }
  }
}

let renderHook = (_force) => {};
export function setRenderHook(fn) {
  renderHook = fn;
}

/** Redraw the figure; respects "redraw automatically" unless forced. */
export function requestRender(force = false) {
  if (!force && app.settings && !app.settings.autoPlot) return;
  renderHook(force);
}

/** The selected document entry, or null. */
export function selected(view = app.view) {
  const s = app.selection;
  if (!s || !view) return null;
  if (s.kind === "panel") return view.doc.panels.find((p) => p.id === s.id) || null;
  const l = findLayer(view.doc, s.id);
  return l && l.kind === s.kind ? l : null;
}

/** Select a layer, a panel, or (kind null) the figure. Selecting something
 * in a panel makes that panel active. */
export function select(kind, id) {
  const next = kind ? { kind, id } : null;
  if (app.view && next) {
    const panel = kind === "panel" ? id : panelOf(app.view.doc, id)?.id;
    if (panel != null && panel !== app.activePanelId) {
      app.activePanelId = panel;
      invoke("setActivePanel", { id: panel }).catch(() => {});
    }
  }
  if (JSON.stringify(next) === JSON.stringify(app.selection)) return;
  app.selection = next;
  emit("selection");
}

/** One level up: layer → its panel → the figure. */
export function selectParent() {
  const s = app.selection;
  if (!s) return;
  if (s.kind === "panel") return select(null);
  const p = panelOf(app.view.doc, s.id);
  select(p ? "panel" : null, p?.id);
}

export function setTool(tool) {
  app.tool = tool;
  emit("tool");
}

export function setView(view, { render = true, force = false } = {}) {
  app.view = view;
  // A deleted (or never chosen) active panel falls back to the engine's.
  if (!view.doc.panels.some((p) => p.id === app.activePanelId)) app.activePanelId = view.activePanel;
  if (app.selection && !selected(view)) {
    app.selection = null;
    emit("selection");
  }
  if (!view.files.some((f) => f.label === app.activeFile)) app.activeFile = view.files.length ? view.files[0].label : null;
  emit("view");
  if (render) requestRender(force);
}

let queue = Promise.resolve();

/**
 * Change the document. `mutate` edits a copy in place (return false to
 * abandon). The panels update at once; the figure redraws once the engine
 * has the change. `coalesce` merges a burst of edits into one undo step.
 * @param {(doc: any) => any} mutate
 * @param {{undo?: boolean, coalesce?: string|null, force?: boolean}} [opts]
 */
export function edit(mutate, { undo = true, coalesce = null, force = false } = {}) {
  const doc = deepClone(app.view.doc);
  if (mutate(doc) === false) return queue;
  app.view = { ...app.view, doc, dirty: true };
  emit("view");
  queue = queue
    .then(() => invoke("commitDoc", { doc, undoable: undo, coalesceKey: coalesce }))
    .then((v) => setView(v, { force }))
    .catch((e) => toastHook(String(e), "error"));
  return queue;
}

/**
 * Edit the selected layer (no-op if it vanished). For a panel or the
 * figure, `fn` gets their flat settings and changed keys are written back.
 */
export function editSelected(fn, opts = {}) {
  const s = app.selection;
  if (!s || s.kind === "panel") {
    // Settings: edit a flat copy and write back the keys that changed.
    return edit((d) => {
      const panel = s ? d.panels.find((p) => p.id === s.id) : null;
      if (s && !panel) return false;
      const before = panel ? panelSettings(panel) : figureSettings(d);
      const flat = structuredClone(before);
      if (fn(flat, d) === false) return false;
      let changed = false;
      for (const k of Object.keys(flat)) {
        if (JSON.stringify(flat[k]) !== JSON.stringify(before[k])) {
          if (panel) setPanelSetting(panel, k, flat[k]);
          else setFigureSetting(d, k, flat[k]);
          changed = true;
        }
      }
      return changed ? undefined : false;
    }, opts);
  }
  return edit((d) => {
    const e = findLayer(d, s.id);
    if (!e) return false;
    return fn(e, d);
  }, opts);
}

let toastHook = (_m, _k) => {};
export function setToastHook(fn) {
  toastHook = fn;
}
export function toast(message, kind = "info") {
  toastHook(message, kind);
}

/**
 * Run a command after queued edits. A returned SessionView, or a
 * `{view, result}` pair, refreshes the mirror; the result is returned.
 */
export async function call(command, args = {}) {
  await queue.catch(() => {});
  const r = await invoke(command, args);
  if (r && typeof r === "object" && "doc" in r && "files" in r) {
    setView(r);
    return r;
  }
  if (r && typeof r === "object" && "view" in r && "result" in r) {
    setView(r.view);
    return r.result;
  }
  return r;
}

export async function updateSettings(patch) {
  app.settings = await invoke("updateSettings", { patch });
  emit("settings");
  return app.settings;
}

export const hasData = () => !!app.view && app.view.files.length > 0;

/** Column options for pickers. */
export function columnOptions({ numericOnly = false } = {}) {
  const out = [];
  for (const f of app.view?.files || []) {
    for (const c of f.columns) {
      if (numericOnly && c.kind !== "numeric") continue;
      out.push({ value: [f.label, c.name], label: c.name, file: f.label, kind: c.kind });
    }
  }
  return out;
}

export const byId = (list, id) => list.find((e) => e.id === id);

const SHAPE_NAMES = { rect: "Rectangle", roundrect: "Rounded rectangle", ellipse: "Ellipse", triangle: "Triangle", pentagon: "Pentagon", hexagon: "Hexagon", star: "Star" };

/** A readable name for a layer: its own name, or one made from what it shows. */
export function entryName(kind, e) {
  if (e.name) return e.name;
  switch (kind) {
    case "series":
      return e.legendLabel || (e.xData && e.yData ? `${e.yData[1]} vs ${e.xData[1]}` : "New series");
    case "fit":
      return e.model ? `y = ${e.model}` : e.yData ? `Fit of ${e.yData[1]}` : "New fit";
    case "metric":
      return e.refData && e.cmpData ? `${e.cmpData[1]} vs ${e.refData[1]}` : "New comparison";
    case "refLine":
      return `${e.orientation === "horizontal" ? "y" : "x"} = ${Number(e.position.toPrecision(6))}`;
    case "band":
      return e.legendLabel || `${e.orientation === "horizontal" ? "y" : "x"} ${Number(e.start.toPrecision(5))} → ${Number(e.end.toPrecision(5))}`;
    case "text":
      return e.text || "Text";
    case "shape":
      return SHAPE_NAMES[e.shape] || "Shape";
    case "image":
      return "Image";
    default:
      return "";
  }
}
