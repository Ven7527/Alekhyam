// @ts-check
// Shared plumbing for inspector panels: bind controls to the selected
// entry, and commit edits with per-field undo coalescing.

import { h } from "../dom.js";
import { app, editSelected, panelOf } from "../store.js";
import { prop, iconButton } from "../controls.js";
import { moveLayer } from "../commands.js";

/**
 * Collects controls and refreshes them from the current entry. Each panel
 * builds its controls once per selection and calls `update` on every view.
 */
export function binder() {
  const updaters = [];
  return {
    /** @template {{el: HTMLElement, set: (v: any) => any}} C */
    bind(control, get) {
      updaters.push((entry, view) => control.set(get(entry, view)));
      return control.el;
    },
    on(fn) {
      updaters.push(fn);
    },
    update(entry, view) {
      for (const u of updaters) u(entry, view);
    },
  };
}

/** A setter for one field of the selected entry (or of `ui` for the figure). */
export function setter(key, { force = false } = {}) {
  return (value) => {
    const s = app.selection;
    editSelected((e) => {
      if (JSON.stringify(e[key]) === JSON.stringify(value)) return false;
      e[key] = value;
    }, { coalesce: `${s ? `${s.kind}:${s.id}` : "ui"}:${key}`, force });
  };
}

/** Apply several field changes at once as one undo step. */
export function patch(fn, opts = {}) {
  editSelected((e, d) => fn(e, d), opts);
}

export const MARKERS = [
  { value: null, icon: "markerNone", tip: "No markers" }, { value: "o", icon: "markerCircle", tip: "Circle" }, { value: "s", icon: "markerSquare", tip: "Square" },
  { value: "^", icon: "markerTriangle", tip: "Triangle" }, { value: "D", icon: "markerDiamond", tip: "Diamond" }, { value: "+", icon: "markerPlus", tip: "Plus" },
  { value: "x", icon: "markerCross", tip: "Cross" }, { value: "*", icon: "markerStar", tip: "Star" }, { value: ".", icon: "markerPoint", tip: "Point" },
];

export const LINE_STYLES = [
  { value: "-", icon: "lineSolid", tip: "Solid" },
  { value: "--", icon: "lineDashed", tip: "Dashed" },
  { value: ":", icon: "lineDotted", tip: "Dotted" },
  { value: "-.", icon: "lineDashDot", tip: "Dash-dot" },
];

const ARRANGE = [
  ["back", "toBack", "Send to back"],
  ["backward", "backwardOne", "Send backward"],
  ["forward", "forwardOne", "Bring forward"],
  ["front", "toFront", "Bring to front"],
];

/**
 * Where the selected layer sits in the stack, with buttons to move it.
 * Left is the back, right the front; the Layers list shows the same order.
 */
export function orderRow(b, kind) {
  const position = h("span", { class: "position" });
  const buttons = ARRANGE.map(([to, iconName, tip]) => iconButton(iconName, tip, () => moveLayer(to), { small: true }));
  b.on((e, view) => {
    const layers = panelOf(view.doc, e.id)?.layers || [];
    const i = layers.findIndex((l) => l.kind === kind && l.id === e.id);
    const n = layers.length;
    position.textContent = i < 0 ? "" : `${i + 1} of ${n}`;
    buttons[0].disabled = buttons[1].disabled = i <= 0;
    buttons[2].disabled = buttons[3].disabled = i < 0 || i >= n - 1;
  });
  return prop("Order", h("div", { class: "arrange" }, buttons[0], buttons[1], position, buttons[2], buttons[3]), { tip: "Position in the drawing order (1 is drawn first, at the back)" });
}
