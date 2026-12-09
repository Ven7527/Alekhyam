// @ts-check
// The figure's fonts come from the engine, not the system: it measures
// every label with its bundled files, so the window must draw with the very
// same ones or text would not fit the space the layout gave it. They arrive
// as TTF bytes (WOFF can stall WebKitGTK) and are registered under the
// same family names the SVG asks for.

import { invoke } from "./api.js";

export async function loadBundledFonts() {
  /** @type {{family: string, bold: boolean, italic: boolean}[]} */
  const list = await invoke("bundledFonts");
  await Promise.all(list.map(async (f, index) => {
    try {
      const text = atob(await invoke("fontData", { index }));
      const data = new Uint8Array(text.length);
      for (let i = 0; i < text.length; i++) data[i] = text.charCodeAt(i);
      const face = new FontFace(f.family, data, { weight: f.bold ? "bold" : "normal", style: f.italic ? "italic" : "normal" });
      document.fonts.add(await face.load());
    } catch (e) {
      // A missing face falls back to the system's; the app still works.
      console.error(`Could not load ${f.family}`, e);
    }
  }));
}
