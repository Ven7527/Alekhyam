// @ts-check
// The opening card: it eases in, the illustration is "painted" left to
// right, ALEKHYAM types out with a block cursor, then everything fades.
// Click or press a key to skip.

import { h, fromHtml } from "./dom.js";

const IN_MS = 400;
const PAINT_MS = 950;
const TITLE_MS = 850;
const HOLD_MS = 1100;
const FADE_MS = 450;
const WORD = "ALEKHYAM";

export async function showSplash() {
  const art = h("div", { class: "splashArt" });
  const typed = h("span", {});
  const cursor = h("span", { class: "splashCursor" });
  // The untyped rest stays invisible so the word grows rightward in place.
  const rest = h("span", { style: { visibility: "hidden" } }, WORD);
  const word = h("div", { class: "splashWord" }, typed, cursor, rest);
  word.style.visibility = "hidden";
  const card = h("div", { class: "splashCard" }, art, word);
  const root = h("div", { id: "splash" }, card);
  document.body.append(root);
  try {
    const svg = fromHtml(await fetch("assets/splash.svg").then((r) => r.text()));
    // The artwork has a fixed pixel size and no viewBox; give it one that
    // frames just the drawing so it scales to the card edge to edge.
    svg.removeAttribute("width");
    svg.removeAttribute("height");
    svg.setAttribute("viewBox", "17 30 1030 647");
    svg.setAttribute("preserveAspectRatio", "xMidYMid meet");
    art.append(svg);
  } catch {
    // The art is decoration; the app must start regardless.
  }

  let done = false;
  const timers = [];
  const later = (ms, fn) => timers.push(window.setTimeout(fn, ms));
  const finish = () => {
    if (done) return;
    done = true;
    timers.forEach(clearTimeout);
    root.classList.add("fade");
    window.setTimeout(() => root.remove(), FADE_MS);
    removeEventListener("keydown", finish, true);
  };
  root.addEventListener("pointerdown", finish);
  addEventListener("keydown", finish, true);

  requestAnimationFrame(() => card.classList.add("in"));
  later(IN_MS, () => art.classList.add("paint"));
  later(IN_MS + PAINT_MS, () => {
    word.style.visibility = "visible";
    for (let i = 1; i <= WORD.length; i++) later((TITLE_MS / WORD.length) * i, () => {
      typed.textContent = WORD.slice(0, i);
      rest.textContent = WORD.slice(i);
    });
    later(TITLE_MS, () => cursor.classList.add("blink"));
  });
  later(IN_MS + PAINT_MS + TITLE_MS + HOLD_MS, finish);
}
