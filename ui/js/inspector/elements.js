// @ts-check
// Reference lines, bands, text and shapes.

import { h } from "../dom.js";
import { section, prop, note, textInput, numberInput, slider, segmented, toggle, colorInput, button } from "../controls.js";
import { binder, setter, LINE_STYLES } from "./common.js";
import { run } from "../commands.js";

const ORIENT = [{ value: "horizontal", icon: "hLine", label: "Horizontal" }, { value: "vertical", icon: "vLine", label: "Vertical" }];

function common(b, entry) {
  const field = (key, make) => b.bind(make(setter(key)), (e) => e[key]);
  return {
    field,
    opacity: (min = 0.05) => prop("Opacity", field("alpha", (set) => slider({ min, max: 1, step: 0.05, decimals: 2, value: entry.alpha, onCommit: set }))),
    layer: () => prop("Layer", field("zorder", (set) => numberInput({ min: 0, max: 20, step: 1, decimals: 1, onCommit: set })), { tip: "Higher layers draw in front" }),
  };
}

export function refLinePanel(entry) {
  const b = binder();
  const { field, opacity, layer } = common(b, entry);
  return {
    el: h("div", {},
      section("Position", [
        prop("Direction", field("orientation", (set) => segmented(ORIENT, entry.orientation, set))),
        prop("At", field("position", (set) => numberInput({ step: 0.1, decimals: 6, onCommit: set }))),
        note("Or drag the line on the figure."),
      ]),
      section("Style", [
        prop("Colour", field("color", (set) => colorInput({ value: entry.color, autoColor: "#888888", onChange: set }))),
        prop("Line", field("linestyle", (set) => segmented(LINE_STYLES, entry.linestyle, set))),
        prop("Width", field("linewidth", (set) => slider({ min: 0.5, max: 6, step: 0.25, decimals: 2, value: entry.linewidth, onCommit: set }))),
        opacity(), layer(),
      ])),
    update: b.update,
  };
}

export function fillPanel(entry) {
  const b = binder();
  const { field, opacity, layer } = common(b, entry);
  return {
    el: h("div", {},
      section("Extent", [
        prop("Direction", field("orientation", (set) => segmented(ORIENT, entry.orientation, set))),
        prop("From", field("start", (set) => numberInput({ step: 0.1, decimals: 6, onCommit: set }))),
        prop("To", field("end", (set) => numberInput({ step: 0.1, decimals: 6, onCommit: set }))),
      ]),
      section("Style", [
        prop("Colour", field("color", (set) => colorInput({ value: entry.color, autoColor: "#1f77b4", onChange: set }))),
        opacity(0.01), layer(),
        prop("Legend", field("legendLabel", (set) => textInput({ placeholder: "Not in legend", onCommit: set }))),
      ])),
    update: b.update,
  };
}

export function textPanel(entry) {
  const b = binder();
  const { field, layer } = common(b, entry);
  const text = textInput({ value: entry.text, placeholder: "Text", onCommit: setter("text") });
  b.on((e) => text.set(e.text));
  text.el.classList.add("focusTarget");
  return {
    el: h("div", {},
      section("Text", [
        text.el,
        note("Math works: $\\tau$ = 0.83 s, m$^2$."),
        prop("Size", field("fontSize", (set) => numberInput({ min: 4, max: 96, step: 1, decimals: 1, unit: "pt", onCommit: set }))),
        prop("Weight", field("fontWeight", (set) => segmented([{ value: "light", label: "Light" }, { value: "normal", label: "Regular" }, { value: "bold", label: "Bold" }], entry.fontWeight, set))),
        prop("Colour", field("color", (set) => colorInput({ value: entry.color, allowAuto: false, onChange: set }))),
        prop("Rotation", field("rotation", (set) => slider({ min: 0, max: 359, step: 1, value: entry.rotation, onCommit: set }))),
      ]),
      section("Placement", [
        prop("Units", field("coordType", (set) => segmented([{ value: "axes", label: "Plot area 0–1" }, { value: "data", label: "Data" }], entry.coordType, set))),
        prop("Position", h("div", { class: "pair" },
          field("x", (set) => numberInput({ step: 0.01, decimals: 4, unit: "x", onCommit: set })),
          field("y", (set) => numberInput({ step: 0.01, decimals: 4, unit: "y", onCommit: set })))),
        prop("Anchor", h("div", { style: { display: "flex", flexDirection: "column", gap: "4px" } },
          field("ha", (set) => segmented([{ value: "left", label: "Left" }, { value: "center", label: "Centre" }, { value: "right", label: "Right" }], entry.ha, set)),
          field("va", (set) => segmented([{ value: "top", label: "Top" }, { value: "center", label: "Middle" }, { value: "bottom", label: "Bottom" }], entry.va, set)))),
        layer(),
        note("Drag the text on the figure, or nudge it with the arrow keys."),
      ])),
    update: b.update,
  };
}

export function shapePanel(entry) {
  const b = binder();
  const { field, opacity, layer } = common(b, entry);
  const isImage = entry.kind === "image";
  const geo = (key, unit) => field(key, (set) => numberInput({ min: 0, max: 1, step: 0.01, decimals: 4, unit, onCommit: set }));
  const fillOn = toggle("", !!entry.fill, (v) => setter("fill")(v ? "#cfe3ff" : null));
  const fillColor = colorInput({ value: entry.fill, allowAuto: false, autoColor: "#cfe3ff", onChange: setter("fill") });
  const fillRow = prop("Fill colour", fillColor.el);
  b.on((e) => {
    fillOn.set(!!e.fill);
    fillColor.set(e.fill);
    fillRow.classList.toggle("disabled", !e.fill);
  });
  const style = isImage ? [opacity()] : [
    prop("Outline", field("color", (set) => colorInput({ value: entry.color, allowAuto: false, autoColor: "#e4572e", onChange: set }))),
    prop("Width", field("linewidth", (set) => slider({ min: 0, max: 12, step: 0.5, decimals: 1, value: entry.linewidth, onCommit: set }))),
    prop("Filled", fillOn.el),
    fillRow,
    opacity(),
  ];
  return {
    el: h("div", {},
      section("Geometry", [
        prop("Position", h("div", { class: "pair" }, geo("x", "x"), geo("y", "y"))),
        prop("Size", h("div", { class: "pair" }, geo("w", "w"), geo("h", "h"))),
        isImage ? null : prop("Rotation", field("angle", (set) => slider({ min: 0, max: 359, step: 1, decimals: 1, value: entry.angle, onCommit: set }))),
        note("Fractions of the plot area. Drag on the figure; Ctrl keeps proportions, Alt turns off snapping."),
      ]),
      section("Style", style),
      section("Arrange", [
        prop("Locked", field("locked", (set) => toggle("", false, set)), { tip: "A locked shape can't be moved on the figure" }),
        layer(),
        h("div", { class: "row" }, button("Bring to front", () => run("shape.front"), { iconName: "front", cls: "small" }), button("Send to back", () => run("shape.back"), { iconName: "backward", cls: "small" })),
      ])),
    update: b.update,
  };
}
