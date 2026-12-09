// @ts-check
// Build a new column from a formula, with a live preview.

import { h, setChildren, fmtG } from "../dom.js";
import { invoke } from "../api.js";
import { app, call, toast } from "../store.js";
import { dialog, confirm, alertError } from "../overlays.js";
import { prop, selectInput, note } from "../controls.js";
import { columnRef, insertSnippet } from "../formula.js";

const FUNCTIONS = ["sqrt", "exp", "log", "log10", "log2", "abs", "sin", "cos", "tan", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh", "floor", "ceil", "round", "mean"];
const OPERATORS = [["+", " + "], ["−", " - "], ["×", " * "], ["÷", " / "], ["xⁿ", "**"], ["(", "("], [")", ")"], ["π", "pi"], ["e", "e"]];

export function openNewColumn(initial) {
  const files = app.view.files;
  if (!files.length) return;
  let label = files.some((f) => f.label === initial) ? initial : app.activeFile || files[0].label;
  const name = /** @type {HTMLInputElement} */ (h("input", { class: "input", placeholder: "new_column", spellcheck: false }));
  const formula = /** @type {HTMLInputElement} */ (h("input", { class: "input mono", placeholder: "sqrt(x**2 + y**2)", spellcheck: false }));
  const preview = note("Type a formula to see the first values.");
  const chips = h("div", { class: "chips" });
  const insert = (s, back = 0) => insertSnippet(formula, s, back);
  const paintChips = () => {
    const f = files.find((x) => x.label === label);
    setChildren(chips, (f?.columns || []).map((c) => h("button", { class: "chip", onclick: () => insert(columnRef(c.name)) }, c.name)));
  };
  let d;
  let seq = 0;
  const update = async () => {
    const expr = formula.value.trim();
    const mine = ++seq;
    if (!expr) {
      preview.className = "note";
      preview.textContent = "Type a formula to see the first values.";
      if (d?.okButton) d.okButton.disabled = false;
      return;
    }
    try {
      const v = await invoke("previewFormula", { label, formula: expr });
      if (mine !== seq) return;
      preview.className = "note ok";
      preview.textContent = `= ${v.slice(0, 5).map((x) => fmtG(x, 4)).join(", ")}${v.length > 5 ? ", …" : ""}`;
      if (d?.okButton) d.okButton.disabled = false;
    } catch (e) {
      if (mine !== seq) return;
      preview.className = "note error";
      preview.textContent = String(e);
      if (d?.okButton) d.okButton.disabled = true;
    }
  };
  formula.addEventListener("input", update);
  paintChips();

  const add = async (overwrite) => {
    try {
      await call("addComputedColumn", { label, name: name.value, formula: formula.value.trim(), overwrite });
      toast(`Added column ${name.value.trim()} to ${label}`, "ok");
      return true;
    } catch (e) {
      const msg = String(e);
      if (!overwrite && msg.includes("already exists")) return (await confirm("Replace column?", `${msg} Replace its values?`, "Replace", true)) ? add(true) : false;
      alertError("Could not add the column", msg);
      return false;
    }
  };

  d = dialog({
    title: "New computed column",
    ok: "Add column",
    width: 560,
    body: h("div", { style: { display: "flex", flexDirection: "column", gap: "12px" } },
      h("div", { class: "pair" },
        prop("File", selectInput(files.map((f) => ({ value: f.label, label: f.label })), label, (v) => {
          label = v;
          paintChips();
          update();
        }).el),
        prop("Name", name)),
      formula,
      preview,
      h("div", { class: "note" }, "Columns — click to insert"),
      chips,
      h("div", { class: "chips" }, OPERATORS.map(([l, s]) => h("button", { class: "chip", onclick: () => insert(s) }, l))),
      h("div", { class: "fnGrid" }, FUNCTIONS.map((f) => h("button", { onclick: () => insert(`${f}()`, 1) }, f))),
      note("Column names with spaces or that clash with a function go in backticks: `flow rate` / time. Not undoable — it changes the data.")),
    onAccept: () => {
      if (!name.value.trim() || !formula.value.trim()) {
        alertError("Missing name or formula", "Give the column a name and a formula.");
        return false;
      }
      return add(false);
    },
  });
}
