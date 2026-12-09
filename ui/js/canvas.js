// @ts-check
// The stage: the figure as a page, made directly editable.
//
// The engine renders SVG plus a layout (axes, scales, hit regions) in page
// pixels. Everything here works in those page pixels; when a fixed-size
// figure is shown scaled down, pointer positions are divided by the scale.
// Drags transform the live SVG group and commit once on release.

import { invoke } from "./api.js";
import { h, clamp, setChildren, isTyping, fromHtml, fileName } from "./dom.js";
import { icon } from "./icons.js";
import { app, on, edit, call, select, selected, setTool, setRenderHook, hasData, toast, activePanel, findLayer, setActivePanel } from "./store.js";
import { menu } from "./overlays.js";
import { iconButton } from "./controls.js";
import { run, menuItems } from "./commands.js";
import { SIZES } from "./inspector/figure.js";

const SVGNS = "http://www.w3.org/2000/svg";
const HANDLE_PX = 8;
const MIN_SHAPE = 0.03;
const SNAP_PX = 7;
const PAD = 28;
const PAD_BOTTOM = 72; // room for the tool strip
const GUIDE = "#e4572e";
const SELECT = "#5b7cfa";
const UNITS = { sw: [-1, -1], s: [0, -1], se: [1, -1], e: [1, 0], ne: [1, 1], n: [0, 1], nw: [-1, 1], w: [-1, 0] };
const OPPOSITE = { nw: "se", ne: "sw", sw: "ne", se: "nw", n: "s", s: "n", e: "w", w: "e" };
const CURSOR = { n: "ns-resize", s: "ns-resize", e: "ew-resize", w: "ew-resize", nw: "nwse-resize", se: "nwse-resize", ne: "nesw-resize", sw: "nesw-resize" };

/** @type {HTMLElement} */ let stage;
/** @type {HTMLElement} */ let page;
/** @type {HTMLElement} */ let figure;
/** @type {SVGSVGElement} */ let overlay;
/** @type {HTMLElement} */ let readout;
/** @type {HTMLElement} */ let sizeChip;
/** @type {HTMLElement} */ let warning;
/** @type {HTMLElement} */ let welcome;
/** @type {HTMLElement} */ let strip;
let layout = /** @type {any} */ (null);
/** The active panel's layout: axes, scales and hit regions. */
const P = () => layout?.panels.find((p) => p.id === app.activePanelId) || layout?.panels[0];

/** The panel whose cell is under a page point (insets above their hosts). */
function panelAt(x, y) {
  const inside = (r) => x >= r.x0 && x <= r.x1 && y >= r.y0 && y <= r.y1;
  return layout ? [...layout.panels].reverse().find((p) => inside(p.cell)) || null : null;
}

/** Make the panel under the pointer the active one. */
function focusPanelAt(x, y) {
  const p = panelAt(x, y);
  if (p && p.id !== app.activePanelId) setActivePanel(p.id);
}
let scale = 1;
let pageSize = { w: 800, h: 600 };
let drag = /** @type {any} */ (null);
let busy = false;
let again = false;
let deferred = false;
let hoverSeq = 0;
let lastHover = /** @type {any} */ (null);
let lastNudge = 0;
let nudgeKey = "";
let history = [null];
let historyAt = 0;
const toolButtons = {};

// ── Build ────────────────────────────────────────────────────────────

export function buildStage() {
  figure = h("div", { id: "figure" });
  overlay = /** @type {any} */ (document.createElementNS(SVGNS, "svg"));
  overlay.id = "overlay";
  page = h("div", { id: "page" }, figure, overlay);
  readout = h("div", { class: "readout" }, "");
  const tool = (name, iconName, tip, keys) => {
    const b = iconButton(iconName, tip, () => setTool(name), { keys });
    toolButtons[name] = b;
    return b;
  };
  toolButtons.back = iconButton("back", "Previous view", () => stepHistory(-1));
  toolButtons.forward = iconButton("forward", "Next view", () => stepHistory(1));
  strip = h("div", { class: "toolstrip" },
    tool("select", "cursor", "Select and move", "V"),
    tool("pan", "hand", "Pan", "H"),
    tool("zoom", "zoom", "Zoom to a rectangle", "Z"),
    h("div", { class: "sep" }),
    toolButtons.back, toolButtons.forward,
    iconButton("fit", "Reset view", () => resetView(), { keys: "0" }),
    h("div", { class: "sep" }),
    readout,
    h("div", { class: "sep" }),
    (sizeChip = h("button", { class: "sizeChip", "data-tip": "Figure size", "data-menu-anchor": "1", onclick: () => sizeMenu() })),
    h("div", { class: "sep" }),
    iconButton("clipboard", "Copy figure to clipboard", () => run("export.copy"), { keys: "Ctrl+Shift+C" }));
  warning = h("div", { class: "warning hidden" });
  welcome = h("div", { class: "welcome hidden" });
  stage = h("section", { id: "stage", tabindex: "0" }, page, warning, strip, welcome);

  stage.addEventListener("pointerdown", onDown);
  stage.addEventListener("pointermove", onMove);
  stage.addEventListener("pointerup", onUp);
  stage.addEventListener("pointercancel", () => cancelDrag());
  stage.addEventListener("pointerleave", () => !drag && (clearHover(), (readout.textContent = "")));
  stage.addEventListener("dblclick", onDoubleClick);
  stage.addEventListener("contextmenu", (e) => e.preventDefault());
  stage.addEventListener("keydown", onKey);
  stage.addEventListener("wheel", onWheel, { passive: false });
  new ResizeObserver(() => render()).observe(stage);

  setRenderHook(() => render());
  on("selection", () => drawOverlay());
  on("tool", () => {
    for (const t of ["select", "pan", "zoom"]) toolButtons[t].classList.toggle("active", app.tool === t);
    stage.style.cursor = "";
  });
  on("view", () => updateWelcome());
  toolButtons.select.classList.add("active");
  updateHistoryButtons();
  return stage;
}

// ── Layout & rendering ───────────────────────────────────────────────

/** Figure size in page pixels (1 in = 100 px, as the engine assumes). */
export function figureSize() {
  return { widthPx: Math.round(pageSize.w), heightPx: Math.round(pageSize.h) };
}

/**
 * The current layout, scale and page box. For the window tests, which turn
 * figure coordinates into pointer positions; nothing in the app uses it.
 */
export function geometry() {
  return { layout, scale, page: page?.getBoundingClientRect() };
}

/** Axes width ÷ height in pixels, so new shapes can start visually square. */
export function axesAspect() {
  if (!layout) return 1;
  const a = P().axes;
  return a.y1 > a.y0 ? (a.x1 - a.x0) / (a.y1 - a.y0) : 1;
}

function placePage() {
  const r = stage.getBoundingClientRect();
  const availW = Math.max(160, r.width - 2 * PAD);
  const availH = Math.max(120, r.height - PAD - PAD_BOTTOM);
  const pg = app.view?.doc.page;
  const fixed = pg && pg.width > 0 && pg.height > 0;
  if (fixed) {
    pageSize = { w: pg.width * 100, h: pg.height * 100 };
    scale = Math.min(1, availW / pageSize.w, availH / pageSize.h);
  } else {
    pageSize = { w: Math.floor(availW), h: Math.floor(availH) };
    scale = 1;
  }
  const w = pageSize.w * scale;
  const hgt = pageSize.h * scale;
  Object.assign(page.style, {
    left: `${Math.round((r.width - w) / 2)}px`,
    top: `${Math.round(PAD + (availH - hgt) / 2)}px`,
    width: `${pageSize.w}px`,
    height: `${pageSize.h}px`,
    transform: `scale(${scale})`,
  });
  page.classList.toggle("transparent", !!app.settings?.exportTransparent);
  const inches = `${(pageSize.w / 100).toFixed(2)} × ${(pageSize.h / 100).toFixed(2)} in`;
  setChildren(sizeChip, h("span", {}, inches), h("span", { class: "mode" }, fixed ? `${Math.round(scale * 100)}%` : "fit"));
}

/** Fit the window, a preset, or a custom size. */
function sizeMenu() {
  const pg = app.view.doc.page;
  const fixed = pg.width > 0 && pg.height > 0;
  const setSize = (w, hh) => edit((d) => {
    d.page.width = w;
    d.page.height = hh;
  }, { force: true });
  menu([
    { label: "Fit the window", checked: !fixed, onClick: () => setSize(0, 0) },
    { heading: "Fixed size" },
    ...SIZES.map(([label, w, hh]) => ({ label: `${label} · ${w} × ${hh} in`, checked: fixed && pg.width === w && pg.height === hh, onClick: () => setSize(w, hh) })),
    { separator: true },
    { label: "Custom size…", icon: "settings", onClick: () => {
      select(null);
      document.dispatchEvent(new CustomEvent("show-figure-size"));
    } },
  ], sizeChip.getBoundingClientRect());
}

// The figure arrives in parts, one per panel, keyed by their drawing; the
// engine leaves out the parts this page already shows. Only panels whose
// key changed are replaced in the DOM.
/** @type {Map<string, string>} */
let parts = new Map();
let shownHead = "";

function applyParts(r) {
  const svgOf = (p) => p.svg ?? parts.get(p.key) ?? "";
  const next = new Map(r.parts.map((p) => [p.key, svgOf(p)]));
  const root = figure.firstElementChild;
  const shown = root ? [...root.querySelectorAll(":scope > g[data-part]")] : [];
  const keys = r.parts.map((p) => p.key);
  if (r.head !== shownHead || !root || shown.length !== keys.length) {
    figure.innerHTML = r.head + keys.map((k) => next.get(k)).join("") + "</svg>";
  } else {
    const range = document.createRange();
    range.selectNodeContents(root);
    keys.forEach((k, i) => {
      if (shown[i].dataset.key === k) return;
      const fresh = range.createContextualFragment(next.get(k) || "").firstElementChild;
      if (fresh) shown[i].replaceWith(fresh);
    });
  }
  figure.firstElementChild?.querySelectorAll(":scope > g[data-part]").forEach((g, i) => (g.dataset.key = keys[i]));
  shownHead = r.head;
  parts = next;
}

/** Render now; overlapping requests collapse into one follow-up. */
export async function render() {
  if (!app.view || !stage) return;
  if (drag && drag.kind !== "pan") {
    deferred = true;
    return;
  }
  if (busy) {
    again = true;
    return;
  }
  busy = true;
  try {
    placePage();
    const r = await invoke("render", { ...figureSize(), transparent: !!app.settings?.exportTransparent, have: [...parts.keys()] });
    if (!drag || drag.kind === "pan") {
      applyParts(r);
      layout = r.layout;
      app.hasPlot = r.hasPlot;
      setWarning(r.warning);
      drawOverlay();
    }
  } catch (e) {
    setWarning(`Could not draw the figure: ${e}`);
  } finally {
    busy = false;
    if (again) {
      again = false;
      render();
    }
  }
}

function setWarning(text) {
  warning.classList.toggle("hidden", !text);
  if (text) setChildren(warning, fromHtml(icon("warning")), h("span", {}, text));
}

function updateWelcome() {
  const show = !hasData();
  welcome.classList.toggle("hidden", !show);
  for (const el of [page, strip]) el.classList.toggle("hidden", show);
  if (!show) return;
  const recent = (app.settings?.recentFiles || []).slice(0, 6);
  setChildren(
    welcome,
    h("div", { class: "welcomeCard" },
      h("div", { class: "welcomeHead" }, h("img", { src: "assets/alekhyam.svg", alt: "" }),
        h("div", {}, h("h1", {}, "Start a figure"), h("p", {}, "Open a data file, or drop it anywhere in this window."))),
      h("div", { class: "dropZone" },
        fromHtml(icon("drop")),
        h("div", { class: "big" }, "Drop CSV, TXT, NPY, NPZ or .plot files"),
        h("div", { class: "row" },
          h("button", { class: "btn primary", onclick: () => run("file.open") }, fromHtml(icon("open")), "Open data…"),
          h("button", { class: "btn", onclick: () => run("file.openProject") }, "Open project…"))),
      recent.length
        ? h("div", { class: "recent" }, h("div", { class: "menuLabel" }, "Recent files"),
            recent.map((p) => h("div", { class: "item", "data-tip": p, onclick: () => run("file.openRecent", p) },
              h("span", { class: "glyph", html: icon("file") }), h("span", { class: "text" }, fileName(p)), h("span", { class: "meta" }, p.replace(/[\\/][^\\/]*$/, "")))))
        : null,
      h("div", { class: "tips" },
        h("div", { class: "tip" }, h("b", {}, "Everything is a layer"), "Series, fits, lines, text and shapes are listed on the left; select one to edit it on the right."),
        h("div", { class: "tip" }, h("b", {}, "Edit on the figure"), "Drag text, lines, the legend and shapes. Click a point to select its series."),
        h("div", { class: "tip" }, h("b", {}, "Find anything"), h("span", {}, "Press "), h("kbd", {}, "Ctrl K"), h("span", {}, " to search every command.")))),
  );
}

// ── Geometry (page pixels) ───────────────────────────────────────────

const A = () => P().axes;
const aw = () => P().axes.x1 - P().axes.x0;
const ah = () => P().axes.y1 - P().axes.y0;
const fracToPx = (fx, fy) => [A().x0 + fx * aw(), A().y1 - fy * ah()];
const pxToFrac = (px, py) => [(px - A().x0) / aw(), (A().y1 - py) / ah()];

function toPx(m, v) {
  const t = (x) => (m.log ? (x > 0 ? Math.log10(x) : NaN) : x);
  return m.p0 + ((t(v) - t(m.min)) / (t(m.max) - t(m.min))) * (m.p1 - m.p0);
}

function fromPx(m, p) {
  const t = (x) => (m.log ? Math.log10(x) : x);
  const v = t(m.min) + ((p - m.p0) / (m.p1 - m.p0)) * (t(m.max) - t(m.min));
  return m.log ? 10 ** v : v;
}

const inAxes = (x, y) => layout && !layout.placeholder && x >= A().x0 && x <= A().x1 && y >= A().y0 && y <= A().y1;

function point(e) {
  const r = page.getBoundingClientRect();
  return [(e.clientX - r.left) / scale, (e.clientY - r.top) / scale];
}

function inPoly(x, y, poly) {
  let inside = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i];
    const [xj, yj] = poly[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}

const isShape = (l) => l.kind === "shape" || l.kind === "image";

/** Shapes and images of the active panel, in drawing order. */
function drawnShapes() {
  return activePanel().layers.filter((l) => isShape(l) && l.show);
}

function handles(s) {
  const [cx, cy] = fracToPx(s.x + s.w / 2, s.y + s.h / 2);
  const hw = (s.w / 2) * aw();
  const hh = (s.h / 2) * ah();
  const th = ((s.angle || 0) * Math.PI) / 180;
  const at = (vx, vy) => [cx + vx * Math.cos(th) - vy * Math.sin(th), cy - (vx * Math.sin(th) + vy * Math.cos(th))];
  const out = {};
  for (const [n, [ux, uy]] of Object.entries(UNITS)) out[n] = at(ux * hw, uy * hh);
  if (s.kind !== "image") out.rot = at(0, hh + 26);
  return out;
}

function shapeContains(s, x, y) {
  const [cx, cy] = fracToPx(s.x + s.w / 2, s.y + s.h / 2);
  const th = ((s.angle || 0) * Math.PI) / 180;
  const dx = x - cx;
  const dy = cy - y;
  const lx = dx * Math.cos(th) + dy * Math.sin(th);
  const ly = -dx * Math.sin(th) + dy * Math.cos(th);
  const hw = (s.w / 2) * aw();
  const hh = (s.h / 2) * ah();
  if (s.shape === "ellipse") return (lx / hw) ** 2 + (ly / hh) ** 2 <= 1;
  return Math.abs(lx) <= hw && Math.abs(ly) <= hh;
}

function selectedShape() {
  return app.selection && isShape(app.selection) ? selected() : null;
}

function handleAt(x, y) {
  const s = selectedShape();
  if (!s || s.locked || !s.show) return null;
  const tol = HANDLE_PX / scale;
  for (const [n, [px, py]] of Object.entries(handles(s))) if (Math.abs(px - x) <= tol && Math.abs(py - y) <= tol) return n;
  return null;
}

function shapeAt(x, y) {
  if (!inAxes(x, y)) return null;
  const shapes = drawnShapes();
  for (let i = shapes.length - 1; i >= 0; i--) if (!shapes[i].locked && shapeContains(shapes[i], x, y)) return shapes[i];
  return null;
}

function hitAt(x, y) {
  if (!layout) return null;
  const hits = P().hits.filter((t) => t.kind !== "legendEntry");
  for (let i = hits.length - 1; i >= 0; i--) if (inPoly(x, y, hits[i].poly)) return hits[i];
  return null;
}

const legendEntryAt = (x, y) => P()?.hits.find((t) => t.kind === "legendEntry" && inPoly(x, y, t.poly)) || null;

// ── Overlay: selection, guides, hover ────────────────────────────────

function svg(tag, attrs) {
  const el = document.createElementNS(SVGNS, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v));
  return el;
}

function selectionHit() {
  const s = app.selection;
  if (!s || !layout) return null;
  const kind = { text: "annotation", refLine: "refline", metric: "metric" }[s.kind];
  return kind ? P().hits.filter((t) => t.kind === kind && t.id === s.id) : null;
}

function drawOverlay(extra = []) {
  overlay.replaceChildren();
  if (!layout) return;
  overlay.setAttribute("width", String(layout.width));
  overlay.setAttribute("height", String(layout.height));
  const k = 1 / scale;
  // With several panels, outline the one new layers and edits go to.
  if (layout.panels.length > 1 && P()) {
    const c = P().cell;
    overlay.append(svg("rect", { x: c.x0 + 2 * k, y: c.y0 + 2 * k, width: c.x1 - c.x0 - 4 * k, height: c.y1 - c.y0 - 4 * k, rx: 6 * k, fill: "none", stroke: SELECT, "stroke-opacity": 0.55, "stroke-width": 1.25 * k, "stroke-dasharray": `${5 * k} ${4 * k}`, "data-active-panel": P().id }));
  }
  const hits = drag ? null : selectionHit();
  for (const t of hits || []) {
    overlay.append(svg("polygon", { points: t.poly.map((p) => p.join(",")).join(" "), fill: "rgba(91,124,250,0.06)", stroke: SELECT, "stroke-width": 1.5 * k, "stroke-dasharray": `${4 * k} ${3 * k}` }));
  }
  const s = selectedShape();
  if (s && s.show && !s.locked) {
    const d = handles(drag?.shape && drag.id === s.id ? drag.live : s);
    overlay.append(svg("polygon", { points: ["sw", "se", "ne", "nw"].map((n) => d[n].join(",")).join(" "), fill: "none", stroke: SELECT, "stroke-width": k }));
    if (d.rot) overlay.append(svg("line", { x1: d.n[0], y1: d.n[1], x2: d.rot[0], y2: d.rot[1], stroke: SELECT, "stroke-width": 1.4 * k }));
    for (const n of Object.keys(UNITS)) overlay.append(svg("rect", { x: d[n][0] - 4 * k, y: d[n][1] - 4 * k, width: 8 * k, height: 8 * k, rx: 1.5 * k, fill: "#fff", stroke: SELECT, "stroke-width": 1.5 * k }));
    if (d.rot) overlay.append(svg("circle", { cx: d.rot[0], cy: d.rot[1], r: 5 * k, fill: SELECT, stroke: "#fff", "stroke-width": 1.5 * k }));
  }
  for (const el of extra) overlay.append(el);
}

function guides(gx, gy) {
  const out = [];
  const st = { stroke: GUIDE, "stroke-width": 1.2 / scale, "stroke-dasharray": `${5 / scale} ${4 / scale}` };
  if (gx !== null) out.push(svg("line", { x1: fracToPx(gx, 0)[0], y1: A().y0, x2: fracToPx(gx, 0)[0], y2: A().y1, ...st }));
  if (gy !== null) out.push(svg("line", { x1: A().x0, y1: fracToPx(0, gy)[1], x2: A().x1, y2: fracToPx(0, gy)[1], ...st }));
  return out;
}

function snap(xs, ys, excludeId, off) {
  if (off) return { dx: 0, dy: 0, gx: null, gy: null };
  const tx = new Set([0, 0.5, 1]);
  const ty = new Set([0, 0.5, 1]);
  for (const s of activePanel().layers.filter(isShape)) {
    if (s.id === excludeId || s.locked || !s.show) continue;
    [s.x, s.x + s.w / 2, s.x + s.w].forEach((v) => tx.add(v));
    [s.y, s.y + s.h / 2, s.y + s.h].forEach((v) => ty.add(v));
  }
  const best = (pts, targets, tol) => {
    let d = 0;
    let g = null;
    let b = tol;
    for (const p of pts) for (const t of targets) if (Math.abs(t - p) < b) [b, d, g] = [Math.abs(t - p), t - p, t];
    return [d, g];
  };
  const [dx, gx] = best(xs, tx, SNAP_PX / scale / aw());
  const [dy, gy] = best(ys, ty, SNAP_PX / scale / ah());
  return { dx, dy, gx, gy };
}

function clearHover() {
  hoverSeq++;
  lastHover = null;
  if (overlay.querySelector(".hover")) drawOverlay();
}

let hoverPending = null;
function hover(x, y) {
  if (!inAxes(x, y) || handleAt(x, y) || shapeAt(x, y) || hitAt(x, y)) return clearHover();
  const first = !hoverPending;
  hoverPending = [x, y];
  if (!first) return;
  requestAnimationFrame(async () => {
    const [qx, qy] = hoverPending;
    hoverPending = null;
    const seq = ++hoverSeq;
    let info = null;
    try {
      info = await invoke("hover", { x: qx, y: qy });
    } catch {}
    if (seq !== hoverSeq || drag) return;
    lastHover = info;
    if (!info) return drawOverlay();
    const k = layout.pxPerPt;
    const marker = svg("circle", { class: "hover", cx: info.px, cy: info.py, r: 4.5 * k, fill: "none", stroke: info.color, "stroke-width": 2 * k });
    const g = svg("g", { class: "hover" });
    const text = svg("text", { "font-size": 9 * k, fill: "#1a1a1a", "font-family": "DejaVu Sans, sans-serif" });
    [info.label, `x = ${info.xText}`, `y = ${info.yText}`].forEach((line, i) => {
      const t = svg("tspan", { x: 0, dy: i ? 11 * k : 0 });
      t.textContent = line;
      text.append(t);
    });
    g.append(text);
    drawOverlay([marker, g]);
    const bb = text.getBBox();
    const pad = 4 * k;
    g.insertBefore(svg("rect", { x: bb.x - pad, y: bb.y - pad, width: bb.width + 2 * pad, height: bb.height + 2 * pad, rx: 4, fill: "#fffbe6", "fill-opacity": 0.96, stroke: "#e4b400" }), text);
    let ox = info.px + 12 * k - (bb.x - pad);
    let oy = info.py - 12 * k - (bb.y + bb.height + pad);
    if (ox + bb.width + 2 * pad > layout.width) ox = info.px - 12 * k - bb.width - pad;
    if (oy < 0) oy = info.py + 12 * k + pad;
    g.setAttribute("transform", `translate(${ox} ${oy})`);
  });
}

function updateReadout(x, y) {
  if (!inAxes(x, y)) return (readout.textContent = "");
  const f = (v) => (Math.abs(v) >= 1e5 || (Math.abs(v) < 1e-3 && v !== 0) ? v.toExponential(3) : String(Number(v.toPrecision(5))));
  const xv = fromPx(P().x, x);
  const xs = P().xIsDate ? new Date(xv * 1000).toISOString().replace("T", " ").slice(0, 16) : f(xv);
  readout.textContent = `x ${xs}   y ${f(fromPx(P().y, y))}${P().y2 ? `   y₂ ${f(fromPx(P().y2, y))}` : ""}`;
}

function updateCursor(x, y) {
  if (!layout || layout.placeholder) return (stage.style.cursor = "");
  if (app.tool !== "select") return (stage.style.cursor = inAxes(x, y) ? (app.tool === "pan" ? "grab" : "crosshair") : "");
  const hnd = handleAt(x, y);
  if (hnd === "rot") return (stage.style.cursor = "crosshair");
  if (hnd) return (stage.style.cursor = CURSOR[hnd]);
  if (shapeAt(x, y)) return (stage.style.cursor = "move");
  stage.style.cursor = hitAt(x, y) ? "grab" : "";
}

// ── Pointer ──────────────────────────────────────────────────────────

function capture(e) {
  try {
    stage.setPointerCapture(e.pointerId);
  } catch {}
}

function onDown(e) {
  if (/** @type {HTMLElement} */ (e.target).closest(".toolstrip, .welcome, .warning")) return;
  stage.focus({ preventScroll: true });
  if (!layout || !hasData()) return;
  const [x, y] = point(e);
  // A selected shape's handles win, even where they reach past its panel.
  const onHandle = app.tool === "select" && e.button === 0 && handleAt(x, y);
  if (!onHandle) focusPanelAt(x, y);
  if (e.button === 2) return contextMenu(e, x, y);
  if (e.button !== 0) return;
  clearHover();
  if (app.tool !== "select") {
    if (inAxes(x, y)) {
      drag = { kind: app.tool, start: [x, y], view: limits(), moved: false };
      capture(e);
    }
    return;
  }
  // Shapes first: handles can sit outside the axes.
  const hnd = handleAt(x, y);
  const sel = selectedShape();
  if (hnd && sel) {
    drag = { shape: true, mode: hnd === "rot" ? "rotate" : "resize", handle: hnd, id: sel.id, orig: { ...sel }, live: { ...sel }, anchor: handles(sel)[OPPOSITE[hnd]], start: [x, y], moved: false };
    drag.group = figure.querySelector(`[data-shape="${sel.id}"]`);
    drag.base = drag.group?.getAttribute("transform") || "";
    return capture(e);
  }
  const s = shapeAt(x, y);
  if (s) {
    select(s.kind, s.id);
    const [fx, fy] = pxToFrac(x, y);
    drag = { shape: true, mode: "move", id: s.id, orig: { ...s }, live: { ...s }, grab: [fx - s.x, fy - s.y], start: [x, y], moved: false };
    drag.group = figure.querySelector(`[data-shape="${s.id}"]`);
    drag.base = drag.group?.getAttribute("transform") || "";
    return capture(e);
  }
  const t = hitAt(x, y);
  if (t) {
    const entry = t.kind === "legend" ? legendEntryAt(x, y) : null;
    if (t.kind === "annotation") select("text", t.id);
    else if (t.kind === "metric") select("metric", t.id);
    else if (t.kind === "refline") select("refLine", t.id);
    else if (entry) select("series", entry.id);
    else select(null);
    const selector = { annotation: `[data-ann="${t.id}"]`, metric: `[data-metric="${t.id}:${t.key}"]`, refline: `[data-ref="${t.id}"]`, legend: "[data-legend]" }[t.kind];
    const group = figure.querySelector(selector);
    drag = { kind: t.kind, target: t, start: [x, y], moved: false, group, base: group?.getAttribute("transform") || "" };
    stage.style.cursor = "grabbing";
    return capture(e);
  }
  // A click near a data point selects its series; on empty axes, the
  // panel; on the page margin, the figure.
  if (lastHover?.seriesId) select("series", lastHover.seriesId);
  else if (inAxes(x, y)) select("panel", P().id);
  else select(null);
}

function onMove(e) {
  const [x, y] = point(e);
  if (!drag) {
    updateCursor(x, y);
    updateReadout(x, y);
    if (app.tool === "select") hover(x, y);
    return;
  }
  if (!drag.moved && Math.hypot(x - drag.start[0], y - drag.start[1]) * scale < 3) return;
  drag.moved = true;
  if (drag.kind === "pan") return pan(x, y);
  if (drag.kind === "zoom") return drawOverlay([svg("rect", zoomRect(x, y))]);
  if (drag.shape) return moveShape(x, y, e);
  moveElement(x, y, e);
}

function onUp(e) {
  if (!drag) return;
  const d = drag;
  const [x, y] = point(e);
  drag = null;
  stage.style.cursor = "";
  if (deferred) {
    deferred = false;
    queueMicrotask(() => render());
  }
  if (d.kind === "zoom") return finishZoom(d, x, y);
  if (d.kind === "pan") return d.moved && pendingView && pushHistory(pendingView);
  drawOverlay();
  if (!d.moved) return;
  if (d.shape) {
    const s = d.live;
    edit((doc) => {
      const t = findLayer(doc, d.id);
      if (!t) return false;
      if (d.mode === "rotate") t.angle = Math.round(s.angle * 100) / 100;
      else Object.assign(t, { x: r4(s.x), y: r4(s.y), w: r4(s.w), h: r4(s.h) });
    }, { force: true });
    return;
  }
  commitElement(d);
}

function cancelDrag() {
  if (drag?.group) drag.group.setAttribute("transform", drag.base);
  drag = null;
  drawOverlay();
}

const r4 = (v) => Math.round(v * 1e4) / 1e4;

function onDoubleClick(e) {
  if (!layout || app.tool !== "select") return;
  const [x, y] = point(e);
  const entry = legendEntryAt(x, y);
  if (entry) {
    edit((d) => {
      const s = findLayer(d, entry.id);
      if (!s) return false;
      s.show = !s.show;
    }, { force: true });
    return;
  }
  const t = hitAt(x, y);
  if (t?.kind === "annotation") document.dispatchEvent(new CustomEvent("focus-inspector"));
}

// ── Shape drags ──────────────────────────────────────────────────────

function moveShape(x, y, e) {
  const d = drag;
  const s = d.live;
  let extra = [];
  if (d.mode === "move") {
    const [fx, fy] = pxToFrac(x, y);
    const nx = clamp(fx - d.grab[0], 0, Math.max(0, 1 - d.orig.w));
    const ny = clamp(fy - d.grab[1], 0, Math.max(0, 1 - d.orig.h));
    const sn = snap([nx, nx + d.orig.w / 2, nx + d.orig.w], [ny, ny + d.orig.h / 2, ny + d.orig.h], d.id, e.altKey);
    s.x = nx + sn.dx;
    s.y = ny + sn.dy;
    extra = guides(sn.gx, sn.gy);
  } else if (d.mode === "resize") {
    Object.assign(s, resize(d, x, y, e.ctrlKey || e.metaKey));
  } else {
    const [cx, cy] = fracToPx(s.x + s.w / 2, s.y + s.h / 2);
    let a = (Math.atan2(cy - y, x - cx) * 180) / Math.PI - 90;
    if (e.ctrlKey || e.metaKey) a = Math.round(a / 15) * 15;
    s.angle = ((a % 360) + 360) % 360;
  }
  if (d.group) {
    const k = layout.pxPerPt;
    const o = d.orig;
    const [ocx, ocy] = fracToPx(o.x + o.w / 2, o.y + o.h / 2).map((v) => v / k);
    const [ncx, ncy] = fracToPx(s.x + s.w / 2, s.y + s.h / 2).map((v) => v / k);
    const angle = o.kind === "image" ? 0 : s.angle || 0;
    d.group.setAttribute("transform", `translate(${ncx} ${ncy}) rotate(${-angle}) scale(${o.w ? s.w / o.w : 1} ${o.h ? s.h / o.h : 1}) translate(${-ocx} ${-ocy})`);
  }
  drawOverlay(extra);
}

/** Resize keeping the opposite handle fixed on screen (rotation-aware). */
function resize(d, mx, my, lock) {
  const { w: w0, h: h0, angle } = d.orig;
  const th = ((angle || 0) * Math.PI) / 180;
  const [odx, ody] = UNITS[d.handle];
  const anchor = [d.anchor[0], -d.anchor[1]];
  const rel = [mx - anchor[0], -my - anchor[1]];
  const lx = rel[0] * Math.cos(th) + rel[1] * Math.sin(th);
  const ly = -rel[0] * Math.sin(th) + rel[1] * Math.cos(th);
  const w0px = w0 * aw();
  const h0px = h0 * ah();
  let wpx = odx ? Math.max(lx * odx, MIN_SHAPE * aw()) : w0px;
  let hpx = ody ? Math.max(ly * ody, MIN_SHAPE * ah()) : h0px;
  if (lock && odx && ody && w0px > 0 && h0px > 0) {
    if (wpx / w0px >= hpx / h0px) hpx = wpx / (w0px / h0px);
    else wpx = hpx * (w0px / h0px);
  }
  const off = [(odx * wpx) / 2, (ody * hpx) / 2];
  const c = [anchor[0] + off[0] * Math.cos(th) - off[1] * Math.sin(th), anchor[1] + off[0] * Math.sin(th) + off[1] * Math.cos(th)];
  const [cfx, cfy] = pxToFrac(c[0], -c[1]);
  const w = wpx / aw();
  const hh = hpx / ah();
  return { x: cfx - w / 2, y: cfy - hh / 2, w, h: hh };
}

// ── Text / line / legend drags ───────────────────────────────────────

function anchorOf(d) {
  const t = d.target;
  const doc = app.view.doc;
  if (t.kind === "legend") return [Math.min(...t.poly.map((p) => p[0])), Math.max(...t.poly.map((p) => p[1]))];
  if (t.kind === "annotation") {
    const a = findLayer(doc, t.id);
    return a.coordType === "data" ? [toPx(P().x, a.x), toPx(P().y, a.y)] : fracToPx(a.x, a.y);
  }
  if (t.kind === "metric") {
    const s = findLayer(doc, t.id).metrics[t.key].settings;
    return fracToPx(s.x, s.y);
  }
  return d.start;
}

function moveElement(x, y, e) {
  const d = drag;
  const t = d.target;
  let dx = x - d.start[0];
  let dy = y - d.start[1];
  let extra = [];
  if (t.kind === "refline") {
    if (t.horizontal) dx = 0;
    else dy = 0;
  } else if (t.kind === "legend" || !t.dataCoords) {
    const base = anchorOf(d);
    const [fx, fy] = pxToFrac(base[0] + dx, base[1] + dy);
    const sn = snap([clamp(fx, 0, 1)], [clamp(fy, 0, 1)], null, e.altKey);
    const [px, py] = fracToPx(clamp(fx, 0, 1) + sn.dx, clamp(fy, 0, 1) + sn.dy);
    dx = px - base[0];
    dy = py - base[1];
    extra = guides(sn.gx, sn.gy);
  }
  d.delta = [dx, dy];
  const k = layout.pxPerPt;
  d.group?.setAttribute("transform", `translate(${dx / k} ${dy / k}) ${d.base}`);
  drawOverlay(extra);
}

function commitElement(d) {
  const t = d.target;
  const [dx, dy] = d.delta || [0, 0];
  const [bx, by] = anchorOf(d);
  const [px, py] = [bx + dx, by + dy];
  const frac = () => pxToFrac(px, py).map((v) => r4(clamp(v, 0, 1)));
  edit((doc) => {
    if (t.kind === "refline") {
      const l = findLayer(doc, t.id);
      if (!l) return false;
      const m = l.orientation === "horizontal" ? P().y : P().x;
      l.position = r4(fromPx(m, toPx(m, l.position) + (l.orientation === "horizontal" ? dy : dx)));
    } else if (t.kind === "legend") {
      activePanel(doc).legend.at = frac();
    } else if (t.kind === "annotation") {
      const a = findLayer(doc, t.id);
      if (!a) return false;
      if (a.coordType === "data") [a.x, a.y] = [r4(fromPx(P().x, px)), r4(fromPx(P().y, py))];
      else [a.x, a.y] = frac();
    } else if (t.kind === "metric") {
      const c = findLayer(doc, t.id);
      if (!c) return false;
      [c.metrics[t.key].settings.x, c.metrics[t.key].settings.y] = frac();
    }
  }, { force: true });
}

// ── Pan, zoom, history ───────────────────────────────────────────────

function limits() {
  const l = (m) => [m.min, m.max];
  return { xLim: l(P().x), yLim: l(P().y), y2Lim: P().y2 ? l(P().y2) : null };
}

let pendingView = null;
function shift(m, deltaPx, lim) {
  const t = (v) => (m.log ? Math.log10(v) : v);
  const inv = (v) => (m.log ? 10 ** v : v);
  const sh = (deltaPx / (m.p1 - m.p0)) * (t(lim[1]) - t(lim[0]));
  return [inv(t(lim[0]) - sh), inv(t(lim[1]) - sh)];
}

function pan(x, y) {
  const d = drag;
  const [dx, dy] = [x - d.start[0], y - d.start[1]];
  pendingView = {
    xLim: shift(P().x, dx, d.view.xLim),
    yLim: shift(P().y, dy, d.view.yLim),
    y2Lim: P().y2 && d.view.y2Lim ? shift(P().y2, dy, d.view.y2Lim) : null,
  };
  applyView(pendingView);
}

let viewBusy = false;
let viewNext = null;
async function applyView(view, panel = P().id) {
  if (viewBusy) return void (viewNext = { view, panel });
  viewBusy = true;
  try {
    await invoke("setView", { panel, view });
    await render();
  } finally {
    viewBusy = false;
    if (viewNext) {
      const v = viewNext;
      viewNext = null;
      applyView(v.view, v.panel);
    }
  }
}

function zoomRect(x, y) {
  const [x0, y0] = drag.start;
  const cx = clamp(x, A().x0, A().x1);
  const cy = clamp(y, A().y0, A().y1);
  return { x: Math.min(x0, cx), y: Math.min(y0, cy), width: Math.abs(cx - x0), height: Math.abs(cy - y0), fill: "rgba(91,124,250,0.08)", stroke: SELECT, "stroke-width": 1 / scale, "stroke-dasharray": `${4 / scale} ${3 / scale}` };
}

function finishZoom(d, x, y) {
  drawOverlay();
  if (!d.moved) return;
  drag = d;
  const r = zoomRect(x, y);
  drag = null;
  if (r.width * scale < 5 || r.height * scale < 5) return;
  const span = (m, a, b) => {
    const [lo, hi] = [fromPx(m, a), fromPx(m, b)].sort((p, q) => p - q);
    return m.min > m.max ? [hi, lo] : [lo, hi];
  };
  const view = {
    xLim: span(P().x, r.x, r.x + r.width),
    yLim: span(P().y, r.y + r.height, r.y),
    y2Lim: P().y2 ? span(P().y2, r.y + r.height, r.y) : null,
  };
  pushHistory(view);
  applyView(view);
}

function onWheel(e) {
  if (!layout || !(e.ctrlKey || app.tool === "zoom")) return;
  const [x, y] = point(e);
  focusPanelAt(x, y);
  if (!inAxes(x, y)) return;
  e.preventDefault();
  const f = e.deltaY > 0 ? 1.15 : 1 / 1.15;
  const z = (m, p) => {
    const t = (v) => (m.log ? Math.log10(v) : v);
    const inv = (v) => (m.log ? 10 ** v : v);
    const c = t(fromPx(m, p));
    return [inv(c + (t(m.min) - c) * f), inv(c + (t(m.max) - c) * f)];
  };
  const view = { xLim: z(P().x, x), yLim: z(P().y, y), y2Lim: P().y2 ? z(P().y2, y) : null };
  pushHistory(view);
  applyView(view);
}

/** View history: each step remembers which panel it zoomed. */
function pushHistory(view) {
  history = history.slice(0, historyAt + 1);
  history.push({ panel: P().id, view });
  historyAt = history.length - 1;
  pendingView = null;
  updateHistoryButtons();
}

function stepHistory(step) {
  const next = historyAt + step;
  if (next < 0 || next >= history.length) return;
  historyAt = next;
  updateHistoryButtons();
  const v = history[historyAt];
  if (v) applyView(v.view, v.panel);
  else invoke("resetView").then(() => render());
}

function updateHistoryButtons() {
  toolButtons.back.disabled = historyAt <= 0;
  toolButtons.forward.disabled = historyAt >= history.length - 1;
}

export async function resetView() {
  history = [null];
  historyAt = 0;
  updateHistoryButtons();
  await invoke("resetView");
  render();
}

/** New data: old pan/zoom history no longer applies. */
export function forgetView() {
  history = [null];
  historyAt = 0;
  updateHistoryButtons();
}

// ── Keyboard & context menu ──────────────────────────────────────────

function onKey(e) {
  if (isTyping(e) || e.ctrlKey || e.metaKey || e.altKey) return;
  const sel = app.selection;
  if (!sel || !e.key.startsWith("Arrow")) return;
  const step = e.shiftKey ? 0.05 : 0.01;
  const dx = { ArrowLeft: -step, ArrowRight: step }[e.key] || 0;
  const dy = { ArrowUp: step, ArrowDown: -step }[e.key] || 0;
  // Presses less than 0.7 s apart on the same element are one undo step;
  // the burst's key is fixed by its first press so every press shares it.
  const now = performance.now();
  const target = `nudge:${sel.kind}:${sel.id}:`;
  if (now - lastNudge >= 700 || !nudgeKey.startsWith(target)) nudgeKey = `${target}${now}`;
  const coalesce = nudgeKey;
  lastNudge = now;
  if (isShape(sel)) {
    edit((d) => {
      const s = findLayer(d, sel.id);
      if (!s || s.locked) return false;
      s.x = r4(clamp(s.x + dx, 0, Math.max(0, 1 - s.w)));
      s.y = r4(clamp(s.y + dy, 0, Math.max(0, 1 - s.h)));
    }, { coalesce, force: true });
  } else if (sel.kind === "text") {
    edit((d) => {
      const a = findLayer(d, sel.id);
      if (!a || a.coordType !== "axes") return false;
      a.x = r4(clamp(a.x + dx, 0, 1));
      a.y = r4(clamp(a.y + dy, 0, 1));
    }, { coalesce, force: true });
  } else return;
  e.preventDefault();
}

async function addShapeAt(kind, x, y) {
  const [fx, fy] = pxToFrac(x, y);
  try {
    select("shape", await call("addShape", { kind, aspect: axesAspect(), at: [fx, fy] }));
  } catch (err) {
    toast(String(err), "error");
  }
}

function contextMenu(e, x, y) {
  const anchor = { x: e.clientX, y: e.clientY };
  const sel = app.selection;
  const items = [];
  if (sel) {
    items.push({ heading: "Selection" });
    if (isShape(sel) || sel.kind === "series") items.push({ label: "Duplicate", icon: "copy", keys: "Ctrl+D", onClick: () => run("edit.duplicate") });
    items.push(...menuItems(["layer.front", "layer.forward", "layer.backward", "layer.back"]));
    items.push({ label: "Delete", icon: "trash", keys: "Del", danger: true, onClick: () => run("edit.delete") }, { separator: true });
  }
  items.push(
    { label: "Copy figure", icon: "clipboard", keys: "Ctrl+Shift+C", disabled: !app.hasPlot, onClick: () => run("export.copy") },
    { label: "Export…", icon: "export", keys: "Ctrl+E", disabled: !app.hasPlot, onClick: () => run("export.open") },
    { label: "Reset view", icon: "fit", keys: "0", onClick: () => resetView() },
  );
  if (panelAt(x, y)) items.push({ separator: true }, { heading: "Panel" }, ...menuItems(["panel.splitRight", "panel.splitBelow", "panel.inset", "panel.duplicate", "panel.delete"]));
  if (inAxes(x, y)) {
    items.push({ separator: true }, { heading: "Add here" },
      { label: "Text", icon: "text", onClick: () => addTextAt(x, y) },
      { label: "Rectangle", icon: "rect", onClick: () => addShapeAt("rect", x, y) },
      { label: "Ellipse", icon: "ellipse", onClick: () => addShapeAt("ellipse", x, y) },
      { label: "Horizontal line", icon: "hLine", onClick: () => addLineAt("horizontal", fromPx(P().y, y)) },
      { label: "Vertical line", icon: "vLine", onClick: () => addLineAt("vertical", fromPx(P().x, x)) });
  }
  menu(items, anchor);
}

function addTextAt(x, y) {
  const [fx, fy] = pxToFrac(x, y);
  edit((d) => {
    activePanel(d).layers.push({ kind: "text", id: 0, show: true, text: "Text", coordType: "axes", x: r4(fx), y: r4(fy) });
  }, { force: true }).then(() => {
    const list = activePanel().layers.filter((l) => l.kind === "text");
    select("text", list[list.length - 1].id);
    document.dispatchEvent(new CustomEvent("focus-inspector"));
  });
}

function addLineAt(orientation, position) {
  edit((d) => {
    activePanel(d).layers.push({ kind: "refLine", id: 0, show: true, orientation, position: Number(position.toPrecision(4)) });
  }, { force: true }).then(() => {
    const list = activePanel().layers.filter((l) => l.kind === "refLine");
    select("refLine", list[list.length - 1].id);
  });
}

export function setDropping(on) {
  stage?.classList.toggle("dropping", on);
}
