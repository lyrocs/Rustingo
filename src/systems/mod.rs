//! Systems Module
//!
//! ECS systems for the learning app.

pub mod input;
pub mod render;
pub mod autosave;

pub use input::input_system;
pub use render::render_system;
pub use autosave::{autosave_system, AutoSaveState};
