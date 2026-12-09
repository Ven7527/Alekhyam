// fixture: crates/core/tests/fixtures/python/shapesAndImage.plot
// Image chain: send to back from the inspector, drag it, click empty space,
// add a rectangle from the right-click menu, undo.

test(async (T) => {
  const state = () => T.state();
  const image = async () => (await T.layers("image"))[0];
  const centre = (s) => T.frac([s.x + s.w / 2, s.y + s.h / 2]);

  const img0 = await image();
  await T.click(centre(img0));
  T.equal(T.store.app.selection, { kind: "image", id: img0.id }, "a click selects the image");

  const toBack = await T.until(() => document.querySelector('#inspector .arrange button[data-tip="Send to back"]'), "the arrange buttons");
  await T.press(toBack);
  T.equal((await T.layers())[0].id, img0.id, "the image is now drawn first");

  // Behind the series it is still the image that the pointer grabs.
  await T.drag(centre(img0), [centre(img0)[0] - 120, centre(img0)[1] + 40]);
  const img1 = await image();
  T.check(img1.x < img0.x - 0.05 && img1.y < img0.y - 0.02, `the image moved (${img0.x},${img0.y} → ${img1.x},${img1.y})`);
  T.equal((await T.layers())[0].id, img0.id, "and stayed at the back");

  // Empty axes select the panel; the page margin, the figure.
  const empty = T.frac([0.5, 0.92]);
  await T.click(empty);
  T.equal(T.store.app.selection, { kind: "panel", id: T.panel().id }, "a click on empty axes selects the panel");
  await T.click([T.panel().cell.x0 + 2, T.panel().cell.y0 + 2]);
  T.equal(T.store.app.selection, null, "a click on the page margin selects the figure");
  await T.click(empty);

  // Right-click there and add a rectangle.
  const before = (await T.layers("shape")).length;
  T.pointer("pointerdown", empty, { button: 2 });
  T.pointer("pointerup", empty, { button: 2 });
  const item = await T.until(() => [...document.querySelectorAll(".popover .menuItem")].find((m) => m.textContent.trim() === "Rectangle"), "the context menu");
  await T.press(item);
  await T.until(async () => (await T.layers("shape")).length === before + 1, "the new rectangle");
  const added = (await T.layers("shape")).at(-1);
  T.equal(added.shape, "rect", "a rectangle was added");
  T.equal(T.store.app.selection, { kind: "shape", id: added.id }, "and selected");
  T.near(added.x + added.w / 2, 0.5, 0.02, "centred where the menu was opened");

  await T.key("z", { ctrl: true });
  T.equal((await T.layers("shape")).length, before, "undo removes it");
  T.check(T.store.app.selection?.kind !== "shape", "and the selection with it");
  T.equal(await T.layer(img0.id), img1, "the image is untouched");
  T.check(!document.querySelector(".popover"), "no menu is left open");
  await T.snap("image-end");
});
