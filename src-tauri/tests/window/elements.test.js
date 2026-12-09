// fixture: crates/core/tests/fixtures/python/annotations.plot
// Legend, reference lines and text: a drag below the click threshold, real
// drags, a window resize in the middle of a drag, and undo.

test(async (T) => {
  const doc = async () => (await T.state()).doc;
  const hit = (kind, id = null) => T.canvas.geometry().layout.hits.find((h) => h.kind === kind && (id === null || h.id === id));
  const middle = (h) => [h.poly.reduce((s, p) => s + p[0], 0) / h.poly.length, h.poly.reduce((s, p) => s + p[1], 0) / h.poly.length];
  const start = await doc();

  // A 2-pixel wiggle on the legend is a click, not a move.
  const legend = middle(hit("legend"));
  await T.drag(legend, [legend[0] + 2, legend[1]], { steps: 2 });
  T.equal((await doc()).legendLoc, start.legendLoc, "a tiny drag leaves the legend where it was");
  T.equal((await T.state()).canUndo, false, "and records nothing to undo");

  await T.drag(legend, [legend[0] - 80, legend[1] + 40]);
  const moved = (await doc()).legendLoc;
  T.check(moved[0] < start.legendLoc[0] - 0.05 && moved[1] < start.legendLoc[1] - 0.05, `a real drag moves the legend (${start.legendLoc} → ${moved})`);

  // Drag the vertical line from x = 4.5 to x = 6.
  const vline = middle(hit("refline", 3));
  await T.drag(vline, [T.data([6, 0])[0], vline[1]]);
  const v = (await doc()).refLines.find((l) => l.id === 3);
  T.near(v.position, 6, 0.1, "the vertical line follows the pointer");
  T.equal(T.store.app.selection, { kind: "refLine", id: 3 }, "and is selected");

  // Start dragging the horizontal line, resize the window mid-drag, let go.
  const widthBefore = T.canvas.geometry().layout.width;
  const target = T.data([0, 2.5]);
  const hline = middle(hit("refline", 2));
  T.pointer("pointerdown", hline);
  for (let i = 1; i <= 4; i++) {
    T.pointer("pointermove", [hline[0], hline[1] + ((target[1] - hline[1]) * i) / 8]);
    await T.wait(16);
  }
  // Narrow the inspector column: the stage grows, as when the window is resized.
  const workspace = document.getElementById("workspace");
  workspace.style.gridTemplateColumns = "264px 1fr 160px";
  await T.wait(250);
  T.equal(T.canvas.geometry().layout.width, widthBefore, "the figure does not re-layout under a live drag");
  for (let i = 5; i <= 8; i++) {
    T.pointer("pointermove", [hline[0], hline[1] + ((target[1] - hline[1]) * i) / 8]);
    await T.wait(16);
  }
  T.pointer("pointerup", target);
  await T.settle();
  await T.until(() => T.canvas.geometry().layout.width !== widthBefore, "the deferred redraw at the new size");
  T.near((await doc()).refLines.find((l) => l.id === 2).position, 2.5, 0.1, "the line lands where it was dropped");
  workspace.style.gridTemplateColumns = "";
  await T.settle();
  await T.until(() => T.canvas.geometry().layout.width === widthBefore, "the redraw after restoring the inspector");

  // Drag the text label, then undo only that.
  const text = middle(hit("annotation", 6));
  await T.drag(text, [text[0] + 60, text[1] + 20]);
  const a1 = (await doc()).annotations.find((a) => a.id === 6);
  T.check(a1.x > 0.25 && a1.y < 0.85, `the text moved (${a1.x}, ${a1.y})`);
  await T.key("z", { ctrl: true });
  const after = await doc();
  T.equal(after.annotations.find((a) => a.id === 6), start.annotations.find((a) => a.id === 6), "undo puts the text back");
  T.near(after.refLines.find((l) => l.id === 2).position, 2.5, 0.1, "and keeps the line where it was dropped");
  await T.snap("elements-end");
});
