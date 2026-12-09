// Window-test harness, injected ahead of each *.test.js by run.sh.
//
// Tests drive the real window with synthetic pointer and key events, read
// the engine's state after every step, and end the app with exit status 0
// (all checks passed) or 1. A test file is one call:
//
//     test(async (T) => { ... });
//
// Coordinates given to the helpers are page pixels (the figure's own
// space, as the engine's layout reports them), not screen pixels.

/* global SHOTS */
(() => {
  const inv = (command, args = {}) => window.__TAURI__.core.invoke(command, args);
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const log = (message) => inv("devLog", { message: String(message) });
  let failures = 0;
  let checks = 0;

  async function until(fn, what, timeout = 5000) {
    const t0 = performance.now();
    for (;;) {
      let v = null;
      try {
        v = await fn();
      } catch {
        // Not ready yet (the window is still being built).
      }
      if (v) return v;
      if (performance.now() - t0 > timeout) throw new Error(`timed out waiting for ${what}`);
      await wait(40);
    }
  }

  const T = {
    wait,
    log,
    until,
    /** The app's own modules (same instances the window runs). */
    canvas: null,
    store: null,

    /** The engine's view of the session. */
    state: () => inv("getState"),

    /** The first panel's layers (drawing order), optionally of one kind. */
    async layers(kind = null) {
      const layers = (await inv("getState")).doc.panels[0].layers;
      return kind ? layers.filter((l) => l.kind === kind) : layers;
    },

    async layer(id) {
      return (await T.layers()).find((l) => l.id === id);
    },

    /** The first panel's layout (axes, scales, hit regions). */
    panel: () => T.canvas.geometry().layout.panels[0],

    check(ok, message) {
      checks += 1;
      if (!ok) {
        failures += 1;
        log(`FAIL ${message}`);
      }
      return ok;
    },

    equal(actual, expected, message) {
      const a = JSON.stringify(actual);
      const e = JSON.stringify(expected);
      return T.check(a === e, `${message}: expected ${e}, got ${a}`);
    },

    near(actual, expected, tolerance, message) {
      return T.check(Math.abs(actual - expected) <= tolerance, `${message}: expected ${expected} ± ${tolerance}, got ${actual}`);
    },

    /** Page pixels → client coordinates. */
    client([x, y]) {
      const g = T.canvas.geometry();
      return [g.page.left + x * g.scale, g.page.top + y * g.scale];
    },

    /** Axes fractions → page pixels. */
    frac([fx, fy]) {
      const a = T.panel().axes;
      return [a.x0 + fx * (a.x1 - a.x0), a.y1 - fy * (a.y1 - a.y0)];
    },

    /** Data coordinates → page pixels (linear axes). */
    data([x, y]) {
      const l = T.panel();
      const map = (m, v) => m.p0 + ((v - m.min) / (m.max - m.min)) * (m.p1 - m.p0);
      return [map(l.x, x), map(l.y, y)];
    },

    pointer(type, at, opts = {}) {
      const [cx, cy] = T.client(at);
      const target = type === "pointerdown" ? document.elementFromPoint(cx, cy) || document.getElementById("stage") : document.getElementById("stage");
      const init = { bubbles: true, cancelable: true, composed: true, clientX: cx, clientY: cy, pointerId: 1, pointerType: "mouse", isPrimary: true, button: opts.button ?? 0, buttons: type === "pointerup" ? 0 : 1, ctrlKey: !!opts.ctrl, shiftKey: !!opts.shift, altKey: !!opts.alt };
      target.dispatchEvent(new PointerEvent(type, init));
    },

    /** Press at `from`, move in steps to `to`, release (also page pixels). */
    async drag(from, to, opts = {}) {
      const steps = opts.steps ?? 8;
      T.pointer("pointerdown", from, opts);
      for (let i = 1; i <= steps; i++) {
        T.pointer("pointermove", [from[0] + ((to[0] - from[0]) * i) / steps, from[1] + ((to[1] - from[1]) * i) / steps], opts);
        await wait(16);
      }
      T.pointer("pointerup", to, opts);
      await T.settle();
    },

    async click(at, opts = {}) {
      T.pointer("pointerdown", at, opts);
      T.pointer("pointerup", at, opts);
      await T.settle();
    },

    /** Drag a DOM element (a Layers row) to a client point. */
    async dragElement(el, [toX, toY], steps = 8) {
      const r = el.getBoundingClientRect();
      const [x0, y0] = [r.left + r.width / 2, r.top + r.height / 2];
      const ev = (type, x, y) => new PointerEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: y, pointerId: 1, pointerType: "mouse", isPrimary: true, button: 0, buttons: type === "pointerup" ? 0 : 1 });
      el.dispatchEvent(ev("pointerdown", x0, y0));
      for (let i = 1; i <= steps; i++) {
        dispatchEvent(ev("pointermove", x0 + ((toX - x0) * i) / steps, y0 + ((toY - y0) * i) / steps));
        await wait(16);
      }
      dispatchEvent(ev("pointerup", toX, toY));
      await T.settle();
    },

    /** Click a DOM element (a Layers row, a button). */
    async press(el) {
      if (typeof el === "string") el = await until(() => document.querySelector(el), el);
      el.click();
      await T.settle();
    },

    async key(key, opts = {}) {
      const target = document.activeElement || document.body;
      target.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ctrlKey: !!opts.ctrl, shiftKey: !!opts.shift, altKey: !!opts.alt }));
      await T.settle();
    },

    /** Let queued edits reach the engine and the figure redraw. */
    async settle() {
      await wait(60);
      await inv("getState");
      await wait(120);
    },

    async snap(name) {
      if (typeof SHOTS === "string" && SHOTS) await inv("devSnapshot", { path: `${SHOTS}/${name}.png` });
    },
  };

  // Anything the app logs as an error, or throws unhandled, fails the test.
  const appErrors = [];
  const consoleError = console.error.bind(console);
  console.error = (...args) => {
    appErrors.push(args.map(String).join(" "));
    consoleError(...args);
  };
  addEventListener("error", (e) => appErrors.push(`uncaught: ${e.message}`));
  addEventListener("unhandledrejection", (e) => appErrors.push(`unhandled rejection: ${e.reason}`));

  window.test = async (body) => {
    try {
      // Skip the splash and wait for the first figure.
      await wait(300);
      dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
      T.canvas = await import("/js/canvas.js");
      T.store = await import("/js/store.js");
      await until(() => T.canvas.geometry().layout && document.querySelector("#figure svg"), "the first figure", 15000);
      await wait(700);
      await body(T);
    } catch (e) {
      failures += 1;
      await log(`ERROR ${e && e.message ? `${e.message}\n${e.stack}` : e}`);
    }
    for (const message of appErrors) {
      failures += 1;
      await log(`APP ERROR ${message}`);
    }
    await log(`${checks} checks, ${failures} failed`);
    await inv("devExit", { code: failures ? 1 : 0 });
  };
})();
