// @ts-check
// The data drawer under the figure: the active file as a table, or its
// column statistics.

import { h, setChildren, fmtG, fromHtml, clamp } from "./dom.js";
import { icon } from "./icons.js";
import { invoke } from "./api.js";
import { app, on, hasData } from "./store.js";
import { iconButton } from "./controls.js";
import { run } from "./commands.js";

const KIND_TAG = { numeric: "#", datetime: "date", text: "text" };

export function buildDrawer() {
  let open = false;
  let tab = "data";
  let height = 220;
  const chevron = iconButton("chevron", "Show / hide the data table", () => toggle(), { small: true, keys: "Ctrl+J" });
  const title = h("span", { class: "title" });
  const meta = h("span", { class: "faint" });
  const tabs = h("div", { class: "drawerTabs" });
  const body = h("div", { class: "drawerBody" });
  const resize = h("div", { class: "drawerResize" });
  const el = h("section", { id: "drawer", class: "collapsed" },
    resize,
    h("div", { class: "drawerBar" }, chevron, fromHtml(icon("table")), title, meta, tabs, h("span", { class: "grow" }),
      h("button", { class: "btn small ghost", onclick: () => run("file.newColumn", app.activeFile) }, fromHtml(icon("function")), "New column")),
    body);

  const toggle = (force) => {
    open = force ?? !open;
    el.classList.toggle("collapsed", !open);
    chevron.firstElementChild?.setAttribute("style", `transform: rotate(${open ? 90 : -90}deg)`);
    if (open) load();
    dispatchEvent(new Event("resize"));
  };
  resize.addEventListener("pointerdown", (e) => {
    const y0 = e.clientY;
    const h0 = height;
    const move = (ev) => {
      height = clamp(h0 - (ev.clientY - y0), 100, innerHeight * 0.6);
      body.style.height = `${height}px`;
    };
    const up = () => {
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
  });

  const setTab = (t) => {
    tab = t;
    paintTabs();
    load();
  };
  const paintTabs = () => setChildren(tabs, [["data", "Data"], ["stats", "Statistics"]].map(([k, l]) => h("button", { class: k === tab ? "on" : "", onclick: () => setTab(k) }, l)));
  paintTabs();

  let seq = 0;
  async function load() {
    const label = app.activeFile;
    const f = app.view?.files.find((x) => x.label === label);
    title.textContent = f ? f.label : "No data";
    meta.textContent = f ? `${f.nRows.toLocaleString()} rows · ${f.nCols} columns` : "";
    if (!open || !f) return body.replaceChildren();
    const mine = ++seq;
    if (tab === "data") {
      const p = await invoke("preview", { label });
      if (mine !== seq || !p) return;
      const kinds = Object.fromEntries(f.columns.map((c) => [c.name, c.kind]));
      setChildren(body, h("table", { class: "grid" },
        h("thead", {}, h("tr", {}, h("th", {}, ""), p.columns.map((c) => h("th", {}, c, h("span", { class: "kind" }, KIND_TAG[kinds[c]] || ""))))),
        h("tbody", {}, p.rows.map((r, i) => h("tr", {}, h("td", { class: "index" }, String(i)), r.map((c) => h("td", {}, c)))))),
        p.totalRows > p.rows.length ? h("div", { class: "note", style: { padding: "8px 12px" } }, `Showing the first ${p.rows.length.toLocaleString()} of ${p.totalRows.toLocaleString()} rows.`) : null);
    } else {
      const stats = await invoke("columnStats", { label });
      if (mine !== seq) return;
      setChildren(body, stats.length ? h("table", { class: "grid" },
        h("thead", {}, h("tr", {}, ["Column", "Count", "Min", "Max", "Mean", "Std. dev."].map((c) => h("th", {}, c)))),
        h("tbody", {}, stats.map((s) => h("tr", {}, h("td", { style: { fontFamily: "var(--font)" } }, s.column), h("td", {}, String(s.count)), [s.min, s.max, s.mean, s.std].map((v) => h("td", {}, fmtG(v, 5)))))))
        : h("div", { class: "note", style: { padding: "12px" } }, "This file has no numeric columns."));
    }
  }

  let sig = "";
  on("view", () => {
    el.classList.toggle("hidden", !hasData());
    const s = JSON.stringify([app.activeFile, app.view.files]);
    if (s !== sig) {
      sig = s;
      load();
    }
  });
  document.addEventListener("toggle-drawer", () => toggle());
  document.addEventListener("show-file", () => {
    sig = "";
    toggle(true);
  });
  body.style.height = `${height}px`;
  chevron.firstElementChild?.setAttribute("style", "transform: rotate(-90deg)");
  return el;
}
