// @ts-check
// The window's mirror of the session plus purely visual state (selection,
// tool, drawer). The engine is the source of truth for the document: edits
// are shown at once, committed in order, and replaced by what comes back.

import { invoke } from "./api.js";
import { deepClone } from "./dom.js";

/** Every layer kind, as the engine tags them (`layer.kind`). */
export const KINDS = ["series", "fit", "metric", "refLine", "band", "text", "shape", "image"];

/**
 * The panel new layers go to and the inspector edits. One panel for now;
 * with several, this becomes the panel the user picked.
 */
export const activePanel = (doc = app.view.doc) => doc.panels[0];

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

// The figure inspector edits page, axes and legend settings as one flat set
// of keys (the names templates use); these map them to where they live.
const PAGE_KEYS = { fontFamily: "font", figureWidth: "width", figureHeight: "height" };
const LEGEND_KEYS = { showLegend: "show", legendPos: "position", legendFrame: "frame", legendSize: "size" };

/** Page, axes and legend settings of the active panel, as flat keys. */
export function figureSettings(doc = app.view.doc) {
  const p = activePanel(doc);
  const flat = { ...p.axes };
  for (const [k, v] of Object.entries(PAGE_KEYS)) flat[k] = doc.page[v];
  for (const [k, v] of Object.entries(LEGEND_KEYS)) flat[k] = p.legend[v];
  return flat;
}

export function setFigureSetting(doc, key, value) {
  if (key in PAGE_KEYS) doc.page[PAGE_KEYS[key]] = value;
  else if (key in LEGEND_KEYS) activePanel(doc).legend[LEGEND_KEYS[key]] = value;
  else activePanel(doc).axes[key] = value;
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
  /** What the inspector edits; null means the figure itself. */
  selection: /** @type {{kind: string, id: number} | null} */ (null),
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
  const l = findLayer(view.doc, s.id);
  return l && l.kind === s.kind ? l : null;
}

export function select(kind, id) {
  const next = kind ? { kind, id } : null;
  if (JSON.stringify(next) === JSON.stringify(app.selection)) return;
  app.selection = next;
  emit("selection");
}

export function setTool(tool) {
  app.tool = tool;
  emit("tool");
}

export function setView(view, { render = true, force = false } = {}) {
  app.view = view;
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
 * Edit the selected layer (no-op if it vanished). With nothing selected,
 * `fn` gets the figure's flat settings and changed keys are written back.
 */
export function editSelected(fn, opts = {}) {
  const s = app.selection;
  if (!s) {
    return edit((d) => {
      const before = figureSettings(d);
      const flat = structuredClone(before);
      if (fn(flat, d) === false) return false;
      let changed = false;
      for (const k of Object.keys(flat)) {
        if (JSON.stringify(flat[k]) !== JSON.stringify(before[k])) {
          setFigureSetting(d, k, flat[k]);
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
