# Projects from the Python app

These `.plot` files were saved by the retired PySide6 version of Alekhyam
(commit `1ee1089`), driven by `generate.py` through the app's own code, so
they are what users of that version have on disk. `tests/pythonProjects.rs`
checks that each one opens with no rows skipped, draws what it held, and
survives a save and reopen.

| Fixture | Covers |
| --- | --- |
| `basicLine` | One line series, every setting at its default |
| `styledSeries` | Line, scatter with error bars, rolling mean, right axis, a hidden series; title with math, log y, limits, grid |
| `histogramAndColour` | Histogram, colour by column, row filter, reversed x |
| `annotations` | Horizontal and vertical reference lines and bands, text in axes and data coordinates, a dragged legend, box aspect |
| `shapesAndImage` | Every shape kind, rotated, filled, locked and restacked, plus an embedded PNG image |
| `fitAndCompare` | A curve fit with overlay and a comparison with two metric labels |
| `datetimeAxis` | A date column on x |
| `twoFilesWithGaps` | Series from two files, NaN and inf in the data |

Each `.png` is the Python app's own matplotlib render of the fixture, kept as
a visual reference. Shapes rotated by large angles sit slightly off in these
images: the Python app fixed the rotation pivot in screen pixels before its
layout pass moved the axes. The stored coordinates are correct, and the Rust
renderer follows them.
