// fixture: crates/core/tests/fixtures/python/styledSeries.plot
// Subplots: a 2 × 2 grid from the layout picker, the active panel, the
// Layers tree, the inspector's levels, moving a layer between panels, and
// a preset that asks before removing panels.

test(async (T) => {
  const commands = await import("/js/commands.js");
  const doc = async () => (await T.state()).doc;
  const crumbs = () => [...(document.querySelector("#inspector .inspHeader .kind")?.children || [])].map((c) => c.textContent).filter((c) => c !== "›");
  const layoutPanel = (id) => T.canvas.geometry().layout.panels.find((p) => p.id === id);

  // 2 × 2 from the picker in the top bar.
  await T.press('#topbar [data-tip="Layout: panels and grid"]');
  const cell = await T.until(() => document.querySelector('.pickCell[data-r="1"][data-c="1"]'), "the layout picker");
  cell.dispatchEvent(new PointerEvent("pointerenter"));
  T.equal(document.querySelector(".pickCaption")?.textContent, "2 × 2", "the picker shows the size under the pointer");
  await T.press(cell);
  await T.until(async () => (await doc()).panels.length === 4, "four panels");
  const d = await doc();
  const [a, b, c, dd] = d.panels.map((p) => p.id);
  T.equal(d.panels[0].layers.length, 5, "the existing layers stay in panel (a)");
  T.equal([...document.querySelectorAll(".layerList .panelItem .text")].map((e) => e.textContent), ["Panel (a)", "Panel (b)", "Panel (c)", "Panel (d)"], "the tree lists the panels");
  const svg = document.querySelector("#figure svg")?.textContent || "";
  T.check(["(a)", "(b)", "(c)", "(d)"].every((l) => svg.includes(l)), "panel labels are drawn");
  const L = T.canvas.geometry().layout.panels;
  T.near(L[0].axes.x0, L[2].axes.x0, 0.01, "left column lines up");
  T.near(L[1].axes.x1, L[3].axes.x1, 0.01, "right column lines up");
  T.near(L[2].axes.y1, L[3].axes.y1, 0.01, "bottom row lines up");

  // Clicking empty axes in (d) selects it and makes it active.
  const mid = (p) => [(p.axes.x0 + p.axes.x1) / 2, (p.axes.y0 + p.axes.y1) / 2];
  await T.click(mid(layoutPanel(dd)));
  T.equal(T.store.app.selection, { kind: "panel", id: dd }, "a click in (d) selects it");
  T.equal(T.store.app.activePanelId, dd, "and makes it active");
  T.check(!!document.querySelector(`#overlay [data-active-panel="${dd}"]`), "the active panel is outlined");
  T.equal(crumbs(), ["Figure", "Panel (d)"], "breadcrumb: Figure › Panel (d)");

  // New layers go to the active panel.
  await commands.run("add.series");
  await T.settle();
  const inD = (await doc()).panels.find((p) => p.id === dd).layers;
  T.equal(inD.length, 1, "Add series lands in (d)");
  T.equal(crumbs(), ["Figure", "Panel (d)", "Series"], "breadcrumb: Figure › Panel (d) › Series");
  document.getElementById("stage").focus();
  await T.key("Escape");
  T.equal(T.store.app.selection, { kind: "panel", id: dd }, "Esc goes up to the panel");
  await T.key("Escape");
  T.equal(T.store.app.selection, null, "and again to the figure");

  // Drag a layer from (a) onto (b)'s header.
  const first = d.panels[0].layers[0].id;
  const row = document.querySelector(`.layerList .stack[data-panel="${a}"] .item[data-id="${first}"]`);
  const header = document.querySelector(`.layerList .panelItem[data-panel="${b}"]`).getBoundingClientRect();
  await T.dragElement(row, [header.left + 30, header.top + header.height / 2]);
  const moved = await doc();
  T.check(moved.panels.find((p) => p.id === b).layers.some((l) => l.id === first), "the layer moved to (b)");
  T.check(!moved.panels.find((p) => p.id === a).layers.some((l) => l.id === first), "and left (a)");
  await T.key("z", { ctrl: true });
  T.check((await doc()).panels.find((p) => p.id === a).layers.some((l) => l.id === first), "undo brings it back");

  // A preset that removes panels with layers asks first.
  const residuals = commands.LAYOUT_PRESETS.find((p) => p.label === "Main + residuals");
  const pending = commands.applyPreset(residuals);
  const remove = await T.until(() => [...document.querySelectorAll(".dialog button")].find((x) => x.textContent === "Remove"), "the confirmation");
  remove.click();
  await pending;
  await T.settle();
  const after = await doc();
  T.equal(after.panels.length, 2, "main + residuals: two panels");
  T.equal(after.grid.rowRatios, [3, 1], "three to one");
  T.equal(after.panels[0].id, a, "panel (a) kept its place");
  T.check(!after.panels.some((p) => p.id === dd), "panel (d) and its series went");
  await T.snap("subplots-end");
});
