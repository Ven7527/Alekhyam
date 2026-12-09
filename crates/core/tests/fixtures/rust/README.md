# Projects from the first Rust version

Saved by the Rust engine before the v2 document model (format 1, written by
`Session::saveProject`), starting from the Python fixtures and adding what
only that version could write:

| Fixture | Covers |
| --- | --- |
| `restacked` | A rotated, filled rounded rectangle moved behind the series, a band moved in front, automatic legend placement, a fixed 6 × 4 in figure size |
| `analysis` | A fit curve moved in front of everything, all three comparison metrics on the figure, rotated text in data coordinates, grid |
| `twinDates` | A date axis with a computed column plotted on the right-hand axis |

`../golden/` holds a PNG of every Python and Rust fixture rendered by that
engine at 640 × 480 px and 100 dpi; `tests/golden.rs` checks that later
versions still draw them the same.
