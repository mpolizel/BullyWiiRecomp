//! The FaceShip launcher: settings, input remapping and game-file selection for the
//! recompiled game. Everything it shows and plays (fonts, artwork, interface pieces, sound
//! effects, music) is read from the player's own game files; it has nothing of its own, so it
//! asks for the game folder with system dialogs first and only opens once it can draw itself
//! from the game.
#![deny(unsafe_op_in_unsafe_fn)]

pub mod app;
pub mod audio;
pub mod capture;
pub mod extract;
pub mod framelog;
pub mod gamebanana;
pub mod hdpack;
pub mod icns;
pub mod mods_page;
pub mod mod_install;
#[cfg(test)]
mod click_tests;
pub use sb4_formats as formats;
pub mod pages;
mod pads;
pub mod saves;
pub mod state;
pub mod trash;
pub mod ui;
pub mod updates;
pub mod vr;
pub mod wiisave;
// The game's files and the look drawn from them live in `sb4-look`, which the game's own
// settings menu draws with too; so do the monitors its Display page lists.
pub use sb4_look::{assets, gamefiles, jukebox, monitors, util};
