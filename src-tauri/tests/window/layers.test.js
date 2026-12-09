// fixture: crates/core/tests/fixtures/python/styledSeries.plot
// The Layers list is one stack in drawing order: drag a row, use the
// arrange keys, undo, and check the list, the engine and the selection agree.

test(async (T) => {
  const rows = () => [...document.querySelectorAll(".layerList .stack .item[data-id]")];
  const rowIds = () => rows().map((r) => Number(r.dataset.id));
  const stackIds = async () => (await T.layers()).map((l) => l.id);
  const original = await stackIds();
  const { swatches } = await T.state();
  const seriesBefore = await T.layers("series");

  T.equal(rowIds(), original, "the list shows the engine's drawing order");
  T.check(!document.querySelector(".layerList .groupLabel"), "there are no type groups");

  // Drag the front-most row to the top of the list (the back of the stack).
  const front = original[original.length - 1];
  const first = rows()[0].getBoundingClientRect();
  await T.dragElement(rows()[rows().length - 1], [first.left + 20, first.top + 3]);
  const afterDrag = await stackIds();
  T.equal(afterDrag, [front, ...original.slice(0, -1)], "the dragged row is now drawn first");
  T.equal(rowIds(), afterDrag, "the list follows");
  const state = await T.state();
  T.equal(state.doc.panels[0].legend.order, [], "the legend follows the stack from now on");
  T.equal(state.swatches, swatches, "no series changed colour");

  // Select a row and send it to the front with the keyboard.
  const pick = afterDrag[1];
  await T.press(rows()[1]);
  T.equal(T.store.app.selection, { kind: "series", id: pick }, "clicking a row selects it");
  const position = () => document.querySelector("#inspector .arrange .position")?.textContent;
  T.equal(position(), `2 of ${original.length}`, "the inspector shows its place in the stack");
  document.getElementById("stage").focus();
  await T.key("]");
  T.equal((await stackIds()).at(-1), pick, "] brings it to the front");
  T.equal(position(), `${original.length} of ${original.length}`, "the readout follows");
  const buttons = [...document.querySelectorAll("#inspector .arrange button")];
  T.check(buttons[2].disabled && buttons[3].disabled && !buttons[0].disabled, "only the backward buttons are live at the front");

  await T.key("[", { ctrl: true });
  T.equal((await stackIds()).at(-2), pick, "Ctrl+[ sends it back one step");

  // Undo everything: order, legend and selection come back as they were.
  for (let i = 0; i < 3; i++) await T.key("z", { ctrl: true });
  T.equal(await stackIds(), original, "three undos restore the original stack");
  T.equal(rowIds(), original, "and the list");
  T.equal(T.store.app.selection, { kind: "series", id: pick }, "the selection survives undo");
  T.equal(await T.layers("series"), seriesBefore, "series, order and colours are as they were");
  await T.snap("layers-end");
});
