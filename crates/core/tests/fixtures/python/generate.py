"""Write .plot fixtures with the retired Python app (commit 1ee1089).

Usage (from the repository root):

    mkdir -p /tmp/pyapp && git archive 1ee1089 alekhyam | tar -x -C /tmp/pyapp
    python3 crates/core/tests/fixtures/python/generate.py /tmp/pyapp crates/core/tests/fixtures/python

It needs the Python app's dependencies (PySide6, pandas, matplotlib, scipy,
scienceplots, qtawesome) and runs without a display.

Every scenario is built through the app's own row factories and widgets, then
saved with the app's own _projectDict(), so the files are exactly what a user
of the Python version would have on disk. A matplotlib PNG of each figure is
saved beside it as the visual reference for later golden-image checks.
"""
import json
import os
import sys

os.environ["QT_QPA_PLATFORM"] = "offscreen"
appDir, outDir = sys.argv[1], sys.argv[2]
sys.path.insert(0, appDir)
os.makedirs(outDir, exist_ok=True)

import numpy as np
import pandas as pd
from PySide6.QtCore import Qt
from PySide6.QtWidgets import QApplication, QListWidgetItem

app = QApplication.instance() or QApplication(sys.argv[:1])
from alekhyam.mainWindow import MainWindow  # noqa: E402


def register(win, label, df):
    win.dataFrames[label] = df
    item = QListWidgetItem(label)
    item.setData(Qt.UserRole, label)
    win.filesList.addItem(item)


def series(win, label, x, y, **kw):
    e = win._newSeriesEntry(xDefault=(label, x), yDefault=(label, y), kind=kw.pop("kind", "line"))
    e.update(kw)
    win.seriesRows.append(e)
    return e


def save(win, name, ui=None):
    if ui:
        base = win._templateDict()
        base.update(ui)
        win._applyTemplateDict(base)
    win._rebuildSeriesTable()
    win._rebuildReferenceLineTable()
    win._rebuildFillTable()
    win._rebuildTextAnnotationTable()
    win._rebuildShapeTable()
    win._rebuildComparisonTable()
    win._rebuildFitTable()
    win._enableDataButtons(True)
    # Size the figure before drawing and save at its own dpi: rotated shapes
    # bake their pivot in display pixels at draw time, so a later resize or
    # dpi change would move them.
    fig = win.canvas.figure
    fig.set_size_inches(640 / fig.dpi, 480 / fig.dpi)
    win.drawPlot(_force=True)
    fig.savefig(os.path.join(outDir, name + ".png"), dpi=fig.dpi, facecolor="white")
    with open(os.path.join(outDir, name + ".plot"), "w") as fh:
        json.dump(win._projectDict(), fh)
    print("wrote", name)
    win.close()


x = np.linspace(0.0, 10.0, 41)
exp = pd.DataFrame({
    "t": x,
    "signal": 3.0 * np.exp(-0.4 * x) + 0.5,
    "noisy": 3.0 * np.exp(-0.4 * x) + 0.5 + 0.08 * np.sin(7 * x),
    "err": 0.05 + 0.02 * np.cos(x),
    "temp": 290 + 4 * x,
    "cos": np.cos(x),
})

# 1. One line series, every setting left at its default.
w = MainWindow()
register(w, "exp.csv", exp)
series(w, "exp.csv", "t", "signal")
save(w, "basicLine")

# 2. Many series kinds and styles, right axis, labels, limits, log scale.
w = MainWindow()
register(w, "exp.csv", exp)
series(w, "exp.csv", "t", "signal", color="tab:blue", linestyle="--", linewidth=1.5, legendLabel="Model $\\tau$")
series(w, "exp.csv", "t", "noisy", kind="scatter", marker="o", color="#d62728", scatterSize=30,
       errData=("exp.csv", "err"), legendLabel="Measured", zorder=7)
series(w, "exp.csv", "t", "temp", color="tab:green", useRightAxis=True, legendLabel="T (K)")
series(w, "exp.csv", "t", "noisy", smoothing=True, smoothWindow=5, color="black", alpha=0.6,
       legendLabel="Rolling mean")
series(w, "exp.csv", "t", "cos", show=False)
save(w, "styledSeries", {
    "title": "Decay at $300\\,$K", "xLabel": "Time (s)", "yLabel": "Signal (a.u.)",
    "xMin": "0", "xMax": "10", "yLog": True, "showGrid": True, "legendPos": "upper right",
    "legendFrame": False, "titleSize": 14, "axisLabelSize": 12, "xTickCount": 6,
})

# 3. Histogram, colour by column, row filter.
w = MainWindow()
rng = np.random.default_rng(7)
dist = pd.DataFrame({"value": rng.normal(5.0, 1.2, 400), "group": rng.integers(0, 3, 400),
                     "x": np.arange(400.0)})
register(w, "dist.csv", dist)
series(w, "dist.csv", "x", "value", kind="histogram", bins=25, color="tab:purple", alpha=0.7)
series(w, "dist.csv", "x", "value", kind="scatter", marker="s", colorByCol=("dist.csv", "group"),
       filterExpr="value > 5", useRightAxis=True)
save(w, "histogramAndColour", {"reverseX": True, "legendPos": "lower left"})

# 4. Reference lines, bands, text in both coordinate systems, dragged legend.
w = MainWindow()
register(w, "exp.csv", exp)
series(w, "exp.csv", "t", "signal")
r1 = w._newReferenceLineEntry("horizontal"); r1.update(position=1.0, color="gray", zorder=2)
r2 = w._newReferenceLineEntry("vertical"); r2.update(position=4.5, linestyle=":", linewidth=2.0)
w.referenceLineRows += [r1, r2]
f1 = w._newFillEntry("vertical"); f1.update(start=2.0, end=3.5, color="#ffcc00", legendLabel="Window")
f2 = w._newFillEntry("horizontal"); f2.update(start=0.5, end=0.8, alpha=0.1)
w.fillRows += [f1, f2]
a1 = w._newTextAnnotationEntry(); a1.update(text="Peak $\\alpha^2$", x=0.2, y=0.85, fontSize=14,
                                            fontWeight="bold", color="#1f77b4", ha="left")
a2 = w._newTextAnnotationEntry(); a2.update(text="t = 6 s", coordType="data", x=6.0, y=1.2, rotation=30)
w.textAnnotationRows += [a1, a2]
w._legendLoc = (0.62, 0.55)
save(w, "annotations", {"equalAspect": False, "boxAspect": True, "boxAspectW": 5.0, "boxAspectH": 3.0})

# 5. Shapes of every kind, rotated, locked, restacked, and an embedded image.
w = MainWindow()
register(w, "exp.csv", exp)
series(w, "exp.csv", "t", "signal")
for i, kind in enumerate(["rect", "ellipse", "triangle", "pentagon", "hexagon", "star"]):
    s = w._newShapeEntry(kind)
    s.update(x=0.05 + 0.15 * i, y=0.1 + 0.1 * (i % 2), w=0.12, h=0.12, angle=15.0 * i,
             fill="#9ecae1" if i % 2 else None, locked=(i == 1), zorder=2 + i)
    w.shapeRows.append(s)
img = np.zeros((16, 24, 4), dtype=np.float32)
img[..., 0] = np.linspace(0, 1, 24)[None, :]
img[..., 2] = np.linspace(1, 0, 16)[:, None]
img[..., 3] = 1.0
im = w._newShapeEntry("image")
im.update(x=0.6, y=0.55, w=0.3, h=0.2, imageId=im["id"], path="/tmp/gradient.png", alpha=0.8)
w._imageCache[im["id"]] = img
w.shapeRows.append(im)
save(w, "shapesAndImage")

# 6. Curve fit and series comparison with metric labels.
w = MainWindow()
register(w, "exp.csv", exp)
series(w, "exp.csv", "t", "noisy", kind="scatter", marker="o")
series(w, "exp.csv", "t", "signal")
fit = w._newFitEntry()
fit.update(xData=("exp.csv", "t"), yData=("exp.csv", "noisy"), model="a*exp(-b*x)+c", p0="3, 0.5, 0.5",
           color="tab:red")
w.fitRows.append(fit)
cmp = w._newComparisonEntry()
cmp.update(refData=("exp.csv", "signal"), cmpData=("exp.csv", "noisy"))
cmp["metrics"]["RMSD"]["add"] = True
cmp["metrics"]["MAE"]["add"] = True
cmp["metrics"]["MAE"]["settings"].update(decimals=2, unit=" a.u.", color="#d62728")
w.comparisonRows.append(cmp)
save(w, "fitAndCompare")

# 7. Datetime x axis.
w = MainWindow()
days = pd.DataFrame({"when": pd.date_range("2025-03-01", periods=30, freq="D"),
                     "load": 50 + 10 * np.sin(np.arange(30) / 3.0)})
register(w, "daily.csv", days)
series(w, "daily.csv", "when", "load", marker="o")
save(w, "datetimeAxis", {"xLabel": "Date", "yLabel": "Load (%)"})

# 8. Two files, one series each, plus missing values in the data.
w = MainWindow()
register(w, "exp.csv", exp)
gaps = pd.DataFrame({"step": np.arange(12.0), "value": [1, 2, np.nan, 4, 5, np.inf, 7, 8, np.nan, 10, 11, 12]})
register(w, "gaps.csv", gaps)
series(w, "exp.csv", "t", "signal", legendLabel="exp")
series(w, "gaps.csv", "step", "value", marker="x", legendLabel="gappy")
save(w, "twoFilesWithGaps", {"showLegend": True, "legendPos": "center right", "fontFamily": "DejaVu Sans"})

app.quit()
