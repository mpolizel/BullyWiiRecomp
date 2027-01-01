//! What a game gives the engine: its recompiled code, a few addresses, and what it wants done
//! at the moments the engine comes by. Everything but the first four has a default that does
//! nothing, so that a new game starts with those and adds the rest as it needs it.

use crate::pad::PadLibrary;
use sb4_hw::GuestOs;
pub use sb4_look::settings::Offers;
use sb4_runtime::{GuestFn, Mem};
use sb4_settings::Settings;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

/// A game's recompiled code, as the generated `sb4-code` crate has it.
#[derive(Clone, Copy)]
pub struct Code {
    /// The six letters of the disc it was made from.
    pub game_id: &'static str,
    pub entry_point: u32,
    pub functions: &'static [(u32, GuestFn)],
    pub code: &'static [(u32, u32, u32)],
    pub noreturn: &'static [u32],
    pub idle: &'static [u32],
    /// The modules' code that was recompiled with the program, where the game links it.
    pub modules: &'static [(u32, &'static [u8])],
    /// Words of the modules' data changed once they are linked: where, what they must be, what then.
    pub pokes: &'static [(u32, u32, u32)],
    /// Where patches skip an opening warning (game.cfg's `intro`).
    pub intro: &'static [u32],
}

/// A command line option the game took for itself (see [`Port::option`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    /// It goes by the frames shown, so it cannot be used without a window.
    NeedsWindow,
    Anywhere,
}

pub trait Port: Sync {
    /// The window's title.
    fn title(&self) -> &str;
    fn code(&self) -> Code;
    /// The routines of the game's own operating system the engine calls into.
    fn guest_os(&self) -> GuestOs;
    /// The commit the game's program was built from, for crash reports.
    fn commit(&self) -> Option<&'static str>;

    /// A name for the version of the game with this ID ("North America"), if it is known.
    fn version_name(&self, _game_id: &str) -> Option<&'static str> {
        None
    }
    /// The console's language number for the player's choice; `None` leaves the console's own.
    /// By default as North America's discs have them: English, French and Spanish.
    fn language(&self, settings: &Settings) -> Option<u8> {
        self.offers().language.then(|| sb4_settings::Region::NorthAmerica.language(settings.play.language).console_code)
    }
    /// The settings that do something in this game only where it was made to follow them: the
    /// menu leaves the others out.
    fn offers(&self) -> Offers {
        Offers { language: true, ..Offers::NONE }
    }
    /// Where backups of the save go, in the `saves` folder given, and the save's file name (none:
    /// every save the game has, each in a folder of its name).
    fn save_backups(&self, saves: &Path) -> Option<(PathBuf, Option<String>)> {
        Some((saves.to_path_buf(), None))
    }
    /// The picture's own aspect ratio.
    fn native_aspect(&self) -> f64 {
        16.0 / 9.0
    }

    /// Offered each command line option the engine does not know: `None` if the game does not
    /// know it either.
    fn option(&self, _name: &str, _value: &mut dyn FnMut() -> Result<String, String>) -> Option<Result<Taken, String>> {
        None
    }
    /// The game's options for a usage message.
    fn usage(&self) -> &str {
        ""
    }
    /// The disc has been found and its mods applied: an error here ends the program.
    fn check_disc(&self, _disc: &Path) -> Result<(), String> {
        Ok(())
    }
    /// A development command (`SB4_CTL`) the engine does not know, given at frame `now`: what to
    /// answer, or `None` if the game does not know it either.
    fn command(&self, _word: &str, _args: &[&str], _now: u64) -> Option<Result<String, String>> {
        None
    }
    /// The game's commands, for the message about one nobody knows.
    fn commands(&self) -> &str {
        ""
    }

    /// The settings have been read; `shown` will count the frames shown.
    fn start(&self, _settings: &Settings, _shown: &Arc<AtomicU64>) {}
    /// The game will be played in a window, from these files.
    fn play_starts(&self, _files: &Path, _settings: &Settings) {}
    /// The window is about to be made.
    fn window_starts(&self, _settings: &Settings) {}
    /// Where the game's controller library keeps things (`crate::pad`): with it and the hooks of
    /// `pad_hooks!`, the game has its Wii Remotes, played with every kind of controller.
    fn pads(&self) -> Option<&'static PadLibrary> {
        None
    }
    /// Whether the game can be told of a remote now (its connect callback is set already).
    fn pads_ready(&self, _mem: &Mem) -> bool {
        true
    }
    /// Whether leaning a gamepad that feels it tilts the remote in the records the game reads,
    /// as a real one's would. A game that steers by it in ways of its own says no.
    fn pads_tilt(&self) -> bool {
        true
    }
    /// The first player's remote is about to be read, which games do once a frame.
    fn before_pad_read(&self) {}
    /// The remote on `chan` was read by the game.
    fn pad_read(&self, _chan: u32, _remote: &sb4_input::Remote) {}
    /// A window shows the game: pictures and texts that follow the controller in use, for one.
    /// By default the button pictures of the game's picture font and button layouts, where it
    /// has the files the Galaxy games keep them in (see `sb4_render::prompts`); nothing where
    /// it has none.
    fn dress(&self, files: &Path, hd_pack: Option<&Path>) {
        sb4_hw::set_texture_replacements(Some(sb4_render::prompts::PromptTextures::start(files.to_path_buf(), hd_pack.map(Path::to_path_buf))));
    }
    /// The picture's shape is known, and the game's code has not run yet.
    fn configure(&self, _mem: &Mem, _aspect: f64, _hud_at_edges: bool) {}
    /// Whether the game loads code of its own as it runs (modules, REL files) and calls it: that
    /// code is not recompiled, so the engine's interpreter runs it from memory, where the game
    /// put and relocated it. New Super Mario Bros. Wii keeps most of its code in four modules.
    fn loads_modules(&self) -> bool {
        false
    }
    /// Whether the game widens what it draws to the picture's aspect ratio (its cameras, HUD
    /// and full-screen 2D): one that does not is shown at [`Port::native_aspect`], whatever
    /// the settings say, with bars at the sides of a wider window.
    fn widens(&self) -> bool {
        false
    }
    /// Whether the game follows a new aspect ratio while it runs ([`Port::reshape`]): the
    /// settings menu's aspect ratio then changes at once.
    fn reshapes(&self) -> bool {
        false
    }
    /// The picture has a new aspect ratio while the game runs (only where [`Port::reshapes`]).
    fn reshape(&self, _mem: &Mem, _aspect: f64) {}
    /// The player changed settings while the game runs.
    fn settings_changed(&self, _before: &Settings, _after: &Settings) {}
    /// The program is about to end.
    fn stop(&self) {}
}
