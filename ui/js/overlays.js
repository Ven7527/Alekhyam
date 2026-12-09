// @ts-check
// Things that float: menus, popovers, the command palette's frame,
// dialogs, toasts, tooltips.

import { h, clamp, fromHtml } from "./dom.js";
import { icon } from "./icons.js";

// ── Popovers & menus ─────────────────────────────────────────────────

let stack = [];

export function closePopovers(level = 0) {
  for (const p of stack.splice(level)) {
    p.el.remove();
    p.onClose?.();
  }
}

/**
 * Float `content` next to an anchor rect (or point). Closes on outside
 * click or Escape.
 */
export function popover(content, anchor, { level = 0, align = "start", onClose = null, side = "below" } = {}) {
  closePopovers(level);
  const el = h("div", { class: "popover" }, content);
  document.body.append(el);
  const r = el.getBoundingClientRect();
  const a = "left" in anchor ? anchor : { left: anchor.x, right: anchor.x, top: anchor.y, bottom: anchor.y };
  let x = side === "right" ? a.right - 4 : align === "end" ? a.right - r.width : a.left;
  let y = side === "right" ? a.top - 6 : a.bottom + 4;
  if (y + r.height > innerHeight - 6) y = side === "right" ? innerHeight - r.height - 6 : a.top - r.height - 4;
  if (side === "right" && x + r.width > innerWidth - 6) x = a.left - r.width + 4;
  el.style.left = `${clamp(x, 6, innerWidth - r.width - 6)}px`;
  el.style.top = `${clamp(y, 6, innerHeight - r.height - 6)}px`;
  stack.push({ el, onClose });
  return el;
}

/**
 * A menu. Items: {label, icon, keys, onClick, disabled, checked, danger,
 * submenu} or {separator: true} or {heading: "…"}.
 */
export function menu(items, anchor, opts = {}) {
  const level = opts.level || 0;
  const list = h("div", {});
  for (const item of items) {
    if (!item) continue;
    if (item.separator) {
      list.append(h("div", { class: "menuSep" }));
      continue;
    }
    if (item.heading) {
      list.append(h("div", { class: "menuLabel" }, item.heading));
      continue;
    }
    const row = h(
      "div",
      { class: `menuItem${item.disabled ? " disabled" : ""}${item.submenu ? " sub" : ""}${item.danger ? " danger" : ""}`, "data-tip": item.tip },
      item.checked !== undefined ? h("span", { class: "check" }, item.checked ? "✓" : "") : item.icon ? fromHtml(icon(item.icon)) : h("span", { style: { width: "15px", flex: "none" } }),
      item.label,
      item.keys ? h("span", { class: "keys" }, item.keys) : null,
    );
    row.addEventListener("pointerenter", () => {
      if (item.submenu && !item.disabled) menu(item.submenu, row.getBoundingClientRect(), { level: level + 1, side: "right" });
      else closePopovers(level + 1);
    });
    row.addEventListener("click", (e) => {
      e.stopPropagation();
      if (item.disabled || item.submenu) return;
      closePopovers();
      item.onClick?.();
    });
    list.append(row);
  }
  return popover(list, anchor, { ...opts, level });
}

document.addEventListener(
  "pointerdown",
  (e) => {
    if (!(/** @type {HTMLElement} */ (e.target).closest(".popover, [data-menu-anchor]"))) closePopovers();
  },
  true,
);
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && stack.length) {
    e.stopPropagation();
    closePopovers(stack.length - 1);
  }
}, true);
window.addEventListener("blur", () => closePopovers());

// ── Dialogs ──────────────────────────────────────────────────────────

/**
 * A modal dialog. Resolves true on the primary action, false otherwise.
 * `onAccept` may return false (or a promise of false) to stay open.
 * @param {{title: string, body: any, ok?: string|null, cancel?: string|null, width?: number, onAccept?: () => any, extra?: HTMLElement[], danger?: boolean}} o
 */
export function dialog({ title, body, ok = "OK", cancel = "Cancel", width = 460, onAccept = () => true, extra = [], danger = false }) {
  const okBtn = ok ? /** @type {HTMLButtonElement} */ (h("button", { class: `btn ${danger ? "danger" : "primary"}` }, ok)) : null;
  const cancelBtn = cancel ? h("button", { class: "btn" }, cancel) : null;
  const box = h(
    "div",
    { class: "dialog", role: "dialog", style: { "--width": `${width}px` } },
    h("div", { class: "dialogHead" }, h("h2", {}, title), h("button", { class: "iconBtn small", html: icon("close"), onclick: () => close(false) })),
    h("div", { class: "dialogBody" }, body),
    h("div", { class: "dialogFoot" }, extra.length ? h("div", { class: "left" }, extra) : null, cancelBtn, okBtn),
  );
  box.style.setProperty("--width", `${width}px`);
  const backdrop = h("div", { class: "backdrop" }, box);
  backdrop.addEventListener("pointerdown", (e) => e.target === backdrop && close(false));
  document.body.append(backdrop);
  let resolve;
  const promise = /** @type {any} */ (new Promise((r) => (resolve = r)));
  function close(v) {
    if (!backdrop.isConnected) return;
    backdrop.remove();
    document.removeEventListener("keydown", onKey, true);
    resolve(v);
  }
  const accept = async () => {
    if (okBtn?.disabled) return;
    if ((await onAccept()) === false) return;
    close(true);
  };
  function onKey(e) {
    if ([...document.querySelectorAll(".backdrop")].pop() !== backdrop || stack.length) return;
    if (e.key === "Escape") {
      e.preventDefault();
      close(false);
    } else if (e.key === "Enter" && okBtn && !(e.target instanceof HTMLTextAreaElement) && !(/** @type {HTMLElement} */ (e.target).closest(".picker"))) {
      e.preventDefault();
      if (e.target instanceof HTMLInputElement) e.target.dispatchEvent(new Event("change"));
      accept();
    }
  }
  document.addEventListener("keydown", onKey, true);
  okBtn?.addEventListener("click", accept);
  cancelBtn?.addEventListener("click", () => close(false));
  requestAnimationFrame(() => {
    const first = /** @type {HTMLElement|null} */ (box.querySelector(".dialogBody input:not([type=range]):not([type=checkbox]), .dialogBody textarea"));
    (first || okBtn || cancelBtn)?.focus();
  });
  promise.close = close;
  promise.okButton = okBtn;
  return promise;
}

/** @param {{title: string, text: string, kind?: "info"|"warning"|"error"|"question", ok?: string, cancel?: string|null, danger?: boolean}} o */
export function message({ title, text, kind = "info", ok = "OK", cancel = null, danger = false }) {
  const color = { info: "var(--accent)", warning: "var(--warn)", error: "var(--danger)", question: "var(--accent)" }[kind];
  const glyph = fromHtml(icon(kind === "warning" ? "warning" : kind));
  glyph.style.color = color;
  return dialog({ title, body: h("div", { class: "message" }, glyph, h("div", {}, text)), ok, cancel, danger, width: 440 });
}

export const confirm = (title, text, ok = "Continue", danger = false) => message({ title, text, kind: "question", ok, cancel: "Cancel", danger });
export const alertError = (title, text) => message({ title, text, kind: "error" });

// ── Toasts ───────────────────────────────────────────────────────────

const toasts = h("div", { id: "toasts" });
export function toast(text, kind = "info") {
  if (!toasts.isConnected) document.body.append(toasts);
  const t = h("div", { class: `toast ${kind}`, html: icon(kind === "error" ? "error" : kind === "ok" ? "ok" : "info") }, text);
  toasts.append(t);
  setTimeout(() => {
    t.classList.add("leave");
    setTimeout(() => t.remove(), 300);
  }, kind === "error" ? 6500 : 3200);
}

// ── Tooltips (data-tip, optional data-keys) ──────────────────────────

export function installTooltips() {
  const tip = h("div", { id: "tooltip" });
  document.body.append(tip);
  let timer = 0;
  let target = null;
  document.addEventListener("pointerover", (e) => {
    const t = /** @type {HTMLElement} */ (e.target).closest("[data-tip]");
    if (t === target) return;
    target = t;
    clearTimeout(timer);
    tip.classList.remove("visible");
    if (!t || !t.getAttribute("data-tip")) return;
    timer = window.setTimeout(() => {
      if (!t.isConnected) return;
      tip.replaceChildren(t.getAttribute("data-tip") || "");
      const keys = t.getAttribute("data-keys");
      if (keys) tip.append(h("kbd", {}, keys));
      tip.style.left = "0";
      tip.style.top = "0";
      tip.classList.add("visible");
      const r = t.getBoundingClientRect();
      const tr = tip.getBoundingClientRect();
      tip.style.left = `${clamp(r.left + r.width / 2 - tr.width / 2, 6, innerWidth - tr.width - 6)}px`;
      tip.style.top = `${r.bottom + 6 + tr.height > innerHeight ? r.top - tr.height - 6 : r.bottom + 6}px`;
    }, 500);
  });
  document.addEventListener("pointerdown", () => {
    clearTimeout(timer);
    tip.classList.remove("visible");
  });
}
