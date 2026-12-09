//! Figure rendering: specs in, SVG out (plus the layout the window needs for
//! hit-testing and drag-to-edit).

pub mod figure;
pub mod hover;
pub mod legend;
pub mod svg;
pub mod text;
pub mod ticks;

pub use figure::{render, renderCached, RenderCache, FigureLayout, FigureSpec, GridSpec, PanelLayout, PanelPlace, PanelSpec, RenderOptions, Rendered};
pub use text::FontBook;
