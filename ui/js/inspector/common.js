// @ts-check
// Shared plumbing for inspector panels: bind controls to the selected
// entry, and commit edits with per-field undo coalescing.

import { app, editSelected } from "../store.js";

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
  { value: null, label: "None" }, { value: "o", label: "● Circle" }, { value: "s", label: "■ Square" }, { value: "^", label: "▲ Triangle" },
  { value: "D", label: "◆ Diamond" }, { value: "+", label: "+ Plus" }, { value: "x", label: "× Cross" }, { value: "*", label: "★ Star" }, { value: ".", label: "· Point" },
];

export const LINE_STYLES = [
  { value: "-", label: "—", tip: "Solid" },
  { value: "--", label: "– –", tip: "Dashed" },
  { value: ":", label: "···", tip: "Dotted" },
  { value: "-.", label: "–·", tip: "Dash-dot" },
];
