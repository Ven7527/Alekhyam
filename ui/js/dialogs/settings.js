// @ts-check
// App preferences.

import { h } from "../dom.js";
import { app, updateSettings, requestRender } from "../store.js";
import { dialog } from "../overlays.js";
import { prop, note, segmented, toggle } from "../controls.js";

export function openSettings() {
  const s = app.settings;
  return dialog({
    title: "Settings",
    ok: null,
    cancel: "Done",
    width: 440,
    body: h("div", { style: { display: "flex", flexDirection: "column", gap: "12px" } },
      prop("Theme", segmented([{ value: "dark", label: "Dark", icon: "moon" }, { value: "light", label: "Light", icon: "sun" }, { value: "system", label: "System" }], s.theme, (v) => updateSettings({ theme: v })).el),
      note("The figure is always white — that's how it will be printed."),
      prop("Live reload", toggle("Re-read files when they change on disk", s.liveReload, (v) => updateSettings({ liveReload: v })).el),
      prop("Redraw", toggle("Update the figure after every change", s.autoPlot, async (v) => {
        await updateSettings({ autoPlot: v });
        if (v) requestRender(true);
      }).el),
      note("With redraw off, press Ctrl+Enter or use Redraw now in the search bar to refresh.")),
  });
}
