// fixture: crates/core/tests/fixtures/python/shapesAndImage.plot
// Image chain: send to back from the inspector, drag it, click empty space,
// add a rectangle from the right-click menu, undo.

test(async (T) => {
  const state = () => T.state();
  const image = async () => (await state()).doc.shapes.find((s) => s.kind === "image");
  const centre = (s) => T.frac([s.x + s.w / 2, s.y + s.h / 2]);

  const img0 = await image();
  await T.click(centre(img0));
  T.equal(T.store.app.selection, { kind: "shape", id: img0.id }, "a click selects the image");

  const toBack = await T.until(() => document.querySelector('#inspector .arrange button[data-tip="Send to back"]'), "the arrange buttons");
  await T.press(toBack);
  T.equal((await state()).layers[0], { kind: "shape", id: img0.id }, "the image is now drawn first");

  // Behind the series it is still the image that the pointer grabs.
  await T.drag(centre(img0), [centre(img0)[0] - 120, centre(img0)[1] + 40]);
  const img1 = await image();
  T.check(img1.x < img0.x - 0.05 && img1.y < img0.y - 0.02, `the image moved (${img0.x},${img0.y} → ${img1.x},${img1.y})`);
  T.equal((await state()).layers[0], { kind: "shape", id: img0.id }, "and stayed at the back");

  // Empty space deselects.
  const empty = T.frac([0.5, 0.92]);
  await T.click(empty);
  T.equal(T.store.app.selection, null, "a click on empty space selects the figure");

  // Right-click there and add a rectangle.
  const before = (await state()).doc.shapes.length;
  T.pointer("pointerdown", empty, { button: 2 });
  T.pointer("pointerup", empty, { button: 2 });
  const item = await T.until(() => [...document.querySelectorAll(".popover .menuItem")].find((m) => m.textContent.trim() === "Rectangle"), "the context menu");
  await T.press(item);
  await T.until(async () => (await state()).doc.shapes.length === before + 1, "the new rectangle");
  const added = (await state()).doc.shapes.at(-1);
  T.equal(added.kind, "rect", "a rectangle was added");
  T.equal(T.store.app.selection, { kind: "shape", id: added.id }, "and selected");
  T.near(added.x + added.w / 2, 0.5, 0.02, "centred where the menu was opened");

  await T.key("z", { ctrl: true });
  const after = await state();
  T.equal(after.doc.shapes.length, before, "undo removes it");
  T.equal(T.store.app.selection, null, "and the selection with it");
  T.equal(after.doc.shapes.find((s) => s.id === img0.id), img1, "the image is untouched");
  T.check(!document.querySelector(".popover"), "no menu is left open");
  await T.snap("image-end");
});
