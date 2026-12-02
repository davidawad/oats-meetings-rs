//! GPUI front end (viewer) over the control engine. See `host` for how GUI mode hosts the engine.

pub mod capture;
pub mod combo;
pub mod cursor;
pub mod drive;
pub mod host;
pub mod icon;
mod icon_render;
pub mod kit;
pub mod meters;
pub mod model;
pub mod settings;
pub mod shortcuts;
pub mod state;
pub mod theme;
pub mod tray;
pub mod view;
pub mod views;

#[cfg(test)]
mod shots;
#[cfg(test)]
mod testutil;

pub use host::{run, run_env};
