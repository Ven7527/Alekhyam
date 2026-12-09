// fixture: crates/core/tests/fixtures/python/basicLine.plot
// The window draws the figure with the engine's bundled fonts.

test(async (T) => {
  const bundled = await window.__TAURI__.core.invoke("bundledFonts");
  // FontFaceSet is not spread-iterable in WebKitGTK; forEach works.
  const all = [];
  document.fonts.forEach((f) => all.push(f));
  const faces = all.filter((f) => bundled.some((b) => b.family === f.family.replace(/"/g, "")));
  T.equal(faces.length, bundled.length, "every bundled face is registered");
  T.check(faces.every((f) => f.status === "loaded"), "and loaded");
  for (const b of bundled) {
    const spec = `${b.italic ? "italic " : ""}${b.bold ? "bold " : ""}12px "${b.family}"`;
    T.check(document.fonts.check(spec), `${spec} is available`);
  }
  // The figure's text asks for a bundled family.
  const text = document.querySelector("#figure svg text");
  const family = text?.getAttribute("font-family") || getComputedStyle(text).fontFamily;
  T.check(bundled.some((b) => family.includes(b.family)), `figure text uses a bundled family (${family})`);
});
