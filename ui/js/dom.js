// @ts-check
// DOM helpers: the interface is built from plain elements.

/**
 * Create an element. `on*` functions become listeners; `class`, `style`
 * (object), `html`, and `data-*` behave as expected; children may be
 * strings, nodes, arrays or null.
 * @returns {HTMLElement}
 */
export function h(tag, props = {}, ...children) {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(props || {})) {
    if (value === undefined || value === null || value === false) continue;
    if (key.startsWith("on") && typeof value === "function") el.addEventListener(key.slice(2).toLowerCase(), value);
    else if (key === "class") el.className = value;
    else if (key === "style" && typeof value === "object") Object.assign(el.style, value);
    else if (key === "html") el.innerHTML = value;
    else if (key in el && !key.startsWith("data-") && key !== "list") /** @type {any} */ (el)[key] = value;
    else el.setAttribute(key, value === true ? "" : String(value));
  }
  append(el, children);
  return el;
}

function append(el, children) {
  for (const c of children.flat(Infinity)) {
    if (c === null || c === undefined || c === false) continue;
    el.append(c instanceof Node ? c : document.createTextNode(String(c)));
  }
}

export function setChildren(el, ...children) {
  el.replaceChildren();
  append(el, children);
}

/** Parse markup into a single element. */
export function fromHtml(html) {
  const t = document.createElement("template");
  t.innerHTML = html.trim();
  return /** @type {HTMLElement} */ (t.content.firstElementChild);
}

export const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
export const deepClone = (v) => structuredClone(v);
export const round = (v, decimals) => Math.round(v * 10 ** decimals) / 10 ** decimals;

/** Python's `format(v, '.Ng')`, for readouts. */
export function fmtG(v, precision = 4) {
  if (v === null || v === undefined || Number.isNaN(v)) return "nan";
  if (!Number.isFinite(v)) return v > 0 ? "inf" : "-inf";
  if (v === 0) return "0";
  const exp = Math.floor(Math.log10(Math.abs(Number(v.toPrecision(precision)))));
  if (exp < -4 || exp >= precision) {
    const [m, e] = v.toExponential(precision - 1).split("e");
    const mant = m.includes(".") ? m.replace(/0+$/, "").replace(/\.$/, "") : m;
    const n = Number(e);
    return `${mant}e${n < 0 ? "-" : "+"}${String(Math.abs(n)).padStart(2, "0")}`;
  }
  const s = v.toFixed(Math.max(0, precision - 1 - exp));
  return s.includes(".") ? s.replace(/0+$/, "").replace(/\.$/, "") : s;
}

/** Whether a keyboard event belongs to a text field. */
export function isTyping(e) {
  const t = /** @type {HTMLElement} */ (e.target);
  return !!t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable);
}

export function debounce(fn, ms) {
  let t = 0;
  return (...args) => {
    clearTimeout(t);
    t = window.setTimeout(() => fn(...args), ms);
  };
}

export const fileName = (p) => String(p).split(/[\\/]/).pop();

const SYMBOLS = {
  alpha: "α", beta: "β", gamma: "γ", delta: "δ", epsilon: "ε", zeta: "ζ", eta: "η", theta: "θ", kappa: "κ", lambda: "λ",
  mu: "μ", nu: "ν", xi: "ξ", pi: "π", rho: "ρ", sigma: "σ", tau: "τ", phi: "φ", chi: "χ", psi: "ψ", omega: "ω",
  Gamma: "Γ", Delta: "Δ", Theta: "Θ", Lambda: "Λ", Pi: "Π", Sigma: "Σ", Phi: "Φ", Psi: "Ψ", Omega: "Ω",
  times: "×", cdot: "·", pm: "±", circ: "∘", degree: "°", infty: "∞", approx: "≈", leq: "≤", geq: "≥", neq: "≠", AA: "Å",
};

/**
 * A label with `$…$` math rendered roughly as the figure renders it:
 * symbols, italic letters, sub/superscripts. Plain text stays plain.
 */
export function mathText(src) {
  const out = h("span", { class: "math" });
  const parts = String(src).split(/(?<!\\)\$/);
  if (parts.length < 3) {
    out.textContent = src;
    return out;
  }
  parts.forEach((part, i) => {
    if (i % 2 === 0) return out.append(part);
    let rest = part.replace(/\\([A-Za-z]+)/g, (m, name) => SYMBOLS[name] ?? (["mathrm", "rm", "text", "mathdefault"].includes(name) ? "" : name));
    const re = /([_^])(\{[^}]*\}|.)/g;
    let last = 0;
    let m;
    while ((m = re.exec(rest))) {
      appendMath(out, rest.slice(last, m.index));
      const tag = m[1] === "_" ? "sub" : "sup";
      out.append(h(tag, {}, m[2].replace(/[{}]/g, "")));
      last = re.lastIndex;
    }
    appendMath(out, rest.slice(last));
  });
  return out;
}

function appendMath(out, text) {
  for (const piece of text.replace(/[{}]/g, "").split(/([A-Za-z]+)/)) {
    if (!piece) continue;
    out.append(/^[A-Za-z]+$/.test(piece) ? h("i", {}, piece) : piece);
  }
}

/** The same label as plain text (for search and the window title). */
export function plainText(src) {
  return mathText(src).textContent || "";
}
