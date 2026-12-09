// @ts-check
// Start-up: assemble the studio, load settings and session, wire events.

import { invoke, listen, onDragHover } from "./api.js";
import { h, setChildren, isTyping } from "./dom.js";
import { app, on, setView, setToastHook, select } from "./store.js";
import { installTooltips, toast } from "./overlays.js";
import { buildTopBar } from "./shell.js";
import { buildSidebar } from "./sidebar.js";
import { buildStage, setDropping, render } from "./canvas.js";
import { buildDrawer } from "./drawer.js";
import { buildInspector } from "./inspector/index.js";
import { installShortcuts, reportOpen } from "./commands.js";
import { showSplash } from "./splash.js";
import { loadBundledFonts } from "./fonts.js";

const systemDark = matchMedia("(prefers-color-scheme: dark)");
function applyTheme() {
  const t = app.settings.theme;
  document.documentElement.dataset.theme = t === "light" || (t === "system" && !systemDark.matches) ? "light" : "dark";
}

async function start() {
  installTooltips();
  setToastHook(toast);
  showSplash();
  // Fonts load while the splash plays; the first figure needs them.
  const [boot] = await Promise.all([invoke("bootstrap"), loadBundledFonts()]);
  Object.assign(app, { settings: boot.settings, fonts: boot.fonts, palettes: boot.palettes, version: boot.version });
  applyTheme();
  systemDark.addEventListener("change", applyTheme);
  on("settings", () => {
    applyTheme();
    render();
  });

  const workspace = h("main", { id: "workspace" }, buildSidebar(), h("div", { id: "center" }, buildStage(), buildDrawer()), buildInspector());
  setChildren(/** @type {HTMLElement} */ (document.getElementById("app")), buildTopBar(), workspace);
  on("view", () => workspace.classList.toggle("noData", !app.view.files.length));

  installShortcuts(isTyping);
  listen("data-reloaded", async () => {
    setView(await invoke("getState"));
    toast("Reloaded changed files");
  });
  listen("files-opened", async (result) => {
    setView(await invoke("getState"));
    reportOpen(result);
  });
  onDragHover(setDropping);

  setView(boot.view);
  select(null);
  if (boot.opened) reportOpen(boot.opened);
}

start().catch((e) => {
  console.error(e);
  document.body.append(h("pre", { style: { color: "#f2555a", padding: "16px" } }, `Alekhyam failed to start:\n${e}`));
});
