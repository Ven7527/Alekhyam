// @ts-check
// Export the figure: format, resolution, size, background.

import { h, fromHtml } from "../dom.js";
import { icon } from "../icons.js";
import { invoke } from "../api.js";
import { app, updateSettings, toast, requestRender, activePanel, panelName } from "../store.js";
import { dialog, alertError } from "../overlays.js";
import { prop, note, numberInput, segmented, toggle, button } from "../controls.js";
import { figureSize } from "../canvas.js";
import { run } from "../commands.js";

export function openExport() {
  const s = app.settings;
  let format = s.exportFormat;
  let dpi = s.exportDpi;
  let transparent = s.exportTransparent;
  // With several panels, the active one can go out on its own.
  let onePanel = false;
  const panel = activePanel();
  const several = app.view.doc.panels.length > 1;
  const { widthPx, heightPx } = figureSize();
  const inches = [widthPx / 100, heightPx / 100];
  const pixels = h("span", { class: "mono dim" });
  const dpiRow = prop("Resolution", h("div", { class: "row" },
    numberInput({ value: dpi, min: 72, max: 600, step: 25, decimals: 0, unit: "dpi", onCommit: (v) => { dpi = v; paint(); } }).el,
    pixels));
  const paint = () => {
    pixels.textContent = `${Math.round(inches[0] * dpi)} × ${Math.round(inches[1] * dpi)} px`;
    dpiRow.classList.toggle("hidden", format !== "PNG");
  };
  const fixed = app.view.doc.page.width > 0;
  const body = h("div", { style: { display: "flex", flexDirection: "column", gap: "12px" } },
    prop("Format", segmented([{ value: "PNG", label: "PNG" }, { value: "PDF", label: "PDF" }, { value: "SVG", label: "SVG" }], format, (v) => { format = v; paint(); }).el),
    note({ PNG: "Raster image; the resolution is stored in the file for print.", PDF: "Vector, with fonts embedded — best for papers.", SVG: "Vector, editable in Inkscape or Illustrator." }[format] || ""),
    dpiRow,
    prop("Size", h("div", { class: "row" }, h("span", { class: "mono" }, `${inches[0].toFixed(2)} × ${inches[1].toFixed(2)} in`), h("span", { class: "dim" }, fixed ? "fixed" : "as on screen"))),
    fixed ? null : note("Set a fixed size (e.g. a journal column) under Figure › Page, or from the size button under the figure."),
    prop("Background", toggle("Transparent", transparent, (v) => (transparent = v)).el),
    several ? prop("Panels", toggle(`Only ${panelName(app.view.doc, panel)}`, false, (v) => (onePanel = v)).el, { tip: "Export the active panel alone, filling the page" }) : null);
  const formatNote = body.children[1];
  body.addEventListener("click", () => {
    formatNote.textContent = { PNG: "Raster image; the resolution is stored in the file for print.", PDF: "Vector, with fonts embedded — best for papers.", SVG: "Vector, editable in Inkscape or Illustrator." }[format];
  });
  paint();

  const extra = [
    button("Copy", () => {
      d.close(false);
      run("export.copy");
    }, { iconName: "clipboard", cls: "small ghost", tip: "Copy as a 300 dpi image" }),
    button("Data as CSV", () => {
      d.close(false);
      run("export.data");
    }, { iconName: "table", cls: "small ghost" }),
  ];
  const d = dialog({
    title: "Export figure",
    body,
    ok: "Export…",
    width: 440,
    extra,
    onAccept: async () => {
      const path = await invoke("pickExportPath", { format, current: s.exportFilename || "figure" });
      if (!path) return false;
      try {
        const saved = await invoke("exportPlot", { request: { path, format, dpi, transparent, ...figureSize(), panel: onePanel ? panel.id : null } });
        await updateSettings({ exportFormat: format, exportDpi: dpi, exportTransparent: transparent, exportFilename: path });
        requestRender(true);
        toast(`Exported ${saved.split(/[\\/]/).pop()}`, "ok");
      } catch (e) {
        alertError("Export failed", String(e));
        return false;
      }
    },
  });
  return d;
}

export { fromHtml, icon };
