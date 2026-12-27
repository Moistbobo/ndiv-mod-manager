//! End-to-end journeys through the whole window, with no window: each frame is drawn in memory,
//! the mouse and keyboard are events, and what happened is read off the screen and the disk.
//! `cargo test e2e` runs them.
//!
//! Each journey runs in a process of its own, with `APPDATA` in a temporary folder, so that it
//! never reads or writes the player's saves. The game is a stand-in.
//!
//! Not covered: the real Windows window, the native file pickers, how things look, and the game.

mod editor;
mod gui;
mod library;
mod mods;
mod multiplayer;

use gui::journey;
