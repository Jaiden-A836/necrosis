//! Necrosis: game logic, renderer and procedural audio.

pub mod app;
pub mod audio;
pub mod body;
pub mod campaign;
pub mod combat;
pub mod enemy;
pub mod game;
pub mod gfx;
pub mod gore;
pub mod gpu;
pub mod graft;
pub mod inventory;
pub mod level;
pub mod mesh;
pub mod player;
pub mod ragdoll;
pub mod save;
pub mod scene;
pub mod story;
pub mod street;
pub mod synth;
pub mod texture;
pub mod ui;

/// Logical frame size.
pub const WIDTH: usize = 1280;
pub const HEIGHT: usize = 720;
