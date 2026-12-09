// @ts-check
// 24×24 line icons in currentColor.

const P = {
  plus: '<path d="M12 5v14M5 12h14"/>',
  minus: '<path d="M5 12h14"/>',
  close: '<path d="M6 6l12 12M18 6 6 18"/>',
  check: '<path d="m5 12.5 4.5 4.5L19 7.5"/>',
  chevron: '<path d="m9 6 6 6-6 6"/>',
  chevronDown: '<path d="m6 9 6 6 6-6"/>',
  more: '<circle cx="5" cy="12" r="1.3" fill="currentColor"/><circle cx="12" cy="12" r="1.3" fill="currentColor"/><circle cx="19" cy="12" r="1.3" fill="currentColor"/>',
  search: '<circle cx="11" cy="11" r="6.5"/><path d="m20 20-4.2-4.2"/>',
  undo: '<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>',
  redo: '<path d="m15 14 5-5-5-5"/><path d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13"/>',
  export: '<path d="M12 15V3M7 8l5-5 5 5"/><path d="M5 13v6a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-6"/>',
  open: '<path d="M3 18V6.5A1.5 1.5 0 0 1 4.5 5H9l2 2.5h7A1.5 1.5 0 0 1 19.5 9v1.5"/><path d="M3 18l2.6-6.4A1.5 1.5 0 0 1 7 10.5h13.5a1 1 0 0 1 .9 1.4L19 18.5a1.5 1.5 0 0 1-1.4 1H4.5A1.5 1.5 0 0 1 3 18z"/>',
  file: '<path d="M14 3H6.5A1.5 1.5 0 0 0 5 4.5v15A1.5 1.5 0 0 0 6.5 21h11a1.5 1.5 0 0 0 1.5-1.5V8z"/><path d="M14 3v5h5"/>',
  table: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 9.5h18M3 15h18M9 4v16"/>',
  save: '<path d="M5 3h11l5 5v11.5a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 19.5v-15A1.5 1.5 0 0 1 4.5 3z"/><path d="M7 3v5h8V3M7 21v-7h10v7"/>',
  trash: '<path d="M4 7h16M9 7V4.5h6V7M18 7l-.8 12.5a1.5 1.5 0 0 1-1.5 1.5H8.3a1.5 1.5 0 0 1-1.5-1.5L6 7"/>',
  copy: '<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/>',
  clipboard: '<rect x="6" y="4" width="12" height="17" rx="2"/><path d="M9 4V3h6v1"/>',
  eye: '<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="2.8"/>',
  eyeOff: '<path d="M4 4l16 16M10 6a9.6 9.6 0 0 1 2-.5c6 0 9.5 6.5 9.5 6.5a17 17 0 0 1-2.6 3.4M6.6 6.9C4 8.6 2.5 12 2.5 12S6 18.5 12 18.5a9 9 0 0 0 4.3-1.1M9.9 9.9a2.8 2.8 0 0 0 4 4"/>',
  lock: '<rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>',
  unlock: '<rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V8a4 4 0 0 1 7.6-1.8"/>',
  cursor: '<path d="M5 3l14 7.5-6 1.8-2.5 6.2z"/>',
  hand: '<path d="M8 13V5.5a1.5 1.5 0 0 1 3 0V11M11 10.5V4a1.5 1.5 0 0 1 3 0v6.5M14 10.5V5.5a1.5 1.5 0 0 1 3 0V14a7 7 0 0 1-7 7h-.5a6 6 0 0 1-4.7-2.3L3 15.5a1.6 1.6 0 0 1 2.4-2.1L8 15.5"/>',
  zoom: '<circle cx="10.5" cy="10.5" r="6.5"/><path d="m20 20-4.8-4.8M8 10.5h5M10.5 8v5"/>',
  fit: '<path d="M4 9V5a1 1 0 0 1 1-1h4M15 4h4a1 1 0 0 1 1 1v4M20 15v4a1 1 0 0 1-1 1h-4M9 20H5a1 1 0 0 1-1-1v-4"/>',
  back: '<path d="M19 12H5M11 6l-6 6 6 6"/>',
  forward: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  line: '<path d="M3 17c4-1 5-9 9-9s5 6 9 4"/>',
  scatter: '<circle cx="6" cy="16" r="1.8"/><circle cx="10" cy="9" r="1.8"/><circle cx="15" cy="13" r="1.8"/><circle cx="18.5" cy="6" r="1.8"/>',
  histogram: '<path d="M4 20V13h4v7M8 20V6h4v14M12 20V10h4v10M16 20v-5h4v5"/>',
  fitCurve: '<path d="M4 18C8 18 9 6 13 6s5 9 7 9"/><circle cx="4" cy="18" r="1.4"/><circle cx="20" cy="15" r="1.4"/>',
  compare: '<path d="M4 7h11M4 7l3-3M4 7l3 3M20 17H9M20 17l-3-3M20 17l-3 3"/>',
  hLine: '<path d="M3 12h18" stroke-dasharray="3 2.5"/>',
  vLine: '<path d="M12 3v18" stroke-dasharray="3 2.5"/>',
  band: '<rect x="3" y="8" width="18" height="8" rx="1" fill="currentColor" fill-opacity="0.25"/>',
  vBand: '<rect x="8" y="3" width="8" height="18" rx="1" fill="currentColor" fill-opacity="0.25"/>',
  text: '<path d="M5 6V4.5h14V6M12 4.5V20M9 20h6"/>',
  rect: '<rect x="4" y="6" width="16" height="12" rx="1"/>',
  roundrect: '<rect x="4" y="6" width="16" height="12" rx="4"/>',
  ellipse: '<ellipse cx="12" cy="12" rx="8.5" ry="6.5"/>',
  triangle: '<path d="M12 4 20.5 19h-17z"/>',
  pentagon: '<path d="m12 3.5 8.5 6.2-3.2 10H6.7l-3.2-10z"/>',
  hexagon: '<path d="m12 3 8 4.5v9L12 21l-8-4.5v-9z"/>',
  star: '<path d="m12 3.5 2.6 5.6 6 .7-4.5 4.1 1.2 6-5.3-3-5.3 3 1.2-6-4.5-4.1 6-.7z"/>',
  image: '<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="8.5" cy="9.5" r="1.8"/><path d="m21 16-5-5-9 9"/>',
  figure: '<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M7 16l3.5-4 3 2.5L17 9"/>',
  legend: '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M6 10h3M6 14h3M12 10h6M12 14h6"/>',
  function: '<path d="M14 4h-1.5A2.5 2.5 0 0 0 10 6.5V20M7 11h6M15 13l5 5M20 13l-5 5"/>',
  column: '<rect x="5" y="3" width="14" height="18" rx="2"/><path d="M5 8h14"/>',
  warning: '<path d="M12 3 2 20h20z"/><path d="M12 9.5v5M12 17v.5"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v6M12 7.5v.5"/>',
  error: '<circle cx="12" cy="12" r="9"/><path d="m9 9 6 6M15 9l-6 6"/>',
  question: '<circle cx="12" cy="12" r="9"/><path d="M9.5 9a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6v.6M12 17v.5"/>',
  ok: '<circle cx="12" cy="12" r="9"/><path d="m8 12.5 3 3 5-6"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
  moon: '<path d="M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z"/>',
  settings: '<path d="M4 7h10M18 7h2M4 12h4M12 12h8M4 17h12M20 17h0"/><circle cx="16" cy="7" r="2"/><circle cx="10" cy="12" r="2"/><circle cx="18" cy="17" r="2"/>',
  reload: '<path d="M21 4v6h-6"/><path d="M20.5 10A8.5 8.5 0 1 0 19 16.5"/>',
  layers: '<path d="m12 3 9 5-9 5-9-5z"/><path d="m3 13 9 5 9-5"/>',
  drop: '<path d="M12 3v12M7 10l5 5 5-5"/><path d="M4 15v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3"/>',
  grip: '<circle cx="9" cy="7" r="1" fill="currentColor"/><circle cx="15" cy="7" r="1" fill="currentColor"/><circle cx="9" cy="12" r="1" fill="currentColor"/><circle cx="15" cy="12" r="1" fill="currentColor"/><circle cx="9" cy="17" r="1" fill="currentColor"/><circle cx="15" cy="17" r="1" fill="currentColor"/>',
  front: '<rect x="8" y="8" width="12" height="12" rx="1.5" fill="currentColor" fill-opacity="0.2"/><path d="M16 8V5.5A1.5 1.5 0 0 0 14.5 4h-9A1.5 1.5 0 0 0 4 5.5v9A1.5 1.5 0 0 0 5.5 16H8"/>',
  backward: '<rect x="4" y="4" width="12" height="12" rx="1.5" fill="currentColor" fill-opacity="0.2"/><path d="M8 16v2.5A1.5 1.5 0 0 0 9.5 20h9a1.5 1.5 0 0 0 1.5-1.5v-9A1.5 1.5 0 0 0 18.5 8H16"/>',
  // Line styles and markers, drawn as they will look.
  lineSolid: '<path d="M3 12h18" stroke-width="2"/>',
  lineDashed: '<path d="M3 12h18" stroke-width="2" stroke-linecap="butt" stroke-dasharray="5 3"/>',
  lineDotted: '<path d="M3.5 12h17" stroke-width="2.2" stroke-dasharray="0.1 4"/>',
  lineDashDot: '<path d="M3 12h18" stroke-width="2" stroke-linecap="butt" stroke-dasharray="6 2.5 1.5 2.5"/>',
  markerNone: '<path d="M6 18 18 6" stroke-opacity="0.5"/>',
  markerCircle: '<circle cx="12" cy="12" r="5" fill="currentColor"/>',
  markerSquare: '<rect x="7.5" y="7.5" width="9" height="9" fill="currentColor"/>',
  markerTriangle: '<path d="m12 6.5 6 10.5H6z" fill="currentColor"/>',
  markerDiamond: '<path d="m12 5.5 6 6.5-6 6.5-6-6.5z" fill="currentColor"/>',
  markerPlus: '<path d="M12 6v12M6 12h12" stroke-width="2"/>',
  markerCross: '<path d="m7 7 10 10M17 7 7 17" stroke-width="2"/>',
  markerStar: '<path d="m12 5.5 1.9 4.2 4.6.4-3.5 3 1.1 4.5-4.1-2.4-4.1 2.4 1.1-4.5-3.5-3 4.6-.4z" fill="currentColor"/>',
  markerPoint: '<circle cx="12" cy="12" r="2" fill="currentColor"/>',
  // Panels and layouts.
  grid: '<rect x="3.5" y="3.5" width="17" height="17" rx="2"/><path d="M12 3.5v17M3.5 12h17"/>',
  panel: '<rect x="3.5" y="4.5" width="17" height="15" rx="2"/><path d="M7 16l3.5-4 3 2.5L17 9"/>',
  splitRight: '<rect x="3.5" y="4.5" width="17" height="15" rx="2"/><path d="M12 4.5v15M15 12h3M16.5 10.5v3"/>',
  splitBelow: '<rect x="3.5" y="4.5" width="17" height="15" rx="2"/><path d="M3.5 12h17M12 14.5v3M10.5 16h3"/>',
  inset: '<rect x="3.5" y="4.5" width="17" height="15" rx="2"/><rect x="12" y="7" width="6" height="5" rx="1" fill="currentColor" fill-opacity="0.25"/>',
  residuals: '<rect x="3.5" y="3.5" width="17" height="17" rx="2"/><path d="M3.5 15h17"/>',
  // Arrange: left is the back of the stack, right the front.
  toBack: '<path d="M6 5v14"/><path d="m16 7-5 5 5 5"/>',
  backwardOne: '<path d="m14 7-5 5 5 5"/>',
  forwardOne: '<path d="m10 7 5 5-5 5"/>',
  toFront: '<path d="M18 5v14"/><path d="m8 7 5 5-5 5"/>',
  palette: '<path d="M12 3a9 9 0 0 0 0 18c1.1 0 1.8-.8 1.8-1.8 0-.5-.2-.9-.5-1.2-.3-.3-.5-.7-.5-1.2 0-1 .8-1.8 1.8-1.8H17a4 4 0 0 0 4-4c0-4.4-4-8-9-8z"/><circle cx="7.5" cy="11" r="1.1" fill="currentColor"/><circle cx="10" cy="7" r="1.1" fill="currentColor"/><circle cx="15" cy="7.5" r="1.1" fill="currentColor"/>',
  help: '<circle cx="12" cy="12" r="9"/><path d="M9.5 9a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6v.6M12 17v.5"/>',
  sparkle: '<path d="M12 3v4M12 17v4M3 12h4M17 12h4M6 6l2.5 2.5M15.5 15.5 18 18M6 18l2.5-2.5M15.5 8.5 18 6"/>',
};

/** An icon as an SVG string. */
export function icon(name, extra = "") {
  return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" ${extra}>${P[name] || P.rect}</svg>`;
}

/** The icon for a layer, from its kind and what it shows. */
export function layerIcon(kind, e) {
  switch (kind) {
    case "series":
      return e?.plot === "scatter" ? "scatter" : e?.plot === "histogram" ? "histogram" : "line";
    case "fit":
      return "fitCurve";
    case "metric":
      return "compare";
    case "refLine":
      return e?.orientation === "vertical" ? "vLine" : "hLine";
    case "band":
      return e?.orientation === "vertical" ? "vBand" : "band";
    case "text":
      return "text";
    case "shape":
      return P[e?.shape] ? e.shape : "rect";
    case "image":
      return "image";
    default:
      return "figure";
  }
}
