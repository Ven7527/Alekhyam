// @ts-check
// Inspector controls. Each returns {el, set(value)}; `set` never fights the
// user — it leaves a focused or dragged control alone.

import { h, clamp, round, fromHtml } from "./dom.js";
import { icon } from "./icons.js";
import { popover, closePopovers } from "./overlays.js";

const sectionState = new Map();

/** A collapsible group of properties; open/closed is remembered by title. */
export function section(title, children, { open = true, aside = null } = {}) {
  const isOpen = sectionState.has(title) ? sectionState.get(title) : open;
  const el = h(
    "div",
    { class: `section${isOpen ? " open" : ""}` },
    h("div", {
      class: "sectionHead",
      onclick: () => sectionState.set(title, el.classList.toggle("open")),
    }, fromHtml(icon("chevron")), title, aside ? h("span", { class: "aside" }, aside) : null),
    h("div", { class: "sectionBody" }, children),
  );
  return el;
}

/** A labelled property row. */
export function prop(label, control, { tip = null } = {}) {
  return h("div", { class: "prop", "data-tip": tip }, h("div", { class: "label" }, label), control);
}

export function note(text, kind = "") {
  return h("div", { class: `note ${kind}` }, text);
}

/** Text field committing on Enter / blur; Escape reverts. */
export function textInput({ value = "", placeholder = "", onCommit, mono = false, live = false }) {
  const input = /** @type {HTMLInputElement} */ (h("input", { class: `input${mono ? " mono" : ""}`, type: "text", value, placeholder, spellcheck: false }));
  let last = value;
  const commit = () => {
    if (input.value !== last) {
      last = input.value;
      onCommit(input.value);
    }
  };
  input.addEventListener(live ? "input" : "change", commit);
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") input.blur();
    if (e.key === "Escape") {
      input.value = last;
      input.blur();
    }
  });
  return { el: input, set: (v) => document.activeElement !== input && (input.value = last = v ?? "") };
}

export function textArea({ value = "", placeholder = "", onCommit }) {
  const ta = /** @type {HTMLTextAreaElement} */ (h("textarea", { class: "input", placeholder, spellcheck: false }));
  ta.value = value;
  let last = value;
  ta.addEventListener("change", () => {
    if (ta.value !== last) onCommit((last = ta.value));
  });
  return { el: ta, set: (v) => document.activeElement !== ta && (ta.value = last = v ?? "") };
}

/**
 * Number field. Drag horizontally on it to scrub (Shift = fine), click to
 * type, Enter to commit. `onInput` fires while scrubbing.
 */
export function numberInput({ value = 0, min = -1e15, max = 1e15, step = 1, decimals = 2, unit = "", onCommit, onInput = null }) {
  const input = /** @type {HTMLInputElement} */ (h("input", { class: "input", type: "text", inputMode: "decimal", spellcheck: false }));
  const el = h("div", { class: "number" }, input, unit ? h("span", { class: "unit" }, unit) : null);
  let current = value;
  const show = (v) => (input.value = String(round(v, decimals)));
  show(value);
  const commit = (v) => {
    const c = round(clamp(v, min, max), decimals);
    show(c);
    if (c !== current) {
      current = c;
      onCommit(c);
    }
  };
  input.addEventListener("change", () => {
    const v = Number(input.value.replace(",", ".").replace("−", "-"));
    if (input.value.trim() === "" || !Number.isFinite(v)) show(current);
    else commit(v);
  });
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") input.blur();
    else if (e.key === "Escape") {
      show(current);
      input.blur();
    } else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      e.preventDefault();
      commit(current + (e.key === "ArrowUp" ? 1 : -1) * step * (e.shiftKey ? 10 : 1));
    }
  });
  // Scrub: press and drag sideways; a press without movement focuses.
  input.addEventListener("pointerdown", (e) => {
    if (document.activeElement === input || e.button !== 0) return;
    e.preventDefault();
    const x0 = e.clientX;
    const start = current;
    let moved = false;
    const move = (ev) => {
      const dx = ev.clientX - x0;
      if (!moved && Math.abs(dx) < 3) return;
      moved = true;
      const v = round(clamp(start + Math.round(dx / 3) * step * (ev.shiftKey ? 0.1 : 1), min, max), decimals);
      show(v);
      onInput?.(v);
    };
    const up = () => {
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
      if (moved) commit(Number(input.value));
      else {
        input.focus();
        input.select();
      }
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
  });
  return {
    el,
    set: (v) => {
      if (document.activeElement !== input) {
        current = v;
        show(v);
      }
    },
    get: () => current,
  };
}

/** Slider + numeric readout. */
export function slider({ min, max, step = 1, decimals = 0, value, onInput = null, onCommit }) {
  const range = /** @type {HTMLInputElement} */ (h("input", { type: "range", min, max, step, value: String(value) }));
  const num = numberInput({ value, min, max, step, decimals, onCommit: (v) => {
    range.value = String(v);
    paint();
    onCommit(v);
  } });
  let dragging = false;
  const paint = () => range.style.setProperty("--fill", `${((Number(range.value) - min) / (max - min)) * 100}%`);
  range.addEventListener("pointerdown", () => (dragging = true));
  range.addEventListener("input", () => {
    paint();
    num.set(Number(range.value));
    onInput?.(Number(range.value));
  });
  range.addEventListener("change", () => {
    dragging = false;
    onCommit(round(Number(range.value), decimals));
  });
  paint();
  return {
    el: h("div", { class: "slider" }, range, num.el),
    set: (v) => {
      if (dragging) return;
      range.value = String(v);
      paint();
      num.set(v);
    },
  };
}

/** One-of-N buttons. Options: [{value, label, icon, tip}]. */
export function segmented(options, value, onChange) {
  const iconsOnly = options.every((o) => o.icon && !o.label);
  const el = h("div", { class: `segmented${iconsOnly ? " icons" : ""}` });
  const buttons = options.map((o) => {
    const b = h("button", { "data-tip": o.tip, onclick: () => {
      set(o.value);
      onChange(o.value);
    } }, o.icon ? fromHtml(icon(o.icon)) : null, o.label || null);
    el.append(b);
    return b;
  });
  const set = (v) => buttons.forEach((b, i) => b.classList.toggle("on", options[i].value === v));
  set(value);
  return { el, set };
}

export function toggle(label, value, onChange) {
  const el = h("div", { class: `switch${value ? " on" : ""}`, role: "switch", tabindex: "0" }, h("span", { class: "track" }), label || null);
  const flip = () => {
    const v = !el.classList.contains("on");
    el.classList.toggle("on", v);
    onChange(v);
  };
  el.addEventListener("click", flip);
  el.addEventListener("keydown", (e) => (e.key === " " || e.key === "Enter") && (e.preventDefault(), flip()));
  return { el, set: (v) => el.classList.toggle("on", !!v) };
}

/** Options: [{value, label}] (values may be null). */
export function selectInput(options, value, onChange) {
  const el = /** @type {HTMLSelectElement} */ (h("select", { class: "input" }, options.map((o, i) => h("option", { value: String(i) }, o.label))));
  const set = (v) => {
    const i = options.findIndex((o) => o.value === v);
    el.value = String(Math.max(0, i));
  };
  set(value);
  el.addEventListener("change", () => onChange(options[Number(el.value)].value));
  return { el, set };
}

// matplotlib colour names a project may carry that CSS does not know.
const TAB10 = ["#1f77b4", "#ff7f0e", "#2ca02c", "#d62728", "#9467bd", "#8c564b", "#e377c2", "#7f7f7f", "#bcbd22", "#17becf"];
const MPL_NAMES = {
  ...Object.fromEntries(["blue", "orange", "green", "red", "purple", "brown", "pink", "gray", "olive", "cyan"].map((n, i) => [`tab:${n}`, TAB10[i]])),
  "tab:grey": TAB10[7],
  ...Object.fromEntries(TAB10.map((c, i) => [`C${i}`, c])),
  b: "#0000ff", g: "#008000", r: "#ff0000", c: "#00bfbf", m: "#bf00bf", y: "#bfbf00", k: "#000000", w: "#ffffff",
};

/** A colour as CSS can draw it. */
export const cssColor = (c) => (c ? MPL_NAMES[c.trim()] || c : c);

const SWATCHES = [
  "#1f77b4", "#ff7f0e", "#2ca02c", "#d62728", "#9467bd", "#8c564b", "#e377c2", "#7f7f7f", "#bcbd22", "#17becf",
  "#0c5da5", "#00b945", "#ff9500", "#ff2c00", "#845b97", "#440154", "#31688e", "#35b779", "#fde725", "#e4572e",
  "#000000", "#333333", "#666666", "#999999", "#cccccc", "#ffffff", "#cfe3ff", "#ffe8a3", "#d9f2d9", "#fadadd",
];

/**
 * A colour field: preset swatches, a hex box, the system picker, and (if
 * allowed) "Automatic", which is `null`. `autoColor` previews auto.
 */
export function colorInput({ value, onChange, allowAuto = true, autoColor = "#1f77b4" }) {
  let current = value;
  const chip = h("span", { class: "chip" });
  const text = h("span", { class: "value" });
  const el = h("div", { class: "colorField", tabindex: "0" }, chip, text);
  const show = () => {
    chip.style.background = cssColor(current) || autoColor;
    text.textContent = current || "Automatic";
    text.classList.toggle("dim", !current);
  };
  const choose = (v) => {
    current = v;
    show();
    onChange(v);
  };
  el.addEventListener("click", () => {
    const hex = /** @type {HTMLInputElement} */ (h("input", { class: "input mono", value: current || "", placeholder: "#rrggbb" }));
    hex.addEventListener("change", () => {
      const v = hex.value.trim();
      if (/^#?[0-9a-f]{6}$/i.test(v)) choose(v.startsWith("#") ? v.toLowerCase() : `#${v.toLowerCase()}`);
    });
    const native = /** @type {HTMLInputElement} */ (h("input", { type: "color", value: /^#[0-9a-f]{6}$/i.test(current || "") ? current : autoColor, style: { position: "absolute", opacity: "0", width: "0", height: "0" } }));
    native.addEventListener("input", () => {
      choose(native.value);
      hex.value = native.value;
    });
    const grid = h("div", { class: "swatches" }, SWATCHES.map((c) => h("button", {
      class: c === current ? "on" : "",
      style: { background: c },
      "data-tip": c,
      onclick: () => {
        choose(c);
        closePopovers();
      },
    })));
    popover(h("div", { style: { display: "flex", flexDirection: "column", gap: "8px", padding: "6px" } },
      grid,
      h("div", { class: "row" }, hex, h("button", { class: "btn small", onclick: () => native.click() }, "Custom…"), native),
      allowAuto ? h("button", { class: "btn small ghost", onclick: () => {
        choose(null);
        closePopovers();
      } }, "Automatic") : null), el.getBoundingClientRect());
  });
  show();
  return { el, set: (v) => { current = v; show(); } };
}

const KIND_TAG = { numeric: "#", datetime: "t", text: "Aa" };

/**
 * Searchable column picker: type to filter (any part, any case), arrows +
 * Enter to choose. Options: [{value, label, file, kind}].
 */
export function columnPicker({ options, value, onChange, allowNone = null, placeholder = "Choose a column" }) {
  const all = allowNone ? [{ value: null, label: allowNone }, ...options] : options;
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  let current = all.find((o) => same(o.value, value)) || null;
  const input = /** @type {HTMLInputElement} */ (h("input", { type: "text", placeholder, spellcheck: false }));
  const el = h("div", { class: "input picker" }, input);
  let list = null;
  let shown = [];
  let active = 0;
  const show = () => (input.value = current ? current.label : "");
  const choose = (o) => {
    const changed = !same(o.value, current?.value);
    current = o;
    closePopovers();
    list = null;
    input.blur();
    show();
    if (changed) onChange(o.value);
  };
  const paint = () => [...(list?.children || [])].forEach((c, i) => c.classList.toggle("active", i === active));
  const open = (q = "") => {
    const query = q.toLowerCase();
    shown = all.filter((o) => !query || `${o.label} ${o.file || ""}`.toLowerCase().includes(query));
    active = Math.max(0, shown.indexOf(current));
    const rows = shown.length
      ? shown.map((o, i) => {
          const r = h("div", { class: "option" }, o.kind ? h("span", { class: "kindTag" }, KIND_TAG[o.kind] || "") : null, o.label, o.file ? h("span", { class: "file" }, o.file) : null);
          r.addEventListener("pointerdown", (e) => {
            e.preventDefault();
            choose(o);
          });
          r.addEventListener("pointerenter", () => {
            active = i;
            paint();
          });
          return r;
        })
      : [h("div", { class: "option empty" }, "No matching column")];
    list = h("div", { class: "pickerList" }, rows);
    const pop = popover(list, el.getBoundingClientRect(), { onClose: () => { list = null; show(); } });
    pop.style.minWidth = `${el.getBoundingClientRect().width}px`;
    paint();
    list.children[active]?.scrollIntoView({ block: "nearest" });
  };
  el.setAttribute("data-menu-anchor", "1");
  input.addEventListener("focus", () => {
    input.select();
    open();
  });
  input.addEventListener("input", () => open(input.value));
  input.addEventListener("blur", () => setTimeout(() => list && document.activeElement !== input && (closePopovers(), show()), 150));
  input.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") active = Math.min(shown.length - 1, active + 1);
    else if (e.key === "ArrowUp") active = Math.max(0, active - 1);
    else if (e.key === "Enter") return shown[active] && (e.preventDefault(), choose(shown[active]));
    else if (e.key === "Escape") return closePopovers(), input.blur();
    else return;
    e.preventDefault();
    paint();
    list?.children[active]?.scrollIntoView({ block: "nearest" });
  });
  show();
  return {
    el,
    set: (v) => {
      if (document.activeElement === input) return;
      current = all.find((o) => same(o.value, v)) || null;
      show();
    },
  };
}

export function iconButton(name, tip, onClick, { keys = null, small = false } = {}) {
  return h("button", { class: `iconBtn${small ? " small" : ""}`, "data-tip": tip, "data-keys": keys, html: icon(name), onclick: onClick });
}

export function button(label, onClick, { iconName = null, cls = "", tip = null } = {}) {
  const b = h("button", { class: `btn ${cls}`, "data-tip": tip, onclick: onClick });
  if (iconName) b.append(fromHtml(icon(iconName)));
  if (label) b.append(h("span", {}, label));
  return b;
}
