// @ts-check
// The bridge to the Rust side. Everything stateful lives there; these are
// plain request/response calls plus a couple of push events.

/** @returns {any} */
function tauri() {
  // @ts-ignore — injected by Tauri (app.withGlobalTauri)
  return window.__TAURI__;
}

/**
 * @param {string} command
 * @param {Record<string, any>} [args]
 */
export function invoke(command, args = {}) {
  return tauri().core.invoke(command, args);
}

/**
 * @param {string} event
 * @param {(payload: any) => void} handler
 */
export function listen(event, handler) {
  return tauri().event.listen(event, (e) => handler(e.payload));
}

/** Files dragged over the window (enter/leave), for the drop highlight. */
export function onDragHover(handler) {
  listen("tauri://drag-enter", () => handler(true));
  listen("tauri://drag-leave", () => handler(false));
  listen("tauri://drag-drop", () => handler(false));
}
