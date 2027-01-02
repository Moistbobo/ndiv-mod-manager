//! End-to-end journeys through the whole window, with no window: each frame is drawn in memory,
//! the mouse and keyboard are events, and what happened is read off the screen and the disk.
//! `cargo test e2e` runs them.
//!
//! Each journey runs in a process of its own, with `APPDATA` in a temporary folder, so that it
//! never reads or writes the player's saves. The game is a stand-in.
//!
//! Not covered: the real Windows window, the native file pickers, and how things look. The game
//! is covered only by `real_game`, which is skipped by default.

mod bench;
mod camera;
mod compat;
mod delete;
mod editor;
mod errors;
mod export;
mod findings;
mod folders;
mod gui;
mod import;
mod library;
mod mods;
mod multiplayer;
mod real_game;
mod settings;
mod side_panel;
mod stress;
mod telemetry;
mod tour;
mod xinba;

use gui::{journey, ntfs_journey};
