//! Liminal Backrooms: game logic, software renderer and procedural audio.

pub mod app;
pub mod audio;
pub mod campaign;
pub mod entity;
pub mod gfx;
pub mod level;
pub mod player;
pub mod render;
pub mod save;
pub mod scene;
pub mod story;
pub mod synth;
pub mod ui;

/// Logical frame size.
pub const WIDTH: usize = 1280;
pub const HEIGHT: usize = 720;
