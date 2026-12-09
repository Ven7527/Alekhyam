//! Alekhyam's engine: everything that is not the window.
//!
//! Data loading, the formula language, curve fitting, statistics, the `.plot`
//! project format, the editing session (with undo), and the figure renderer
//! that produces the SVG shown on screen and written to PNG / PDF / SVG.
//!
//! Identifiers follow the project-wide camelCase convention (see DESIGN.md),
//! hence the crate-level lint allowance.
#![allow(non_snake_case)]

pub mod data;
pub mod expr;
pub mod fit;
pub mod format;
pub mod stats;
pub mod color;
pub mod export;
pub mod plot;
pub mod lenient;
pub mod legacy;
pub mod model;
pub mod layers;
pub mod project;
pub mod session;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
