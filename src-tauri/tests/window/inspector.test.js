// fixture: crates/core/tests/fixtures/python/fitAndCompare.plot
// Every kind of layer can be added from the commands and opened in the
// inspector; figure settings edited there land in the page, the panel's
// axes or its legend.

test(async (T) => {
  const commands = await import("/js/commands.js");
  // The header is a breadcrumb (Figure › Axes › Series); its last step names the level.
  const title = () => [...(document.querySelector("#inspector .inspHeader .kind")?.children || [])].at(-1)?.textContent;
  const expect = { "add.series": "Series", "add.fit": "Curve fit", "add.comparison": "Comparison", "add.hLine": "Reference line", "add.vBand": "Band", "add.text": "Text", "add.shape.star": "Shape" };

  for (const [id, heading] of Object.entries(expect)) {
    const before = (await T.layers()).length;
    await commands.run(id);
    await T.settle();
    T.equal((await T.layers()).length, before + 1, `${id} adds a layer`);
    const sel = T.store.app.selection;
    T.check(!!sel && (await T.layer(sel.id))?.kind === sel.kind, `${id} selects what it added`);
    T.equal(title(), heading, `${id} opens the ${heading} inspector`);
    T.check(document.querySelectorAll("#inspector .inspBody .section").length > 0, `the ${heading} inspector has sections`);
  }

  // The new layers went to the front of the stack, in the order added.
  const kinds = (await T.layers()).slice(-7).map((l) => l.kind);
  T.equal(kinds, ["series", "fit", "metric", "refLine", "band", "text", "shape"], "new layers stack in front");

  // Panel settings: the title goes to the panel's axes; G and L toggle
  // its grid and legend.
  await T.press(".layerList .figureItem");
  T.equal(title(), "Figure", "the figure inspector");
  await T.press(".layerList .panelItem");
  T.equal(title(), "Axes", "the panel inspector, under Figure");
  const input = /** @type {HTMLInputElement} */ (document.querySelector("#inspector .inspBody .section input.input"));
  input.value = "Edited title";
  input.dispatchEvent(new Event("change"));
  await T.settle();
  document.getElementById("stage").focus();
  await T.key("g");
  await T.key("l");
  const doc = (await T.state()).doc;
  T.equal(doc.panels[0].axes.title, "Edited title", "the title lands in the panel's axes");
  T.equal(doc.panels[0].axes.showGrid, true, "G turns the grid on");
  T.equal(doc.panels[0].legend.show, false, "L hides the legend");

  // Undo walks it all back, one step at a time.
  for (let i = 0; i < 3; i++) await T.key("z", { ctrl: true });
  const back = (await T.state()).doc.panels[0];
  T.check(back.axes.title !== "Edited title" && back.legend.show && !back.axes.showGrid, "three undos restore the figure settings");
  await T.snap("inspector-end");
});
