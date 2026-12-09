// fixture: crates/core/tests/fixtures/python/shapesAndImage.plot
// Shape drag chains: resize released outside the page, a second drag, undo;
// aspect-locked resize, duplicate, a nudge burst, undo and redo.

const UNITS = { sw: [-1, -1], se: [1, -1], ne: [1, 1], nw: [-1, 1] };

test(async (T) => {
  const shape = async (id) => (await T.state()).doc.shapes.find((s) => s.id === id);
  const centre = (s) => T.frac([s.x + s.w / 2, s.y + s.h / 2]);
  /** A corner handle in page pixels, rotated with the shape. */
  const corner = (s, name) => {
    const a = T.canvas.geometry().layout.axes;
    const [cx, cy] = centre(s);
    const hw = (s.w / 2) * (a.x1 - a.x0);
    const hh = (s.h / 2) * (a.y1 - a.y0);
    const th = (s.angle * Math.PI) / 180;
    const [ux, uy] = UNITS[name];
    const vx = ux * hw;
    const vy = uy * hh;
    return [cx + vx * Math.cos(th) - vy * Math.sin(th), cy - (vx * Math.sin(th) + vy * Math.cos(th))];
  };
  const selection = () => T.store.app.selection;

  // ── Chain A ──────────────────────────────────────────────────────
  const rect0 = await shape(2);
  await T.click(centre(rect0));
  T.equal(selection(), { kind: "shape", id: 2 }, "a click selects the rectangle");

  // Resize from the top-right handle and let go outside the page.
  const g = T.canvas.geometry();
  const outside = [g.layout.width + 40, -30];
  await T.drag(corner(rect0, "ne"), outside);
  const rect1 = await shape(2);
  T.check(rect1.w > rect0.w && rect1.h > rect0.h, `released outside, the rectangle still grew (${rect0.w}×${rect0.h} → ${rect1.w}×${rect1.h})`);
  T.near(rect1.x, rect0.x, 1e-3, "the opposite corner stays put (x)");
  T.near(rect1.y, rect0.y, 1e-3, "the opposite corner stays put (y)");
  T.check(document.querySelectorAll(`#overlay line[stroke="#e4572e"]`).length === 0, "no snapping guides are left behind");

  // The next press starts a fresh drag on another shape.
  const tri0 = await shape(4);
  await T.drag(centre(tri0), [centre(tri0)[0] + 60, centre(tri0)[1] - 30]);
  const tri1 = await shape(4);
  T.equal(selection(), { kind: "shape", id: 4 }, "the triangle is selected");
  T.check(tri1.x > tri0.x + 0.02 && tri1.y > tri0.y + 0.02, "the triangle moved");
  T.equal(await shape(2), rect1, "the rectangle did not move with it");

  await T.key("z", { ctrl: true });
  T.equal(await shape(4), tri0, "undo puts the triangle back");
  T.equal(await shape(2), rect1, "and leaves the resize alone");
  await T.key("z", { ctrl: true });
  T.equal(await shape(2), rect0, "a second undo reverts the resize");

  // ── Chain B ──────────────────────────────────────────────────────
  const hex0 = await shape(6);
  await T.click(centre(hex0));
  await T.drag(corner(hex0, "se"), [corner(hex0, "se")[0] + 50, corner(hex0, "se")[1] + 10], { ctrl: true });
  const hex1 = await shape(6);
  const a = T.canvas.geometry().layout.axes;
  const ratio = (s) => (s.w * (a.x1 - a.x0)) / (s.h * (a.y1 - a.y0));
  T.check(hex1.w > hex0.w, "the hexagon grew");
  T.near(ratio(hex1), ratio(hex0), 0.02, "Ctrl kept its proportions");

  const before = (await T.state()).doc.shapes.length;
  await T.key("d", { ctrl: true });
  const shapes = (await T.state()).doc.shapes;
  T.equal(shapes.length, before + 1, "Ctrl+D duplicated the hexagon");
  const copy = shapes.find((s) => s.id === selection()?.id);
  T.check(!!copy && copy.id !== 6 && copy.kind === "hexagon", "the copy is selected");

  document.getElementById("stage").focus();
  for (let i = 0; i < 5; i++) await T.key("ArrowRight");
  const nudged = await shape(copy.id);
  T.near(nudged.x, copy.x + 0.05, 1e-6, "five nudges move it five steps");
  T.equal(await shape(6), hex1, "the original stays where it was");

  await T.key("z", { ctrl: true });
  T.equal(await shape(copy.id), copy, "one undo takes back the whole nudge burst");
  await T.key("y", { ctrl: true });
  T.equal(await shape(copy.id), nudged, "redo brings it back");
  await T.snap("shapes-end");
});
