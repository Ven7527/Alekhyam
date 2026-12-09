// @ts-check
// The user guide, keyboard shortcuts, and About.

import { h, fromHtml } from "../dom.js";
import { app } from "../store.js";
import { dialog } from "../overlays.js";
import { COMMANDS } from "../commands.js";

const PAGES = [
  ["Quick start", `
<h2>Quick start</h2>
<ol>
<li>Open files with <b>Open data…</b> (<kbd>Ctrl+O</kbd>) or drop them anywhere on the window. A first series is plotted for you.</li>
<li>Everything on the figure is a <b>layer</b> in the left column — series, fits, comparisons, lines, bands, text and shapes. Click one (or click it on the figure) and edit it in the <b>inspector</b> on the right. Click empty space to edit the figure itself: labels, axes, fonts, legend, size.</li>
<li>Add more with <b>Add</b> above the layers, the <b>+</b> next to any column, or right-click the figure.</li>
<li><b>Export</b> (top right, <kbd>Ctrl+E</kbd>) saves PNG, PDF or SVG.</li>
</ol>
<p>Press <kbd>Ctrl+K</kbd> to search every command, layer and recent file.</p>`],
  ["Loading data", `
<h2>Loading data</h2>
<h3>Opening files</h3>
<p>Use <b>Open data…</b> or drop files onto the window. Supported formats:</p>
<table>
<tr><th>Format</th><th>How it's read</th></tr>
<tr><td>.csv / .txt</td><td>Delimiter detected automatically — comma, semicolon, tab, pipe, or runs of spaces. The first row is the header.</td></tr>
<tr><td>.npy</td><td>A saved NumPy array. 1D → one column named <code>value</code>; 2D → one column per array column; structured arrays use their field names.</td></tr>
<tr><td>.npz</td><td>A NumPy archive. Each array becomes its own column(s), named after its key. Shorter arrays are padded with empty cells.</td></tr>
</table>
<p>Two files with the same name get suffixes: <code>file.csv (2)</code>, <code>file.csv (3)</code>, …</p>
<h3>Columns and types</h3>
<p>A column is numeric when every non-empty cell is a number (<code>NA</code>, <code>NaN</code>, blank count as empty). ISO dates (<code>2024-03-01</code>, <code>2024-03-01 14:30</code>) are recognised and plotted on a date axis with rotated labels.</p>
<h3>Preview, stats, recent files</h3>
<p>Click a file to open the <b>data drawer</b> under the figure: the first 1 000 rows, or per-column <b>Statistics</b>. Expand a file to see its columns. Recent files are on the welcome screen, in the app menu, and in search.</p>
<h3>Live reload</h3>
<p>Loaded files are watched: edit a CSV elsewhere and the chart updates. Turn it off in <b>Settings</b>, or reload by hand with <kbd>Ctrl+R</kbd>.</p>
<h3>New columns — the formula builder</h3>
<p><b>New column</b> (the ƒ button by Files) builds a column from a formula. Click a column to insert it, tap a function or operator, and watch the live preview:</p>
<ul>
<li><code>sqrt(x**2 + y**2)</code></li>
<li><code>exp(-time / tau)</code></li>
<li><code>pi * radius ** 2</code></li>
<li><code>log(signal) / log(2)</code></li>
</ul>
<p>Functions: <code>sin cos tan arcsin arccos arctan arctan2 sinh cosh tanh exp log log10 log2 sqrt abs mean floor ceil round minimum maximum power</code>; constants <code>pi</code> and <code>e</code>; <code>**</code> for powers. Column names with spaces, or that clash with a function or keyword, go in backticks — <code>\`flow rate\` / time</code>. The chips insert the right form for you.</p>`],
  ["Layers & inspector", `
<h2>Layers &amp; the inspector</h2>
<p>The left column lists every part of the figure — series, curve fits, comparisons, reference lines, bands, text, shapes and images — as one stack in drawing order: the top row is drawn first, and lower rows draw in front of it. Series appear in the legend in the same order.</p>
<ul>
<li><b>Click</b> a layer to edit it on the right. <b>Drag</b> any layer up or down to restack it, or use <b>Order</b> in the inspector, <kbd>]</kbd> / <kbd>[</kbd> (front / back) and <kbd>Ctrl+]</kbd> / <kbd>Ctrl+[</kbd> (one step).</li>
<li>The eye hides a layer without deleting it; the lock stops a shape from being moved.</li>
<li>Right-click a layer for duplicate, delete, <b>show only this</b>, and ordering.</li>
<li>Edits apply as you make them. <kbd>Ctrl+Z</kbd> undoes; a slider drag is one step.</li>
</ul>
<h3>Series</h3>
<p>Pick Y and X from any loaded file (same number of rows), the type (line, scatter, histogram) and the axis (left or right). Style covers colour, line, markers, size, opacity and drawing order. Optional extras: <b>error bars</b> from a ± column, <b>colour by column</b> (viridis), a centred <b>rolling average</b>, and a <b>row filter</b> such as <code>y &gt; 0 and x &lt; 5</code>, checked as you type.</p>
<h3>The figure</h3>
<p>With nothing selected the inspector edits the figure: title and labels (blank = automatic, <code>#none</code> hides, <code>$…$</code> for math), axis ranges, log scales, reversed axes, tick counts, grid, fonts and sizes, legend, aspect, and the <b>figure size</b> — fit the window, or a fixed size in inches with journal presets. The size button in the tool strip under the figure switches between them too.</p>`],
  ["Panels", `
<h2>Panels (subplots)</h2>
<p>A figure can hold several panels in a grid. The <b>layout button</b> next to the project name picks the grid: hover over the cells for rows × columns, or choose a preset — side by side, stacked, 2 × 2, three stacked, main + residuals (3 : 1), main + inset. Figure › Layout sets up to 6 × 6 and the gaps.</p>
<ul>
<li><b>Click</b> empty axes to select a panel; it becomes the <b>active</b> panel (outlined), where new layers go. Click the page margin for the figure.</li>
<li>Right-click a panel to <b>split</b> it right or below, add an <b>inset</b>, duplicate or delete it.</li>
<li>In the Layers list, drag a layer onto another panel to move it there.</li>
<li>Axes line up across rows and columns. Panels are lettered (a), (b), … in reading order; set the style in Figure › Panel labels, or give one panel its own label.</li>
<li><kbd>Esc</kbd> goes one level up: layer → panel → figure.</li>
<li>Export can save just the active panel.</li>
</ul>`],
  ["On the figure", `
<h2>Working on the figure</h2>
<ul>
<li><b>Click a point</b> to select its series; click text, a line, a metric label or a shape to select it; click empty space for the figure.</li>
<li><b>Drag</b> text, reference lines, metric labels, the legend and shapes. Positions snap to the centre, the edges and other shapes — hold <kbd>Alt</kbd> to place freely.</li>
<li>A selected shape has handles: drag a square to resize (<kbd>Ctrl</kbd> on a corner keeps proportions), the round grip to rotate (<kbd>Ctrl</kbd> snaps to 15°).</li>
<li>Arrow keys nudge the selected shape or text (<kbd>Shift</kbd> for bigger steps); <kbd>]</kbd> / <kbd>[</kbd> bring forward / send back.</li>
<li>Double-click a legend entry to hide or show that series.</li>
<li>Hover near a point to read its values. Right-click for quick additions at that spot.</li>
</ul>
<h3>Navigating</h3>
<p>The tool strip under the figure switches between <b>select</b> (<kbd>V</kbd>), <b>pan</b> (<kbd>H</kbd>) and <b>zoom to a rectangle</b> (<kbd>Z</kbd>), steps back and forward through views, and resets the view (<kbd>0</kbd>). <kbd>Ctrl</kbd> + wheel zooms around the cursor.</p>`],
  ["Curve fit", `
<h2>Curve fits</h2>
<p>Fit <b>any function</b> to your data.</p>
<ol>
<li><b>Add → Add curve fit</b>, then pick the <b>X</b> and <b>Y</b> columns in the inspector.</li>
<li>Type a model in <b>x</b> with free parameters (any names), e.g. <code>a * exp(-b * x) + c</code>. The chips and function buttons insert text for you.</li>
<li>Other columns can appear in the model as fixed data: <code>a * x + b - offset</code> fits <code>a</code> and <code>b</code> using the <code>offset</code> column.</li>
<li>The <b>Result</b> updates as you edit: each parameter ± 1σ, <b>R²</b>, and the fitted equation. Initial guesses help tricky fits converge.</li>
<li><b>Show curve</b> draws it on the figure, with the equation in the legend if you like.</li>
</ol>
<ul>
<li><code>a * x + b</code> — line</li>
<li><code>a * x**2 + b * x + c</code> — parabola</li>
<li><code>a * sin(b * x + c)</code> — sinusoid (give guesses near the period)</li>
<li><code>a / (1 + exp(-b * (x - c)))</code> — logistic</li>
</ul>
<p>Fitting uses the Levenberg–Marquardt method with the uncertainty scaled by the residual variance — the same approach as SciPy's <code>curve_fit</code>.</p>`],
  ["Compare series", `
<h2>Comparisons</h2>
<p>Measure how closely two numeric columns agree (any files, same row count). Rows with an empty value in either column are skipped.</p>
<table>
<tr><th>Metric</th><th>Meaning</th></tr>
<tr><td>RMSD</td><td>Root-mean-square deviation — typical error size, in data units</td></tr>
<tr><td>MAE</td><td>Mean absolute error — average size of the differences</td></tr>
<tr><td>MSE</td><td>Mean squared error — penalises large errors more</td></tr>
</table>
<p>Add one with <b>Add → Add comparison</b>. The inspector shows all three; switch on <b>On figure</b> to stamp a metric on the chart, open its label section to format it — or drag the label on the figure.</p>`],
  ["Export & projects", `
<h2>Export</h2>
<ul>
<li><b>PNG</b> — raster at the chosen resolution (default 300 dpi, stored in the file for print).</li>
<li><b>PDF</b> — vector, fonts embedded.</li>
<li><b>SVG</b> — vector, editable in Inkscape or Illustrator.</li>
</ul>
<p>The figure is saved at its size: the window's, or the fixed size set under Figure → Layout (journal presets included). <b>Transparent</b> leaves the background empty — handy for slides.</p>
<p><kbd>Ctrl+Shift+C</kbd> copies the chart to the clipboard as a 300 dpi image. <b>Data as CSV</b> (in the Export dialog) writes exactly what is drawn, after filters.</p>
<h2>Projects</h2>
<p><b>Save project</b> (<kbd>Ctrl+S</kbd>, then <kbd>Ctrl+S</kbd> again saves in place; <kbd>Ctrl+Shift+S</kbd> saves a copy) writes everything — data, series, styles, shapes, images, fits — to one self-contained <code>.plot</code> file that reopens anywhere. Projects from earlier versions open as they are.</p>
<h2>Templates</h2>
<p><b>Style templates → Save</b> (app menu) stores the axis and style settings (labels, limits, scales, fonts, legend, grid, ticks, aspect) as JSON; <b>Apply</b> sets them on the current figure.</p>
<h2>Undo / redo</h2>
<p><kbd>Ctrl+Z</kbd> / <kbd>Ctrl+Y</kbd> — 100 steps covering series, styles, labels, lines, bands, annotations, shapes, fits and comparisons. Adding a computed column changes the data itself and is not undone.</p>`],
];


export function openHelp() {
  const page = h("div", { class: "helpPage" });
  const nav = h("div", { class: "helpNav" });
  const show = (i) => {
    page.innerHTML = PAGES[i][1];
    page.scrollTop = 0;
    [...nav.children].forEach((c, k) => c.classList.toggle("selected", k === i));
  };
  PAGES.forEach(([title], i) => nav.append(h("div", { class: "item", onclick: () => show(i) }, h("span", { class: "text" }, title))));
  show(0);
  return dialog({ title: "User guide", body: h("div", { class: "help" }, nav, page), ok: null, cancel: "Close", width: 860 });
}

export function openShortcuts() {
  const rows = COMMANDS.filter((c) => c.keys).map((c) => h("tr", {}, h("td", { style: { fontFamily: "var(--font)" } }, c.title), h("td", {}, c.keys)));
  const extras = [
    ["Duplicate / delete / nudge", "Ctrl+D · Del · Arrows"],
    ["Keep proportions while resizing", "Ctrl"],
    ["Snap rotation to 15°", "Ctrl while rotating"],
    ["Place without snapping", "Alt while dragging"],
    ["Zoom around the cursor", "Ctrl + wheel"],
  ].map(([a, k]) => h("tr", {}, h("td", { style: { fontFamily: "var(--font)" } }, a), h("td", {}, k)));
  return dialog({
    title: "Keyboard shortcuts",
    ok: null,
    cancel: "Close",
    width: 520,
    body: h("div", { style: { maxHeight: "60vh", overflow: "auto" } }, h("table", { class: "grid" }, h("tbody", {}, rows, extras))),
  });
}

export async function openAbout() {
  const svg = await fetch("assets/alekhyam.svg").then((r) => r.text()).catch(() => "");
  const logo = svg ? fromHtml(svg) : h("div");
  logo.setAttribute("width", "72");
  logo.setAttribute("height", "72");
  return dialog({
    title: "About",
    ok: "OK",
    cancel: null,
    width: 420,
    body: h("div", { class: "row", style: { gap: "16px", alignItems: "flex-start" } }, logo,
      h("div", {},
        h("div", { style: { fontSize: "18px", fontWeight: 700 } }, `Alekhyam ${app.version}`),
        h("p", {}, "Publication-quality figures from your data files."),
        h("p", { class: "dim" }, "“ālekhyam” (आलेख्यम्) — a painting or picture."),
        h("p", { class: "faint" }, "MIT licence"))),
  });
}
