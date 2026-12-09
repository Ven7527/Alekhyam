// @ts-check
// Pieces shared by the formula builders (New column, Curve fit).

import { h } from "./dom.js";

const FUNCTIONS = ["sin", "cos", "tan", "arcsin", "arccos", "arctan", "exp", "log", "log10", "sqrt", "abs", "mean", "sinh", "cosh", "tanh", "floor", "ceil"];
const OPERATORS = [["+", " + ", 0], ["−", " - ", 0], ["×", " * ", 0], ["÷", " / ", 0], ["xⁿ", " ** ", 0], ["(", "(", 0], [")", ")", 0], ["π", "pi", 0], ["e", "e", 0]];

const RESERVED = new Set([...FUNCTIONS, "arctan2", "log2", "round", "minimum", "maximum", "power", "pi", "e"]);
const KEYWORDS = new Set("False None True and as assert async await break class continue def del elif else except finally for from global if import in is lambda nonlocal not or pass raise return try while with yield".split(" "));

/** The formula reference for a column: bare when safe, else `backticked`. */
export function columnRef(name) {
  return /^[\p{L}_][\p{L}\p{N}_]*$/u.test(name) && !KEYWORDS.has(name) && !RESERVED.has(name) ? name : `\`${name}\``;
}

/** Insert text at the caret, then step back `back` characters. */
export function insertSnippet(input, snippet, back = 0) {
  const start = input.selectionStart ?? input.value.length;
  const end = input.selectionEnd ?? start;
  input.value = input.value.slice(0, start) + snippet + input.value.slice(end);
  const caret = start + snippet.length - back;
  input.focus();
  input.setSelectionRange(caret, caret);
  input.dispatchEvent(new Event("input"));
}

/** The grid of operator and function buttons. */
export function functionPalette(insert) {
  const items = [...OPERATORS, ...FUNCTIONS.map((f) => [f, `${f}()`, 1])];
  return h(
    "section",
    { class: "group" },
    h("div", { class: "groupTitle" }, "Functions & operators"),
    h("div", { class: "paletteGrid" }, items.map(([label, snippet, back]) => h("button", { class: "palette", onclick: () => insert(snippet, back) }, label))),
  );
}

/** Clickable chips that insert a column (or `x`). */
export function chips(title, names, insert, toRef = columnRef) {
  return h(
    "section",
    { class: "group" },
    h("div", { class: "groupTitle" }, title),
    h("div", { class: "chips" }, names.map((n) => h("button", { class: "chip mono", onclick: () => insert(toRef(n), 0) }, n))),
  );
}
