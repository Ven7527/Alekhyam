// fixture: @bench100k
// The phase 4 gate: on a 3 × 3 figure with 100,000 points in every panel,
// an edit reaches the screen in under 50 ms (median of 15), measured from
// the edit to the redrawn figure being in the page.

test(async (T) => {
  const commands = await import("/js/commands.js");
  await commands.applyLayout(3, 3);
  await T.settle();
  const ids = (await T.state()).doc.panels.map((p) => p.id);
  const file = (await T.state()).files[0].label;
  await T.store.edit((d) => {
    d.panels.forEach((p, k) => {
      p.layers = [{ kind: "series", id: 0, show: true, xData: [file, "t"], yData: [file, `y${k}`] }];
    });
  }, { force: true });
  await T.until(() => T.canvas.geometry().layout.panels.length === 9, "nine drawn panels");
  await T.wait(500);
  T.equal(ids.length, 9, "a 3 × 3 grid");

  // Time an edit to one panel until the redrawn SVG is in the page.
  const once = async (size) => {
    const before = T.canvas.geometry().layout;
    const t0 = performance.now();
    T.store.edit((d) => void (d.panels[4].axes.titleSize = size), { coalesce: "perf", force: true });
    // Check every frame (the harness's own wait polls too coarsely here).
    while (T.canvas.geometry().layout === before) {
      if (performance.now() - t0 > 5000) throw new Error("no redraw");
      await new Promise(requestAnimationFrame);
    }
    return performance.now() - t0;
  };
  const times = [];
  for (let i = 0; i < 15; i++) times.push(await once(12 + (i % 2) * 2 + i * 0.01));
  times.sort((a, b) => a - b);
  const median = times[7];
  await T.log(`edit to screen, 3 × 3 at 100k points: median ${median.toFixed(1)} ms (min ${times[0].toFixed(1)}, max ${times[14].toFixed(1)})`);
  T.check(median < 50, `median edit-to-screen ${median.toFixed(1)} ms is under 50 ms`);
  T.check(document.querySelectorAll("#figure svg").length === 1, "one figure on the page");
});
