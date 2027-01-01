//! The launcher's settings screen, which the game's own settings menu (F2) is too: the big menu
//! of pages down the left, the page that is open in its window on the right, and the pages
//! themselves (Display, Graphics, Audio, Controls; the VR page is [`crate::page::vr_page`]),
//! with the prompt that takes a key or button for a binding. The launcher draws it over its
//! sky and the game over its own picture, with the same code, so both look and behave alike.
//!
//! What differs between the two programs comes in through [`Host`]: the monitors and sound
//! devices there are, the gamepad, and, in the game, the settings it started with (for the
//! options that only change at the next start).

use crate::gamefiles::Check;
use crate::monitors::Monitor;
use crate::page::{self, Popup, VrPage, key_step};
use crate::ui::theme::{CutKind, Face, Pic};
use crate::ui::widgets::{self, BindState, Kind, MENU_TEXT, MenuItem, ROW, Rows, SMALL, TEXT};
use crate::ui::{Cx, NavInput, Sfx, color, fade};
use egui::{self, Align2, Color32, Id, Rect, Ui, pos2, vec2};
use crate::prompts::Wii;
use sb4_settings::{
    Action, ANISOTROPY_LEVELS, AspectRatio, ColorDepth, CoStar, DisplaySettings, FramerateCap, GamepadBind, HDR_BLACK_LEVEL, HDR_GLOW,
    HDR_HIGHLIGHTS, HDR_MIDPOINT, HDR_PAPER_WHITE, HDR_PEAK, HDR_SATURATION, HdrSignal, HudPlacement, InputBind, InputSettings, InternalResolution, MSAA_LEVELS,
    NATIVE_ASPECT, PadKind, Pairing, PerformanceOverlay, PointerSource, Preset, PromptStyle, Reflex, Settings, Slot,
    TextureFilter, UpscaleQuality, Upscaler, Vsync, WindowMode, FrameGeneration, Speakers,
};

/// The game follows a new aspect ratio while it runs (the window says so as it opens): the
/// menu then has no note that it waits for the next start.
pub static ASPECT_FOLLOWS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The game keeps its own aspect ratio whatever the settings say (it does not widen what it
/// draws yet): the menu says so under the aspect ratio.
pub static ASPECT_FIXED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The game draws at its own aspect ratio, and the engine can widen it (`engine_widening`).
pub static ENGINE_WIDENS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The game can start past its opening warnings (its game.cfg has `intro` lines): the Game page
/// offers the choice.
pub static INTRO_SKIPPABLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The settings that do something only in a game made to follow them. The pages leave out those
/// the game does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offers {
    /// The disc has more than one language, and the game takes the console's.
    pub language: bool,
    pub text_speed: bool,
    pub discord: bool,
    /// The game's music and its effects have a volume each.
    pub sound_classes: bool,
    /// The game has this launcher, with its music.
    pub launcher: bool,
}

impl Offers {
    pub const NONE: Self = Self { language: false, text_speed: false, discord: false, sound_classes: false, launcher: false };
    /// Super Mario Galaxy 2's, whose launcher this was.
    pub const ALL: Self = Self { language: true, text_speed: true, discord: true, sound_classes: true, launcher: true };
}

static OFFERS: std::sync::RwLock<Offers> = std::sync::RwLock::new(Offers::ALL);

/// Says what the game that runs offers.
pub fn set_offers(offers: Offers) {
    *OFFERS.write().unwrap_or_else(|e| e.into_inner()) = offers;
}

/// What the game that runs offers (Galaxy 2's until [`set_offers`]).
pub fn offers() -> Offers {
    *OFFERS.read().unwrap_or_else(|e| e.into_inner())
}

/// Height of the launcher window's title strip at scale 1. The game's settings menu leaves
/// the same room at the top, so its pages are laid out as the launcher's are.
pub const TITLE_STRIP: f32 = 38.0;
/// Height of the player's ship in the title strip, as a share of the strip's.
pub const SHIP_SHARE: f32 = 0.66;

/// The pages of the settings screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    Display,
    Graphics,
    Audio,
    Controls,
    /// How the game is played on a PC: see `play_page`.
    Game,
    Vr,
}

impl Tab {
    pub const ALL: [Tab; 6] = [Tab::Display, Tab::Graphics, Tab::Audio, Tab::Controls, Tab::Game, Tab::Vr];

    /// The pages this computer offers: all of them, but on macOS (which has no VR) not the VR
    /// page. A program that lists the pages for the player lists these.
    pub const OFFERED: &'static [Tab] = if cfg!(target_os = "macos") {
        &[Tab::Display, Tab::Graphics, Tab::Audio, Tab::Controls, Tab::Game]
    } else {
        &Tab::ALL
    };

    pub fn label(self) -> &'static str {
        match self {
            Tab::Display => "Display",
            Tab::Graphics => "Graphics",
            Tab::Audio => "Audio",
            Tab::Controls => "Controls",
            Tab::Game => "Game",
            Tab::Vr => "VR",
        }
    }

    /// Looks a page up by the name used on the command line.
    pub fn from_name(name: &str) -> Option<Tab> {
        Some(match name.to_ascii_lowercase().as_str() {
            "display" => Tab::Display,
            "graphics" => Tab::Graphics,
            "audio" => Tab::Audio,
            "controls" | "input" => Tab::Controls,
            // ("game" is the launcher's Game Files screen on its command line.)
            "play" | "game" => Tab::Game,
            "vr" => Tab::Vr,
            _ => return None,
        })
    }
}

/// Which side of a screen the arrow keys and the gamepad move through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// The big menu on the left.
    Menu,
    /// The rows of the panel on the right.
    Panel,
}

/// Where things go on every screen.
pub struct Layout {
    pub logo: Rect,
    /// The line under the logo the menu starts below.
    pub brand: Rect,
    /// The big menu's column.
    pub menu: Rect,
    pub panel: Rect,
    pub footer: Rect,
}

/// Lays a screen out in `area` (the window below its title strip).
pub fn layout(area: Rect, s: f32, logo_aspect: Option<f32>) -> Layout {
    let margin = 34.0 * s;
    let footer = Rect::from_min_max(
        pos2(area.left() + margin, area.bottom() - 46.0 * s),
        pos2(area.right() - margin, area.bottom() - 8.0 * s),
    );
    let menu_width = (area.width() * 0.3).clamp(290.0 * s, 430.0 * s);
    let aspect = logo_aspect.unwrap_or(2.2).max(0.5);
    let logo_height = (area.height() * 0.21).clamp(84.0 * s, 170.0 * s);
    let logo_width = (logo_height * aspect).min(menu_width + 40.0 * s);
    let logo = Rect::from_min_size(
        pos2(area.left() + margin, area.top() + 10.0 * s),
        vec2(logo_width, logo_width / aspect),
    );
    let brand = Rect::from_min_size(
        pos2(area.left() + margin, logo.bottom() + 2.0 * s),
        vec2(menu_width + 40.0 * s, 0.0),
    );
    let menu_left = area.left() + margin + 46.0 * s;
    let menu = Rect::from_min_max(
        pos2(menu_left, brand.bottom() + 30.0 * s),
        pos2(menu_left + menu_width, footer.top() - 10.0 * s),
    );
    let panel = Rect::from_min_max(
        pos2(menu.right() + 56.0 * s, area.top() + 22.0 * s),
        pos2(area.right() - margin, footer.top() - 8.0 * s),
    );
    Layout {
        logo,
        brand,
        menu,
        panel,
        footer,
    }
}

/// The game's logo at the top left of a screen; where it could not be read, `name` in the
/// logo's gold.
pub fn header(painter: &egui::Painter, cx: &Cx, l: &Layout, name: &str) {
    if !cx.theme.paint_logo(painter, l.logo, cx.motion()) {
        // (As big as the logo's place is tall, and no wider than it: a long name is smaller.)
        let mut size = l.logo.height() * 0.6;
        let wide = cx.theme.measure(Face::Title, name, size);
        if wide > l.logo.width() {
            size *= l.logo.width() / wide;
        }
        cx.theme.text_ink(painter, Face::Title, l.logo.left_center(), Align2::LEFT_CENTER, name, size, cx.gold_ink());
    }
}

/// A dark fade behind the menu column, so its white lettering reads over whatever is behind.
pub fn column_shade(painter: &egui::Painter, cx: &Cx, screen: Rect) {
    let column = Rect::from_min_max(
        screen.min,
        pos2(screen.left() + screen.width() * 0.46, screen.bottom()),
    );
    cx.theme.fill_h(
        painter,
        column,
        fade(color::SHADE(), 0.62),
        egui::Color32::TRANSPARENT,
    );
}

/// What the A and B buttons do on a screen with a menu and a panel, for
/// [`page::button_hints`].
pub fn hints(focus: Focus) -> &'static [(char, &'static str)] {
    match focus {
        Focus::Panel => &[('0', "Change"), ('1', "Menu")],
        Focus::Menu => &[('0', "Select"), ('1', "Back")],
    }
}

// ---------------------------------------------------------------------------------------------
// What the program showing the pages tells them
// ---------------------------------------------------------------------------------------------

/// The gamepad, as the Controls page shows it.
pub trait Pad {
    /// Name of the gamepad in use, if one is connected.
    fn name(&self) -> Option<String>;
    /// What kind of gamepad it is, which decides what its buttons are called.
    fn kind(&self) -> PadKind {
        PadKind::default()
    }
    /// Position of the left (`true`) or right stick, each axis in -1.0..1.0, up positive.
    fn stick(&self, left: bool) -> (f32, f32);
    /// True while the input of `bind` is held past `threshold`.
    fn is_held(&self, bind: GamepadBind, threshold: f32) -> bool;
    /// What the real Wii Remotes are doing, where the program showing the page reads them (the
    /// game, once the setting is on); `None` where it does not (the launcher).
    fn wii_remotes(&self) -> Option<WiiRemotes> {
        None
    }
    /// How the pairing of a Wii Remote goes, where the program showing the page can pair one.
    fn pairing(&self) -> Option<Pairing> {
        None
    }
    /// Starts pairing one, forgetting the remotes paired before (`renew`), or stops.
    fn pair(&self, _start: bool, _renew: bool) {}
}

/// What the real Wii Remotes are doing, as the Controls page says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WiiRemotes {
    /// They cannot be read, and why.
    Unreadable(String),
    /// Each player's remote, where there is one.
    Read([Option<WiiRemote>; 4]),
}

/// One real Wii Remote that is being read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WiiRemote {
    /// Its battery, 0 (empty) to 4 (full).
    pub battery: u8,
    /// A Nunchuk is plugged into it.
    pub nunchuk: bool,
    /// A MotionPlus is in it or plugged into it.
    pub motion_plus: bool,
    /// Its MotionPlus has learnt where it rests, and points.
    pub turns_point: bool,
}

/// No gamepad at all.
pub struct NoPad;

impl Pad for NoPad {
    fn name(&self) -> Option<String> {
        None
    }

    fn stick(&self, _left: bool) -> (f32, f32) {
        (0.0, 0.0)
    }

    fn is_held(&self, _bind: GamepadBind, _threshold: f32) -> bool {
        false
    }
}

/// The gamepad's presses, as a binding prompt takes them.
pub trait PadPresses {
    /// Forgets any press that happened before a prompt opened.
    fn clear_pressed(&mut self);
    /// Takes the most recent button press or stick push, if there was one since the last call.
    fn take_pressed(&mut self) -> Option<GamepadBind>;
}

/// What the pages need to know from the program showing them.
pub struct Host<'a> {
    pub monitors: &'a [Monitor],
    /// The sound output devices, by name.
    pub audio_devices: &'a [String],
    /// The sound output: whether it is open, and what to say about it.
    pub audio_status: (bool, &'a str),
    /// The HD texture pack has been built.
    pub hd_pack: bool,
    /// The player's own texture pack and the texture dump.
    pub textures: Textures<'a>,
    /// The world whose sky the Display page's preview shows.
    pub world: usize,
    pub pad: &'a dyn Pad,
    /// Keys and mouse buttons held this frame.
    pub held: &'a [InputBind],
    /// In the game: the settings it started with. An option that only changes at the next
    /// start says so under itself while it differs from them. `None` in the launcher, where
    /// every option is for the next start anyway.
    pub running: Option<&'a Settings>,
    /// In the game: its picture is being shown in HDR, so the HDR calibration's test patches
    /// can be. Never in the launcher, whose own window is not HDR: it has the game show them.
    pub hdr_active: bool,
    /// In the game: what the system says of the screen its window is on, kept up by the window, so
    /// that drawing the pages never has to ask. `None` in the launcher, which asks about the
    /// screen the settings choose.
    pub screen: Option<Option<crate::hdr::Screen>>,
    /// The graphics cards the game can draw with, by name.
    pub gpus: &'a [String],
    /// What of the graphics card makers' kits can be offered.
    pub kits: Kits,
    /// The version of the game the files are of: it decides the languages the game is offered in.
    pub region: sb4_settings::Region,
    /// The game can be played with the Wii Remote held sideways, as a wheel: the Controls page
    /// offers it.
    pub wheel: bool,
}

/// What of the graphics card makers' kits the game can use: in the game, what its graphics
/// card and driver have and what was fetched when the game was built; in the launcher, what
/// may be there once the game runs. An option whose kit is not there is not shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kits {
    /// NVIDIA Reflex Low Latency, or the game's own low latency in its place.
    pub reflex: bool,
    /// Low latency is not NVIDIA's Reflex, so it has no boost: the game's own pacing on a Mac
    /// (which needs present wait), AMD's Anti-Lag on Linux with another maker's card.
    pub own_low_latency: bool,
    /// AMD FSR 3.1 can be offered: always where the game runs its own passes of it, and where
    /// AMD's program was fetched it is that program.
    pub fsr: bool,
    /// AMD's own FSR program was fetched (Windows), and runs in place of the game's passes.
    pub fsr_kit: bool,
    /// Intel XeSS's kit was fetched.
    pub xess: bool,
    /// NVIDIA DLSS's kit (NVIDIA Streamline) was fetched, and there is an NVIDIA card to run it.
    pub dlss: bool,
    /// Apple's MetalFX can be offered: a Mac, where MoltenVK hands over its Metal objects.
    pub metalfx: bool,
    /// AMD FSR 3 frame generation's program came with its kit.
    pub fsr_frame_generation: bool,
    /// NVIDIA DLSS frame generation's came with its kit, and there is an NVIDIA card to run it.
    pub dlss_frame_generation: bool,
    /// The graphics card traces rays (Vulkan's ray queries): path tracing can be offered.
    pub ray_tracing: bool,
}

/// Under the Upscaler row while DLSS is chosen and can run: what NVIDIA Streamline does that
/// the game cannot turn off (see PLAN.md, "Upscalers").
#[cfg(not(target_os = "linux"))]
pub const DLSS_UPDATER_NOTE: &str = "While DLSS is on, NVIDIA's driver updater runs at each start and contacts NVIDIA.";
/// (Linux: see `sb4_hd::choices::DLSS_NOTICE`.)
#[cfg(target_os = "linux")]
pub const DLSS_UPDATER_NOTE: &str = "While DLSS is on, NVIDIA's driver updater runs at each start; it contacts NVIDIA where the system's NGX configuration allows it.";

/// Under the Upscaler row while FSR is chosen and AMD's program is not what runs: the game's own
/// passes of AMD's upscaler (its source is under the MIT licence), which need nothing fetched.
pub const FSR_OWN_NOTE: &str = "FSR here is the game's own version of AMD's upscaler (AMD's source, MIT licence): nothing to download. AMD's own program, where it is fetched, is used instead.";
/// The same where AMD's program does not exist (it is a Windows one): there is nothing to fetch.
pub const FSR_OWN_NOTE_HERE: &str = "FSR here is the game's own version of AMD's upscaler (AMD's source, MIT licence): nothing to download.";
/// The same on a Mac, where MetalFX does its work in a fraction of the time (FSR's pass that
/// builds the picture from its history, 14 ms a picture at 3024x1896 on an M5 Pro; MetalFX's
/// upscaler, 2.2 ms).
pub const FSR_OWN_NOTE_MAC: &str = "FSR here is the game's own version of AMD's upscaler (AMD's source, MIT licence): nothing to download. On a Mac, Apple MetalFX is much faster.";

/// Under the Upscaler row while FSR is chosen and the graphics card cannot run the game's own passes
/// of it (and AMD's program is not what runs): only the game's own menu can know that of the card.
pub const FSR_CARD_NOTE: &str = "This graphics card cannot run the game's own FSR (it cannot write 16-bit images from compute shaders): drawn without it.";

/// Under the Upscaler row for an upscaler that is chosen and not offered: why it is not at work.
pub fn upscaler_missing_note(upscaler: Upscaler) -> &'static str {
    match upscaler {
        Upscaler::Fsr => FSR_CARD_NOTE,
        Upscaler::MetalFx if cfg!(target_os = "macos") => "MetalFX needs a MoltenVK that hands over its Metal objects (VK_EXT_metal_objects): drawn without it.",
        Upscaler::MetalFx => "MetalFX is Apple's, part of macOS: here the game is drawn without it.",
        Upscaler::Dlss if cfg!(all(target_os = "linux", target_arch = "x86_64")) => {
            "Needs NVIDIA's kit (`sb4 build --dlss` fetches it) and an NVIDIA RTX card: drawn without it."
        }
        Upscaler::Xess if cfg!(all(target_os = "linux", target_arch = "x86_64")) => "XeSS's kit is a Windows program: here the game is drawn without it.",
        _ if !cfg!(windows) => "XeSS's and DLSS's kits are Windows programs: here the game is drawn without them.",
        Upscaler::Xess => "Its kit was not fetched (`sb4 build --xess` fetches it): drawn without it.",
        _ => "Its kit was not fetched (`sb4 build --dlss` fetches it): drawn without it.",
    }
}

impl Kits {
    /// The note to show under the Upscaler row for `upscaler`'s own sake, if any: DLSS's
    /// updater, while DLSS is chosen and its kit is there to run.
    pub fn upscaler_note(&self, upscaler: Upscaler) -> Option<&'static str> {
        match upscaler {
            Upscaler::Dlss if self.offers(upscaler) => Some(DLSS_UPDATER_NOTE),
            Upscaler::Fsr if self.offers(upscaler) && !self.fsr_kit => Some(if cfg!(windows) {
                FSR_OWN_NOTE
            } else if cfg!(target_os = "macos") && self.metalfx {
                FSR_OWN_NOTE_MAC
            } else {
                FSR_OWN_NOTE_HERE
            }),
            _ => None,
        }
    }

    /// Whether `generation` can be offered (Off always can).
    pub fn offers_frame_generation(&self, generation: FrameGeneration) -> bool {
        match generation {
            FrameGeneration::Off => true,
            FrameGeneration::Fsr => self.fsr_frame_generation,
            FrameGeneration::Dlss => self.dlss_frame_generation,
        }
    }

    /// Whether `upscaler` can be offered (Off always can).
    pub fn offers(&self, upscaler: Upscaler) -> bool {
        match upscaler {
            Upscaler::Off => true,
            Upscaler::Fsr => self.fsr,
            Upscaler::Xess => self.xess,
            Upscaler::Dlss => self.dlss,
            Upscaler::MetalFx => self.metalfx,
        }
    }
}

/// The note under the Frame generation row: why it is not at work, or what it does.
pub fn frame_generation_note(graphics: &sb4_settings::GraphicsSettings, kits: &Kits) -> &'static str {
    let generation = graphics.frame_generation;
    if generation != FrameGeneration::Off && !kits.offers_frame_generation(generation) && !cfg!(windows) {
        "Frame generation's kits are Windows programs: here the game is shown without it."
    } else if generation != FrameGeneration::Off && !kits.offers_frame_generation(generation) {
        match generation {
            // (The kit is offered only where there is an NVIDIA card too.)
            FrameGeneration::Dlss => "Needs NVIDIA's kit (`sb4 build --dlss` fetches it) and an NVIDIA RTX card: shown without it.",
            _ => "Its kit was not fetched (`sb4 build --fsr` fetches it): shown without it.",
        }
    } else if generation != FrameGeneration::Off && !kits.offers(graphics.upscaler) {
        "The upscaler's kit is not there, so neither is frame generation: shown without it."
    } else if graphics.upscaler == Upscaler::Off {
        "Needs an upscaler: it makes its pictures from what the upscaler is given."
    } else if !generation.works_with(graphics.upscaler) {
        match generation {
            FrameGeneration::Dlss => "DLSS frame generation works with the DLSS upscaler: shown without it.",
            _ => "FSR frame generation works with the FSR or XeSS upscaler: shown without it.",
        }
    } else if generation == FrameGeneration::Dlss {
        "Makes a picture between each two the game draws, so the screen shows twice as many (NVIDIA RTX 40 cards and newer). Frame interpolation is off with it, and Reflex on."
    } else {
        "Makes a picture between each two the game draws, so the screen shows twice as many. Frame interpolation is off with it."
    }
}

/// How a note of the launcher's HD texture pack rows is lettered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackTone {
    Plain,
    Good,
    Warn,
    Bad,
}

/// What the launcher has to say about the HD texture pack, under the Graphics page's HD textures
/// switch: what is there, what making it takes, how a build is getting on, and the two buttons.
/// The launcher puts it in the context ([`set_pack_row`]) before the page is drawn, and takes
/// the button that was pressed ([`take_pack_press`]); the game's own settings menu has none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackRow {
    pub notes: Vec<(PackTone, String)>,
    /// A build under way: how far it has got (0 to 1), and in words.
    pub bar: Option<(f32, String)>,
    /// The main button (make, make again, go on, stop) and whether it can be pressed.
    pub main: Option<(String, bool)>,
    /// The button that takes the pack away.
    pub remove: Option<(String, bool)>,
}

/// A button of the HD texture pack rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PackPress {
    #[default]
    Main,
    Remove,
}

const PACK_ROW: &str = "hd_pack_row";
const PACK_PRESS: &str = "hd_pack_press";

/// Sets what the Graphics page shows of the HD texture pack (the launcher's), or with `None`
/// nothing.
pub fn set_pack_row(ctx: &egui::Context, row: Option<PackRow>) {
    ctx.data_mut(|d| match row {
        Some(row) => d.insert_temp(Id::new(PACK_ROW), row),
        None => {
            d.remove_temp::<PackRow>(Id::new(PACK_ROW));
        }
    });
}

/// The button of the HD texture pack rows that was pressed since this was last asked.
pub fn take_pack_press(ctx: &egui::Context) -> Option<PackPress> {
    ctx.data_mut(|d| d.remove_temp::<PackPress>(Id::new(PACK_PRESS)))
}

/// The notes and the bar of the HD texture pack rows (the launcher's Graphics page and Updates
/// screen both show them).
pub fn pack_status_rows(ui: &Ui, cx: &Cx, rows: &mut Rows, row: &PackRow) {
    let s = cx.s;
    for (tone, text) in &row.notes {
        let ink = match tone {
            PackTone::Plain => color::FAINT(),
            PackTone::Good => color::GOOD(),
            PackTone::Warn => color::WARN(),
            PackTone::Bad => color::BAD(),
        };
        rows.note(ui, cx, text, ink);
    }
    if let Some((fraction, words)) = &row.bar {
        let bar = rows.strip(16.0);
        let done = Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * fraction.clamp(0.0, 1.0), bar.bottom()));
        cx.theme.fill(ui.painter(), bar, color::FIELD());
        cx.theme.fill(ui.painter(), done, color::CHOSEN());
        cx.theme.outline(ui.painter(), bar, (1.5 * s).max(1.0), color::FIELD_EDGE());
        rows.note(ui, cx, words, color::DIM());
    }
}

/// The HD texture pack rows of the launcher's Graphics page: the notes, the bar, the buttons.
fn pack_rows(ui: &Ui, cx: &Cx, rows: &mut Rows, row: &PackRow) {
    let s = cx.s;
    pack_status_rows(ui, cx, rows, row);
    for (index, (label, button)) in [("HD pack", &row.main), ("Remove", &row.remove)].into_iter().enumerate() {
        let Some((text, enabled)) = button else { continue };
        let control = rows.labeled(ui, cx, label, *enabled);
        let pressed = *enabled && rows.keys().is_some_and(|k| k.select);
        let rect = Rect::from_min_size(control.min, vec2((control.width()).min(260.0 * s), control.height()));
        let kind = if index == 0 { Kind::Normal } else { Kind::Quiet };
        if widgets::button(ui, cx, rect, Id::new(("hd_pack_button", index)), text, kind, *enabled) || pressed {
            cx.sfx(Sfx::Select);
            let press = if index == 0 { PackPress::Main } else { PackPress::Remove };
            ui.ctx().data_mut(|d| d.insert_temp(Id::new(PACK_PRESS), press));
        }
    }
}

/// What the Graphics page says about the player's own texture pack and the texture dump.
#[derive(Clone, Copy)]
pub struct Textures<'a> {
    /// How many textures the chosen pack folder has pictures for: in the launcher, as counted
    /// (`None` while that is being done or with no folder chosen); in the game, what it
    /// started with (`None` when it started without the pack).
    pub pack_files: Option<usize>,
    /// The folder dumped textures are written to.
    pub dump_folder: &'a std::path::Path,
    /// Set by the page when the player asks to choose the pack's folder: the launcher then
    /// opens the system's folder dialog. `None` in the game, which has none to open.
    pub choose_pack: Option<&'a std::cell::Cell<bool>>,
    /// Set by the page when the player asks for the pack to be read again: the game, which
    /// shows the pack, then reads its folder anew. `None` in the launcher.
    pub reload_pack: Option<&'a std::cell::Cell<bool>>,
}

impl Textures<'_> {
    /// No pack and nothing to ask: for pages drawn without a program around them.
    pub fn none() -> Textures<'static> {
        Textures { pack_files: None, dump_folder: std::path::Path::new(""), choose_pack: None, reload_pack: None }
    }
}

impl Host<'_> {
    /// Under an option the running game cannot change: `note`, while the option differs from
    /// what the game started with.
    pub(crate) fn next_start(&self, ui: &Ui, cx: &Cx, rows: &mut Rows, differs: impl FnOnce(&Settings) -> bool, note: &str) {
        if self.running.is_some_and(differs) {
            rows.note(ui, cx, note, color::WARN());
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Bindings: the "press a key or button" prompt
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureKind {
    Keyboard,
    Gamepad,
}

/// A "press a key or button" prompt in progress.
pub struct Capture {
    pub kind: CaptureKind,
    pub action: Action,
    /// The action's main binding or its alternate.
    pub slot: Slot,
    pub started: f64,
    /// Keyboard only: every key and button has been released since the prompt opened, so the
    /// click that opened it is not taken as the binding.
    pub armed: bool,
    /// The prompt has just opened and stale gamepad presses must still be thrown away.
    pub fresh: bool,
    /// The prompt is for the fast-forward input (the Game page), not for `action`.
    pub fast_forward: bool,
}

/// Keys the port keeps for itself, which a binding prompt does not take: F2 opens the settings
/// menu in the game, F3 switches the FPS counter, F4 is Alt+F4's and F12 saves a screenshot.
pub fn reserved(bind: &InputBind) -> bool {
    use sb4_settings::Key;
    matches!(bind, InputBind::Key(Key::F2 | Key::F3 | Key::F4 | Key::F12))
}

/// Seconds a capture prompt waits before giving up.
pub const CAPTURE_SECONDS: f64 = 6.0;

/// Advances a "press a key or button" prompt. `held` is what the keyboard and mouse are
/// holding this frame. A binding taken goes into `input`; if another action had it, `toast`
/// says so.
pub fn update_capture(
    capture: &mut Option<Capture>,
    input: &mut InputSettings,
    toast: &mut Option<(String, f64)>,
    now: f64,
    held: &[InputBind],
    pads: &mut dyn PadPresses,
) {
    let Some(prompt) = capture else {
        // Presses made while no prompt is open must not be waiting when one opens.
        pads.clear_pressed();
        return;
    };
    if prompt.fresh {
        pads.clear_pressed();
        prompt.fresh = false;
    }
    if now - prompt.started > CAPTURE_SECONDS {
        *capture = None;
        return;
    }
    if prompt.fast_forward {
        return capture_fast_forward(capture, input, toast, now, held, pads);
    }
    let (action, slot) = (prompt.action, prompt.slot);
    // An input does one thing: taken for this action, it leaves the action that had it.
    let (stolen, left) = match prompt.kind {
        CaptureKind::Keyboard => {
            if !prompt.armed {
                prompt.armed = held.is_empty();
                return;
            }
            let Some(&bind) = held.iter().find(|b| !reserved(b)) else {
                if !held.is_empty() {
                    page::show_toast(toast, "F2, F3, F4 and F12 are the game's own keys: choose another", now);
                }
                return;
            };
            let stolen = input.keyboard.assign_slot(action, slot, bind);
            if input.fast_forward_key.0 == Some(bind) {
                input.fast_forward_key.0 = None;
                page::show_toast(toast, "That was the fast-forward key: fast-forward is now unbound on the keyboard", now);
            }
            let left = |other: Action| input.keyboard.shown(other).is_some();
            (stolen.first().copied(), stolen.first().is_some_and(|o| left(*o)))
        }
        CaptureKind::Gamepad => {
            let Some(bind) = pads.take_pressed() else {
                return;
            };
            let stolen = input.gamepad.assign_slot(action, slot, bind);
            if input.fast_forward_button.0 == Some(bind) {
                input.fast_forward_button.0 = None;
                page::show_toast(toast, "That was the fast-forward button: fast-forward is now unbound on the gamepad", now);
            }
            let left = |other: Action| input.gamepad.shown(other).is_some();
            (stolen.first().copied(), stolen.first().is_some_and(|o| left(*o)))
        }
    };
    *capture = None;
    if let Some(other) = stolen {
        let text = if left {
            format!("That was one of {}'s inputs: it keeps its other one", other.does())
        } else {
            format!("That was {}'s input: {} is now unbound", other.does(), other.does())
        };
        page::show_toast(toast, text, now);
    }
}

/// The prompt for the fast-forward input: it takes an input no action has (one that does
/// something in the game would do both at once), and says so of one that is taken.
fn capture_fast_forward(
    capture: &mut Option<Capture>,
    input: &mut InputSettings,
    toast: &mut Option<(String, f64)>,
    now: f64,
    held: &[InputBind],
    pads: &mut dyn PadPresses,
) {
    let Some(prompt) = capture else { return };
    let taken = |toast: &mut Option<(String, f64)>, action: Action| {
        page::show_toast(toast, format!("That is {}'s input: choose another, or free it on the Controls page", action.does()), now);
    };
    match prompt.kind {
        CaptureKind::Keyboard => {
            if !prompt.armed {
                prompt.armed = held.is_empty();
                return;
            }
            let Some(&bind) = held.iter().find(|b| !reserved(b)) else {
                if !held.is_empty() {
                    page::show_toast(toast, "F2, F3, F4 and F12 are the game's own keys: choose another", now);
                }
                return;
            };
            if let Some((action, _)) = input.keyboard.user_of(bind) {
                // Asked again once the key is let go.
                prompt.armed = false;
                return taken(toast, action);
            }
            input.fast_forward_key.0 = Some(bind);
        }
        CaptureKind::Gamepad => {
            let Some(bind) = pads.take_pressed() else { return };
            if let Some((action, _)) = input.gamepad.user_of(bind) {
                return taken(toast, action);
            }
            input.fast_forward_button.0 = Some(bind);
        }
    }
    *capture = None;
}

/// How wide a [`message_box`] is on `screen`.
fn message_width(cx: &Cx, screen: Rect) -> f32 {
    (screen.width() * 0.62).clamp(420.0 * cx.s, 820.0 * cx.s)
}

/// `lines` as a [`message_box`] on `screen` shows them: each broken into as many as it takes, or,
/// where the box would then be taller than the screen (an error with a long path in it), into
/// four at most, of which the last shows how the rest goes on and how it ends.
pub fn message_lines(cx: &Cx, screen: Rect, lines: &[String]) -> Vec<String> {
    let s = cx.s;
    // The room `widgets::centered_text` gives a line.
    let room = message_width(cx, screen) - 60.0 * s - TEXT * s * 0.6;
    let broken: Vec<Vec<String>> = lines
        .iter()
        .map(|line| if line.is_empty() { vec![String::new()] } else { cx.theme.wrap(Face::Body, line, TEXT * s, room) })
        .collect();
    // (What [`message_rect`] puts round the lines, its button included, and a little air.)
    let most = ((screen.height() - 190.0 * s) / (26.0 * s)) as usize;
    if broken.iter().map(Vec::len).sum::<usize>() <= most {
        return broken.concat();
    }
    let shorten = |(line, mut parts): (&String, Vec<String>)| {
        if parts.len() > 4 {
            parts.truncate(3);
            // (Taken from the text itself: a long word was broken where there is no space.)
            let mut shown = parts.iter().flat_map(|part| part.chars()).filter(|c| !c.is_whitespace()).count();
            let rest = line.trim_start_matches(|c: char| {
                let before = c.is_whitespace() || shown > 0;
                shown -= usize::from(shown > 0 && !c.is_whitespace());
                before
            });
            parts.push(cx.theme.fit_unknown(Face::Body, rest, TEXT * s, room));
        }
        parts
    };
    lines.iter().zip(broken).flat_map(shorten).collect()
}

/// Where a [`message_box`] of `lines` on `screen` is drawn, for the buttons put on it.
pub fn message_rect(cx: &Cx, screen: Rect, lines: &[String], ok: bool) -> Rect {
    let s = cx.s;
    let count = message_lines(cx, screen, lines).len();
    let height = 84.0 * s + 26.0 * s * count as f32 + if ok { 84.0 * s } else { 30.0 * s };
    Rect::from_center_size(screen.center(), vec2(message_width(cx, screen), height))
}

/// A centred box in the game's window frame, with a heading, some lines of text (each broken
/// where it is too long for one), and optionally an OK button. Returns true when OK was pressed.
#[track_caller]
pub fn message_box(ui: &egui::Ui, cx: &Cx, title: &str, lines: &[String], ok: bool) -> bool {
    let s = cx.s;
    let screen = ui.ctx().screen_rect();
    let rect = message_rect(cx, screen, lines, ok);
    let lines = message_lines(cx, screen, lines);
    // Taller than the screen, it would lose its title or its button off the edges.
    cx.theme.note_cut(CutKind::Overflows, title, rect.height(), screen.height());
    let line = 26.0 * s;
    // The game's own system window: all teal inside its white ring, lettered white.
    cx.theme.game_box(ui.painter(), rect, cx.panel_style());
    let drawn = cx.theme.text(
        ui.painter(),
        Face::Title,
        pos2(rect.center().x, rect.top() + 44.0 * s),
        Align2::CENTER_CENTER,
        title,
        32.0 * s,
        Color32::WHITE,
    );
    cx.theme.check_room(title, drawn, rect.shrink2(vec2(30.0 * s, 0.0)));
    for (i, text) in lines.iter().enumerate() {
        let strip = Rect::from_min_size(
            pos2(
                rect.left() + 30.0 * s,
                rect.top() + 78.0 * s + line * i as f32,
            ),
            vec2(rect.width() - 60.0 * s, line),
        );
        widgets::centered_text(ui, cx, strip, text, TEXT * s, Color32::WHITE);
    }
    if !ok {
        return false;
    }
    let button = Rect::from_center_size(
        pos2(rect.center().x, rect.bottom() - 48.0 * s),
        vec2(180.0 * s, 48.0 * s),
    );
    widgets::button(
        ui,
        cx,
        button,
        Id::new("message_ok"),
        "OK",
        Kind::Primary,
        true,
    )
}

/// A question in the same box, over everything inside `below`, with a button to do it and one
/// not to (`buttons`, in that order). `focus` is the one the keys are on: the arrows change it,
/// Select takes it, Back is no. Returns the answer once there is one.
#[allow(clippy::too_many_arguments)]
pub fn question(
    ctx: &egui::Context,
    cx: &Cx,
    below: Rect,
    name: &str,
    title: &str,
    lines: &[String],
    buttons: [&str; 2],
    focus: &mut usize,
) -> Option<bool> {
    let nav = cx.nav;
    if nav.left || nav.right || nav.up || nav.down {
        *focus = 1 - *focus;
        cx.sfx(Sfx::Hover);
    }
    let mut answer = if nav.back { Some(false) } else { None };
    if nav.select {
        answer = Some(*focus == 0);
    }
    if let Some(yes) = answer {
        cx.sfx(if yes { Sfx::Select } else { Sfx::Back });
    }
    let s = cx.s;
    // Two blank lines make room for the buttons inside the box.
    let mut lines = message_lines(cx, ctx.screen_rect(), lines);
    lines.extend([String::new(), String::new()]);
    page::overlay(ctx, cx, name, below, 0.65, |ui| {
        message_box(ui, cx, title, &lines, false);
        let rect = message_rect(cx, ui.ctx().screen_rect(), &lines, false);
        for (i, label) in buttons.into_iter().enumerate() {
            let side = if i == 0 { -1.0 } else { 1.0 };
            let button = Rect::from_center_size(pos2(rect.center().x + side * 110.0 * s, rect.bottom() - 52.0 * s), vec2(190.0 * s, 48.0 * s));
            let kind = if *focus == i { Kind::Primary } else { Kind::Normal };
            if widgets::button(ui, cx, button, Id::new((format!("{name}_button"), i)), label, kind, true) {
                answer = Some(i == 0);
            }
        }
    });
    answer
}

/// A box like [`question`]'s with any number of buttons (each with whether it can be pressed), the
/// last of which is the way out: Back chooses it. `focus` is the button the keys are on. Returns
/// the number of the button pressed.
#[allow(clippy::too_many_arguments)]
pub fn choose(
    ctx: &egui::Context,
    cx: &Cx,
    below: Rect,
    name: &str,
    title: &str,
    lines: &[String],
    buttons: &[(&str, bool)],
    focus: &mut usize,
) -> Option<usize> {
    let nav = cx.nav;
    let count = buttons.len();
    let step = |from: usize, forward: bool| {
        (1..count).map(|i| if forward { (from + i) % count } else { (from + count - i) % count }).find(|at| buttons[*at].1).unwrap_or(from)
    };
    if nav.left || nav.up || nav.right || nav.down {
        *focus = step(*focus, nav.right || nav.down);
        cx.sfx(Sfx::Hover);
    }
    let mut answer = if nav.back { Some(count - 1) } else { None };
    if nav.select && buttons.get(*focus).is_some_and(|b| b.1) {
        answer = Some(*focus);
    }
    if let Some(chosen) = answer {
        cx.sfx(if chosen + 1 == count { Sfx::Back } else { Sfx::Select });
    }
    let s = cx.s;
    let mut lines = message_lines(cx, ctx.screen_rect(), lines);
    lines.extend([String::new(), String::new()]);
    page::overlay(ctx, cx, name, below, 0.65, |ui| {
        message_box(ui, cx, title, &lines, false);
        let rect = message_rect(cx, ui.ctx().screen_rect(), &lines, false);
        let gap = 10.0 * s;
        let width = ((rect.width() - 60.0 * s - gap * (count as f32 - 1.0)) / count as f32).min(190.0 * s);
        let total = width * count as f32 + gap * (count as f32 - 1.0);
        for (i, (label, enabled)) in buttons.iter().enumerate() {
            let left = rect.center().x - total / 2.0 + (width + gap) * i as f32;
            let button = Rect::from_min_size(pos2(left, rect.bottom() - 76.0 * s), vec2(width, 48.0 * s));
            let kind = if *focus == i { Kind::Primary } else { Kind::Normal };
            if widgets::button(ui, cx, button, Id::new((format!("{name}_button"), i)), label, kind, *enabled) {
                answer = Some(i);
            }
        }
    });
    answer
}

/// The "press a key or button" prompt, over everything inside `below`; a click beside it
/// cancels a gamepad prompt.
pub fn draw_capture(capture: &mut Option<Capture>, ctx: &egui::Context, cx: &Cx, below: Rect) {
    let Some(prompt) = capture else { return };
    let left = (CAPTURE_SECONDS - (cx.time - prompt.started))
        .ceil()
        .max(0.0) as u32;
    let (what, cancel) = match prompt.kind {
        CaptureKind::Keyboard => (
            "Press a key or a mouse button",
            format!("Cancels by itself in {left} s"),
        ),
        CaptureKind::Gamepad => (
            "Press a button, or push a stick or trigger",
            format!("Cancels by itself in {left} s, or click anywhere"),
        ),
    };
    let title = if prompt.fast_forward {
        "Binding: Fast-forward".to_string()
    } else {
        format!("Binding: {}", prompt.action.does())
    };
    let lines = [what.to_string(), cancel];
    let kind = prompt.kind;
    let missed = page::overlay(ctx, cx, "capture", below, 0.6, |ui| {
        message_box(ui, cx, &title, &lines, false);
    });
    if missed && kind == CaptureKind::Gamepad {
        *capture = None;
    }
}

// ---------------------------------------------------------------------------------------------
// The pages
// ---------------------------------------------------------------------------------------------

/// The widest and highest picture today's graphics cards draw: a larger internal resolution is
/// drawn at this.
const LARGEST_PICTURE: f32 = 16384.0;

/// Points `display` at the primary monitor and its desktop resolution.
pub fn use_desktop_resolution(display: &mut DisplaySettings, monitors: &[Monitor]) {
    let Some(monitor) = monitors.first() else {
        return;
    };
    display.monitor = 0;
    display.monitor_name = monitor.device.clone();
    display.monitor_id = monitor.id.clone();
    display.width = monitor.current.width;
    display.height = monitor.current.height;
    display.refresh_rate = 0;
}

/// Gives settings from before the monitor's own id was kept the id of the monitor they mean, so
/// that it is found again whatever its name is then. Not while it is not there: what the
/// settings say of it is all there is to know it by when it is back.
pub fn adopt_monitor(display: &mut DisplaySettings, monitors: &[Monitor]) {
    let Some(monitor) = monitors.get(monitor_index(display, monitors)) else { return };
    if display.monitor_id.is_empty() && (display.monitor == 0 || monitor.device == display.monitor_name) {
        display.monitor_id = monitor.id.clone();
        display.monitor_name = monitor.device.clone();
    }
}

/// Index of the monitor the settings point at (see [`DisplaySettings::choose_monitor`]).
/// "Off", "2x", "4x"...: the names of MSAA's and anisotropic filtering's levels.
fn level_names(levels: &[u8]) -> Vec<String> {
    levels.iter().map(|l| if *l <= 1 { "Off".to_string() } else { format!("{l}x") }).collect()
}

/// The size of the picture the game shows: a borderless window's monitor's, else the window's
/// (or the screen mode's) as the Display page sets it.
pub fn output_size(display: &DisplaySettings, monitors: &[Monitor]) -> (u32, u32) {
    match monitors.get(monitor_index(display, monitors)) {
        Some(monitor) if display.window_mode == WindowMode::Borderless => (monitor.current.width, monitor.current.height),
        _ => (display.width, display.height),
    }
}

pub fn monitor_index(display: &DisplaySettings, monitors: &[Monitor]) -> usize {
    let known: Vec<(&str, &str)> = monitors.iter().map(|m| (m.id.as_str(), m.device.as_str())).collect();
    display.choose_monitor(&known)
}

/// The settings being edited, and what the pages keep between frames: the open drop-down
/// list and its pick (see [`page::dropdown`]), the short message at the bottom, the binding
/// prompt, and the Controls page's column.
pub struct Pages<'a> {
    pub settings: &'a mut Settings,
    pub popup: &'a mut Option<Popup>,
    pub picked: &'a mut Option<(Id, usize)>,
    pub toast: &'a mut Option<(String, f64)>,
    pub capture: &'a mut Option<Capture>,
    /// On the Controls page: the column the keys are in, of the keyboard's two (0 and 1: the
    /// binding and its alternate) and the gamepad's two (2 and 3).
    pub bind_column: &'a mut usize,
}

impl Pages<'_> {
    /// A drop-down list: draws the closed field, opens the list on click (or A), steps through
    /// it with Left and Right, and returns the index picked.
    #[allow(clippy::too_many_arguments)]
    fn dropdown(
        &mut self,
        ui: &Ui,
        cx: &Cx,
        rect: Rect,
        id: Id,
        current: &str,
        items: Vec<String>,
        selected: Option<usize>,
        keys: Option<NavInput>,
    ) -> Option<usize> {
        page::dropdown(self.popup, self.picked, ui, cx, rect, id, current, items, selected, keys)
    }

    /// Opens the prompt that takes a key or button for `action`'s binding or alternate.
    pub fn start_capture(&mut self, kind: CaptureKind, action: Action, slot: Slot, now: f64) {
        *self.popup = None;
        *self.capture = Some(Capture {
            kind,
            action,
            slot,
            started: now,
            armed: false,
            fresh: true,
            fast_forward: false,
        });
    }

    /// Opens the prompt that takes a key or button for fast-forward.
    pub fn start_fast_forward_capture(&mut self, kind: CaptureKind, now: f64) {
        self.start_capture(kind, Action::A, Slot::Main, now);
        if let Some(capture) = self.capture.as_mut() {
            capture.fast_forward = true;
        }
    }

    /// Puts `tab`'s settings back to their defaults.
    pub fn reset(&mut self, tab: Tab, host: &Host) {
        let defaults = Settings::default();
        match tab {
            // (With its Frame rate rows, which are kept with the graphics settings: the cap, VSync,
            // frame interpolation, low latency and the counter. Left out, Reset on this page did
            // not touch them, and Reset on the Graphics page, which does not show them, did.)
            Tab::Display => {
                self.settings.display = defaults.display;
                use_desktop_resolution(&mut self.settings.display, host.monitors);
                let (g, d) = (&mut self.settings.graphics, defaults.graphics);
                (g.framerate_cap, g.framerate_custom, g.vsync) = (d.framerate_cap, d.framerate_custom, d.vsync);
                (g.frame_interpolation, g.reflex, g.performance_overlay) = (d.frame_interpolation, d.reflex, d.performance_overlay);
            }
            // Everything but where the player's texture pack is: a folder chosen is not a
            // preference, and the game's own menu could not choose it again. And but the Display
            // page's rows.
            Tab::Graphics => {
                let g = &mut self.settings.graphics;
                let texture_pack_folder = g.texture_pack_folder.take();
                *g = sb4_settings::GraphicsSettings {
                    texture_pack_folder,
                    framerate_cap: g.framerate_cap,
                    framerate_custom: g.framerate_custom,
                    vsync: g.vsync,
                    frame_interpolation: g.frame_interpolation,
                    reflex: g.reflex,
                    performance_overlay: g.performance_overlay,
                    ..defaults.graphics
                };
            }
            Tab::Audio => self.settings.audio = defaults.audio,
            Tab::Controls => {
                // The fast-forward inputs are the Game page's: they stay, unless a default
                // binding now has the same input.
                let (key, button) = (self.settings.input.fast_forward_key, self.settings.input.fast_forward_button);
                self.settings.input = defaults.input;
                self.settings.input.fast_forward_key = key;
                self.settings.input.fast_forward_button = button;
                self.settings.input.keep_fast_forward_apart();
            }
            Tab::Game => {
                self.settings.play = defaults.play;
                // The page's two inputs, unless an action has taken the default since.
                self.settings.input.fast_forward_key = defaults.input.fast_forward_key;
                self.settings.input.fast_forward_button = defaults.input.fast_forward_button;
                self.settings.input.keep_fast_forward_apart();
            }
            // Everything but whether VR is on.
            Tab::Vr => self.settings.vr = self.settings.vr.reset(),
        }
    }

    // -----------------------------------------------------------------------------------------
    // Display
    // -----------------------------------------------------------------------------------------

    pub fn display(&mut self, ui: &Ui, cx: &Cx, rows: &mut Rows, host: &Host) {
        let s = cx.s;
        // The preview sits to the right of the controls when there is room.
        let full_right = rows.right;
        let wide = rows.width() > 900.0 * s;
        let preview_width = (rows.width() * 0.34).min(400.0 * s);
        if wide {
            rows.right = full_right - preview_width - 26.0 * s;
        }
        rows.label_share = 0.34;
        let fitted = rows.fitted;
        rows.fit_width(fitted);
        let top = rows.y;

        rows.heading(ui, cx, "Screen");
        let modes = &WindowMode::ALL;
        let labels: Vec<&str> = modes.iter().map(|m| m.label()).collect();
        let current = modes.iter().position(|m| *m == self.settings.display.window_mode);
        if let Some(i) = page::choice_row(ui, cx, rows, "Window mode", "window_mode", &labels, current, true) {
            self.settings.display.window_mode = modes[i];
        }
        let now = &self.settings.display;
        // On Windows the window becomes the new kind at once (see the renderer's `App::place`).
        if !cfg!(windows) {
            host.next_start(ui, cx, rows, |r| r.display.window_mode != now.window_mode, "The window mode changes the next time the game starts.");
        }

        if !host.monitors.is_empty() {
            let monitor_index = monitor_index(&self.settings.display, host.monitors);
            let control = rows.labeled(ui, cx, "Monitor", true);
            let keys = rows.keys();
            let items: Vec<String> = host.monitors.iter().map(|m| m.label.clone()).collect();
            let label = items.get(monitor_index).cloned().unwrap_or_default();
            if let Some(i) = self.dropdown(ui, cx, control, Id::new("monitor"), &label, items, Some(monitor_index), keys) {
                let monitor = host.monitors[i].clone();
                let display = &mut self.settings.display;
                display.monitor = i as u32;
                display.monitor_name = monitor.device.clone();
                display.monitor_id = monitor.id.clone();
                // Keep the resolution if the new monitor has it; otherwise use its desktop mode.
                if !monitor.resolutions().contains(&(display.width, display.height)) {
                    display.width = monitor.current.width;
                    display.height = monitor.current.height;
                }
                if !monitor.refresh_rates(display.width, display.height).contains(&display.refresh_rate) {
                    display.refresh_rate = 0;
                }
            }
            // (In the game the monitor and its mode change at once.)
            let monitor = host.monitors[self::monitor_index(&self.settings.display, host.monitors)].clone();
            let desktop = (monitor.current.width, monitor.current.height);
            match self.settings.display.window_mode {
                // A window: one of the screen's sizes, or any other.
                WindowMode::Windowed => self.window_size_rows(ui, cx, rows, &monitor),
                // Fullscreen: the screen's mode, its size and refresh rate together.
                WindowMode::Fullscreen => {
                    let mut modes: Vec<(u32, u32, u32)> = Vec::new();
                    for (w, h) in monitor.resolutions() {
                        modes.push((w, h, 0));
                        modes.extend(monitor.refresh_rates(w, h).into_iter().map(|hz| (w, h, hz)));
                    }
                    // (No rate chosen: the desktop's. Where that size lacks it, Windows takes the
                    // system's choice and macOS the nearest rate the size has; see
                    // `placement::enter_fullscreen` and `monitors::choose`.)
                    let name = |(w, h, hz): (u32, u32, u32)| match (hz, (w, h) == desktop) {
                        (0, true) => format!("{w} x {h}  (desktop), at the desktop's rate"),
                        (0, false) => format!("{w} x {h}, at the desktop's rate"),
                        (hz, _) => format!("{w} x {h}  at {hz} Hz"),
                    };
                    let display = &self.settings.display;
                    let now = (display.width, display.height, display.refresh_rate);
                    let control = rows.labeled(ui, cx, "Screen mode", true);
                    let keys = rows.keys();
                    let items: Vec<String> = modes.iter().map(|m| name(*m)).collect();
                    let selected = modes.iter().position(|m| *m == now);
                    if let Some(i) = self.dropdown(ui, cx, control, Id::new("screen_mode"), &name(now), items, selected, keys) {
                        let display = &mut self.settings.display;
                        (display.width, display.height, display.refresh_rate) = modes[i];
                    }
                }
                // Borderless: the window is the monitor's size.
                WindowMode::Borderless => {
                    rows.note(ui, cx, &format!("The window covers the whole monitor: {} x {}.", desktop.0, desktop.1), color::FAINT());
                }
            }
        }

        rows.space(4.0);
        rows.heading(ui, cx, "Picture");
        let ratios = AspectRatio::ALL;
        let labels: Vec<&str> = ratios.iter().map(|r| r.label()).collect();
        let current = ratios
            .iter()
            .position(|r| *r == self.settings.display.aspect_ratio);
        if let Some(i) =
            page::choice_row(ui, cx, rows, "Aspect ratio", "aspect", &labels, current, true)
        {
            self.settings.display.aspect_ratio = ratios[i];
        }

        // Its own ratio, when that is the one chosen.
        if self.settings.display.aspect_ratio == AspectRatio::Custom {
            let custom = self.settings.display.aspect_ratio == AspectRatio::Custom;
            let control = rows.labeled(ui, cx, "Ratio", custom);
            let keys = rows.keys();
            let half = (control.width() - 30.0 * s) * 0.5;
            let left = Rect::from_min_size(control.min, vec2(half, control.height()));
            let right = Rect::from_min_size(
                pos2(control.right() - half, control.top()),
                vec2(half, control.height()),
            );
            // For the keys: Left and Right change one of the two numbers, and Select goes to the other.
            let side_id = Id::new("aspect_side");
            let mut on_height = ui.data(|d| d.get_temp::<bool>(side_id)).unwrap_or(false);
            if custom && let Some(k) = keys {
                if k.select {
                    on_height = !on_height;
                    ui.data_mut(|d| d.insert_temp(side_id, on_height));
                    cx.sfx(Sfx::Select);
                }
                let rect = if on_height { right } else { left };
                cx.theme.outline(ui.painter(), rect, (2.0 * s).max(1.5), color::ACCENT());
            }
            let keyed = if custom { key_step(keys) } else { 0 };
            let display = &mut self.settings.display;
            let step = widgets::stepper(
                ui,
                cx,
                left,
                Id::new("aspect_w"),
                &format!("{:.0}", display.custom_aspect_width),
                custom,
            ) + if on_height { 0 } else { keyed };
            display.custom_aspect_width = (display.custom_aspect_width + step as f32).clamp(1.0, 100.0);
            widgets::centered_text(
                ui,
                cx,
                Rect::from_min_max(
                    pos2(left.right(), control.top()),
                    pos2(right.left(), control.bottom()),
                ),
                ":",
                TEXT * s,
                if custom {
                    color::TEXT()
                } else {
                    fade(color::TEXT(), 0.38)
                },
            );
            let step = widgets::stepper(
                ui,
                cx,
                right,
                Id::new("aspect_h"),
                &format!("{:.0}", display.custom_aspect_height),
                custom,
            ) + if on_height { keyed } else { 0 };
            display.custom_aspect_height =
                (display.custom_aspect_height + step as f32).clamp(1.0, 100.0);
        }
        // (A game that draws at its own aspect ratio: the engine can widen it.)
        if ENGINE_WIDENS.load(std::sync::atomic::Ordering::Relaxed) {
            page::switch_row(ui, cx, rows, "Widen the picture", "engine_widening", &mut self.settings.display.engine_widening);
            rows.note(ui, cx, "The engine widens what the game draws: the world is seen further to the sides, the HUD stays in the middle. The game may leave things out at the edges.", color::FAINT());
            let on = self.settings.display.engine_widening;
            host.next_start(ui, cx, rows, |r| r.display.engine_widening != on, "This changes the next time the game starts.");
        }
        let now = &self.settings.display;
        // (Where the game follows a new ratio while it runs, it changes at once.)
        if ASPECT_FIXED.load(std::sync::atomic::Ordering::Relaxed) {
            rows.note(ui, cx, "This game is shown at 16:9 for now: it does not draw a wider picture yet.", color::WARN());
        } else if !ASPECT_FOLLOWS.load(std::sync::atomic::Ordering::Relaxed) {
            host.next_start(
                ui,
                cx,
                rows,
                |r| {
                    // A custom ratio only counts while it is the one chosen.
                    let shape = |d: &DisplaySettings| (d.aspect_ratio, (d.aspect_ratio == AspectRatio::Custom).then_some((d.custom_aspect_width, d.custom_aspect_height)));
                    shape(&r.display) != shape(now)
                },
                "The aspect ratio changes the next time the game starts.",
            );
        }

        let places = HudPlacement::ALL;
        let labels: Vec<&str> = places.iter().map(|p| p.label()).collect();
        let current = places.iter().position(|p| *p == self.settings.display.hud);
        if let Some(i) =
            page::choice_row(ui, cx, rows, "HUD placement", "hud", &labels, current, true)
        {
            self.settings.display.hud = places[i];
        }
        self.hdr_rows(ui, cx, rows, host);
        self.frame_rate_rows(ui, cx, rows, host);

        if wide {
            let preview = Rect::from_min_size(
                pos2(full_right - preview_width, top),
                vec2(preview_width, 330.0 * s),
            );
            self.aspect_preview(ui, cx, preview, host);
            rows.right = full_right;
            rows.y = rows.y.max(preview.bottom() + 8.0 * s);
        } else {
            rows.space(8.0);
            let preview = rows.strip(300.0);
            let preview = Rect::from_min_size(
                preview.min,
                vec2(preview.width().min(420.0 * s), preview.height()),
            );
            self.aspect_preview(ui, cx, preview, host);
        }
    }

    /// The Display page's window size, for a window: one of the screen's own sizes, or "Other
    /// size", which shows its width and height to set freely.
    fn window_size_rows(&mut self, ui: &Ui, cx: &Cx, rows: &mut Rows, monitor: &Monitor) {
        let desktop = (monitor.current.width, monitor.current.height);
        let sizes: Vec<(u32, u32)> = monitor.resolutions().into_iter().filter(|&(w, h)| w <= desktop.0 && h <= desktop.1).collect();
        let other_id = Id::new("window_other_size");
        let display = &self.settings.display;
        let now = (display.width, display.height);
        let other = ui.data(|d| d.get_temp::<bool>(other_id)).unwrap_or(false) || !sizes.contains(&now);
        let name = |(w, h): (u32, u32)| if (w, h) == desktop { format!("{w} x {h}  (desktop)") } else { format!("{w} x {h}") };
        let control = rows.labeled(ui, cx, "Window size", true);
        let keys = rows.keys();
        let mut items: Vec<String> = sizes.iter().map(|s| name(*s)).collect();
        items.push("Other size".to_string());
        let selected = if other { Some(sizes.len()) } else { sizes.iter().position(|s| *s == now) };
        let label = if other { "Other size".to_string() } else { name(now) };
        if let Some(i) = self.dropdown(ui, cx, control, Id::new("resolution"), &label, items, selected, keys) {
            let chose_other = i == sizes.len();
            ui.data_mut(|d| d.insert_temp(other_id, chose_other));
            if let Some(&(w, h)) = sizes.get(i) {
                (self.settings.display.width, self.settings.display.height) = (w, h);
            }
        }
        if other {
            let display = &mut self.settings.display;
            let (mut w, mut h) = (display.width as f32, display.height as f32);
            let most = (desktop.0.max(640) as f32, desktop.1.max(480) as f32);
            page::slider_row(ui, cx, rows, "Window width", "window_width", &mut w, (320.0, most.0, 2.0, 16.0), |v| format!("{v:.0}"), true);
            page::slider_row(ui, cx, rows, "Window height", "window_height", &mut h, (240.0, most.1, 2.0, 16.0), |v| format!("{v:.0}"), true);
            if (w, h) != (display.width as f32, display.height as f32) {
                (display.width, display.height) = (w.round() as u32, h.round() as u32);
            }
        }
    }

    /// The Display page's Frame rate part: how often frames reach the screen, and the counter
    /// that shows it.
    fn frame_rate_rows(&mut self, ui: &Ui, cx: &Cx, rows: &mut Rows, host: &Host) {
        let s = cx.s;
        let graphics = &mut self.settings.graphics;
        rows.space(4.0);
        rows.heading(ui, cx, "Frame rate");
        let caps = FramerateCap::ALL;
        let labels: Vec<&str> = caps.iter().map(|c| c.label()).collect();
        let current = caps.iter().position(|c| *c == graphics.framerate_cap);
        if let Some(i) =
            page::choice_row(ui, cx, rows, "Frame rate cap", "fps_cap", &labels, current, true)
        {
            graphics.framerate_cap = caps[i];
        }

        // Its own cap, when that is the one chosen.
        if graphics.framerate_cap == FramerateCap::Custom {
            let control = rows.labeled(ui, cx, "Frames a second", true);
            let keys = rows.keys();
            let field = Rect::from_min_size(control.min, vec2(control.width().min(260.0 * s), control.height()));
            let step = widgets::stepper(ui, cx, field, Id::new("fps_custom"), &format!("{} fps", graphics.framerate_custom), true) + key_step(keys);
            // (A frame a second a step: a cap just under the game's own 60, such as 59, could not be
            // had in steps of 5.)
            graphics.framerate_custom = (graphics.framerate_custom as i32 + step).clamp(20, 1000) as u32;
        }

        let modes = Vsync::ALL;
        let labels: Vec<&str> = modes.iter().map(|m| m.label()).collect();
        let current = modes.iter().position(|m| *m == graphics.vsync);
        if let Some(i) = page::choice_row(ui, cx, rows, "VSync", "vsync", &labels, current, true) {
            graphics.vsync = modes[i];
        }
        if graphics.vsync == Vsync::Half {
            rows.note(ui, cx, "A frame for every second refresh of the screen: half its rate, evenly.", color::FAINT());
        }
        page::switch_row(
            ui,
            cx,
            rows,
            "Frame interpolation",
            "interpolation",
            &mut graphics.frame_interpolation,
        );
        rows.note(
            ui,
            cx,
            "The game ticks 60 times a second; interpolation draws the frames in between.",
            color::FAINT(),
        );

        if host.kits.reflex {
            // Low latency that is not NVIDIA's (the Mac's own pacing, AMD's Anti-Lag) has no boost.
            let own = host.kits.own_low_latency;
            let modes: &[Reflex] = if own { &Reflex::ALL[..2] } else { &Reflex::ALL };
            let labels: Vec<&str> = modes.iter().map(|m| m.label()).collect();
            let shown = if own && graphics.reflex == Reflex::Boost { Reflex::On } else { graphics.reflex };
            let current = modes.iter().position(|m| *m == shown);
            let (name, note) = if own && !cfg!(target_os = "macos") {
                (
                    "Low latency",
                    "AMD Anti-Lag: the driver starts each frame just in time for the graphics card, so what you do shows sooner.",
                )
            } else if own {
                (
                    "Low latency",
                    "Keeps the fewest frames queued and starts each just in time for the screen, so what you do shows sooner. With VSync off, one frame at most is kept ahead. It needs a MoltenVK that can wait for a present, as recent ones can.",
                )
            } else {
                ("Low latency (Reflex)", "NVIDIA Reflex: frames start just in time for the graphics card, so none wait in a queue.")
            };
            if let Some(i) = page::choice_row(ui, cx, rows, name, "reflex", &labels, current, true) {
                graphics.reflex = modes[i];
            }
            rows.note(ui, cx, note, color::FAINT());
        }

        let overlays = PerformanceOverlay::ALL;
        let labels: Vec<&str> = overlays.iter().map(|o| o.label()).collect();
        let current = overlays.iter().position(|o| *o == graphics.performance_overlay);
        if let Some(i) = page::choice_row(
            ui,
            cx,
            rows,
            "FPS counter",
            "performance_overlay",
            &labels,
            current,
            true,
        ) {
            graphics.performance_overlay = overlays[i];
        }
        rows.note(
            ui,
            cx,
            "Dev adds frame times, 1% lows, a graph, and CPU, GPU and memory use. F3 switches in game.",
            color::FAINT(),
        );
    }

    /// The Display page's HDR part: the switch, and with HDR on what the picture is sent as, the
    /// brightness settings and the way to the calibration; with it off, the colour depth.
    fn hdr_rows(&mut self, ui: &Ui, cx: &Cx, rows: &mut Rows, host: &Host) {
        let s = cx.s;
        rows.space(4.0);
        rows.heading(ui, cx, "HDR");
        let screen = hdr_screen(host.screen, &self.settings.display, host.monitors);
        if cfg!(target_os = "macos") && !screen.is_some_and(|s| s.capable) {
            // A Mac's screen that cannot show HDR has the game draw in SDR whatever is set, so
            // nothing is offered.
            rows.note(ui, cx, crate::hdr::why_not(screen).unwrap_or_default(), color::FAINT());
            self.color_depth_rows(ui, cx, rows, host);
            return;
        }
        let display = &mut self.settings.display;
        page::switch_row(ui, cx, rows, "HDR", "hdr", &mut display.hdr);
        let on = display.hdr;
        match (on, crate::hdr::why_not(screen)) {
            (true, Some(why)) => rows.note(ui, cx, why, color::WARN()),
            (true, None) => rows.note(ui, cx, "The world's brightest light goes past white, up to the max brightness. The HUD and menus stay at paper white.", color::FAINT()),
            (false, _) => rows.note(ui, cx, "The picture is shown as an ordinary screen shows it.", color::FAINT()),
        }
        host.next_start(ui, cx, rows, |r| r.display.hdr != on, "HDR changes the next time the game starts.");
        // Off, only what the picture is without it; HDR's own settings are kept for when it is on.
        if !on {
            self.color_depth_rows(ui, cx, rows, host);
            return;
        }
        if cfg!(target_os = "macos") {
            // A Mac has the one format, which its brightness setting works with.
            rows.note(
                ui,
                cx,
                "On a Mac the picture goes to the screen as extended dynamic range (EDR). 203 nits stands for the white of the Mac's own windows, and max brightness for how far above it the screen reaches now, which follows the brightness setting.",
                color::FAINT(),
            );
        } else {
            let signals = HdrSignal::ALL;
            let labels: Vec<&str> = signals.iter().map(|k| k.label()).collect();
            let current = signals.iter().position(|k| *k == display.hdr_signal);
            if let Some(i) = page::choice_row(ui, cx, rows, "HDR format", "hdr_signal", &labels, current, true) {
                display.hdr_signal = signals[i];
            }
            let signal = display.hdr_signal;
            rows.note(
                ui,
                cx,
                match signal {
                    HdrSignal::Hdr10 => "HDR10: what HDR screens take.",
                    HdrSignal::ScRgb => "scRGB: the same picture in Windows' own format, for a screen or driver that shows HDR10 wrongly.",
                },
                color::FAINT(),
            );
            host.next_start(ui, cx, rows, |r| r.display.hdr_signal != signal, "The HDR format changes the next time the game starts.");
        }
        hdr_sliders(ui, cx, rows, "hdr", display, screen, true, [true; 5]);
        if let Some(over) = over_the_peak(display, screen) {
            rows.note(ui, cx, over, color::WARN());
        }
        glow_row(ui, cx, rows, "hdr_glow", display);
        rows.note(ui, cx, "The light glows, sparkles and flames add in the 3D scenes: 100% is as the game draws them.", color::FAINT());
        shadows_row(ui, cx, rows, "hdr", display, true);
        rows.note(ui, cx, "How much is seen in the world's darkest places: raise it on a screen that hides them. The calibration has a test for it.", color::FAINT());

        // The test pictures are shown by the game, in its own HDR picture: the running game
        // opens them here, and the launcher has the game show them on the screen chosen above.
        let control = rows.labeled(ui, cx, "Calibration", true);
        let pressed = rows.keys().is_some_and(|k| k.select);
        let button = Rect::from_min_size(control.min, vec2(230.0 * s, control.height()));
        if widgets::button(ui, cx, button, Id::new("hdr_calibrate"), "Calibrate HDR", Kind::Normal, true) || pressed {
            cx.sfx(Sfx::Select);
            if host.running.is_some() {
                open_calibration(ui.ctx(), false);
            } else {
                ui.ctx().data_mut(|d| d.insert_temp(Id::new(CALIBRATION_REQUEST), true));
            }
        }
        if host.running.is_some() && !host.hdr_active {
            rows.note(ui, cx, "The game is not showing HDR now: the test pictures show their true brightness once it does.", color::FAINT());
        }
    }

    /// The Display page's colour depth row, for the picture without HDR.
    fn color_depth_rows(&mut self, ui: &Ui, cx: &Cx, rows: &mut Rows, host: &Host) {
        let display = &mut self.settings.display;
        let depths = ColorDepth::ALL;
        let labels: Vec<&str> = depths.iter().map(|d| d.label()).collect();
        let current = depths.iter().position(|d| *d == display.color_depth);
        if let Some(i) = page::choice_row(ui, cx, rows, "Colour depth", "color_depth", &labels, current, true) {
            display.color_depth = depths[i];
        }
        let depth = display.color_depth;
        let depth_note = match depth {
            ColorDepth::Eight => "8-bit: the console's picture, as it always was.",
            ColorDepth::Ten => "10-bit: drawn finer, so skies and glows shade without steps.",
        };
        rows.note(ui, cx, depth_note, color::FAINT());
        host.next_start(ui, cx, rows, |r| r.display.color_depth != depth, "The colour depth changes the next time the game starts.");
    }

    /// A small picture of the screen: where the game's picture lands on it and where the HUD
    /// goes inside the picture.
    fn aspect_preview(&self, ui: &Ui, cx: &Cx, rect: Rect, host: &Host) {
        let s = cx.s;
        let display = &self.settings.display;
        let painter = ui.painter();
        let title = Rect::from_min_size(rect.min, vec2(rect.width(), 34.0 * s));
        widgets::heading(ui, cx, title, "Preview");

        let screen_aspect = display.width as f32 / display.height.max(1) as f32;
        let picture_aspect = display.aspect(display.width, display.height);
        let area = Rect::from_min_max(
            pos2(rect.left(), title.bottom() + 14.0 * s),
            pos2(rect.right(), rect.bottom() - 58.0 * s),
        );

        // The screen, as large as fits.
        let screen_size = if area.width() / area.height() > screen_aspect {
            vec2(area.height() * screen_aspect, area.height())
        } else {
            vec2(area.width(), area.width() / screen_aspect)
        };
        let screen = Rect::from_center_size(area.center(), screen_size);
        cx.theme.fill(painter, screen.expand(2.0 * s), color::CHOSEN());
        cx.theme.fill(painter, screen, Color32::BLACK);

        // The picture inside the screen, showing a world's sky: bars appear when the shapes
        // differ.
        let picture_size = if picture_aspect >= screen_aspect {
            vec2(screen.width(), screen.width() / picture_aspect)
        } else {
            vec2(screen.height() * picture_aspect, screen.height())
        };
        let picture = Rect::from_center_size(screen.center(), picture_size).shrink(1.5 * s);
        if !cx
            .theme
            .paint_world_thumb(painter, picture, host.world, Color32::WHITE)
        {
            cx.theme
                .fill(painter, picture, Color32::from_rgb(52, 62, 96));
        }

        // The 16:9 area the game was made for, centred in the picture.
        let safe_width = (picture.height() * NATIVE_ASPECT).min(picture.width());
        let safe = Rect::from_center_size(picture.center(), vec2(safe_width, picture.height()));
        if picture_aspect > NATIVE_ASPECT + 0.01 {
            cx.theme
                .outline(painter, safe, (1.5 * s).max(1.0), fade(color::ACCENT(), 0.8));
            cx.theme.text(
                painter,
                Face::Body,
                safe.center_top() + vec2(0.0, 4.0 * s),
                Align2::CENTER_TOP,
                "16:9",
                12.0 * s,
                color::ACCENT(),
            );
        }

        // Where the HUD goes: the game's own star counter picture in each corner.
        let hud = if display.hud == HudPlacement::Centered16x9 {
            safe
        } else {
            picture
        };
        let mark = (hud.height() * 0.16).min(28.0 * s);
        let pad = hud.height() * 0.05;
        for corner in [
            hud.left_top() + vec2(pad, pad),
            hud.right_top() + vec2(-pad - mark, pad),
            hud.left_bottom() + vec2(pad, -pad - mark),
            hud.right_bottom() + vec2(-pad - mark, -pad - mark),
        ] {
            let rect = Rect::from_min_size(corner, vec2(mark, mark));
            if cx
                .theme
                .pic(painter, Pic::PowerStar, rect, Color32::WHITE, false)
                .is_none()
            {
                cx.theme.pic(painter, Pic::Sparkle, rect, color::ACCENT(), false);
            }
        }

        let shape = if (picture_aspect - screen_aspect).abs() < 0.01 {
            "fills the screen"
        } else if picture_aspect > screen_aspect {
            ", bars above and below"
        } else {
            ", bars at the sides"
        };
        let space = if shape.starts_with(',') { "" } else { " " };
        let lines = [
            format!(
                "{} x {} screen, {:.2}:1 picture{space}{shape}",
                display.width, display.height, picture_aspect
            ),
            match display.hud {
                HudPlacement::Centered16x9 => "HUD stays inside the centre 16:9 area".to_string(),
                HudPlacement::Edges => "HUD is anchored to the picture's edges".to_string(),
            },
        ];
        for (i, line) in lines.iter().enumerate() {
            let strip = Rect::from_min_size(
                pos2(rect.left(), rect.bottom() - 48.0 * s + i as f32 * 22.0 * s),
                vec2(rect.width(), 20.0 * s),
            );
            widgets::left_text(ui, cx, strip, line, SMALL * s, color::DIM());
        }
    }

    // -----------------------------------------------------------------------------------------
    // Graphics
    // -----------------------------------------------------------------------------------------

    pub fn graphics(&mut self, ui: &Ui, cx: &Cx, rows: &mut Rows, host: &Host) {
        let output = output_size(&self.settings.display, host.monitors);

        rows.heading(ui, cx, "Quality");
        // A preset is the settings it sets: any other mix of them is "custom".
        let graphics = &mut self.settings.graphics;
        let presets = Preset::ALL;
        let mut labels: Vec<&str> = presets.iter().map(|p| p.label()).collect();
        labels.push("Custom");
        let current = Preset::of(graphics).and_then(|p| presets.iter().position(|q| *q == p)).unwrap_or(presets.len());
        if let Some(i) = page::choice_row(ui, cx, rows, "Preset", "preset", &labels, Some(current), true)
            && let Some(preset) = presets.get(i)
        {
            preset.apply(graphics);
        }
        rows.note(ui, cx, "Sets the resolution, anti-aliasing, filtering and HD textures below together.", color::FAINT());

        rows.space(8.0);
        rows.heading(ui, cx, "Resolution and smoothing");
        self.resolution_rows(ui, cx, rows, host, output);

        rows.space(8.0);
        rows.heading(ui, cx, "Textures");
        let graphics = &mut self.settings.graphics;
        let names = level_names(&ANISOTROPY_LEVELS);
        let labels: Vec<&str> = names.iter().map(String::as_str).collect();
        let current = ANISOTROPY_LEVELS.iter().position(|l| *l == graphics.anisotropy);
        if let Some(i) = page::choice_row(ui, cx, rows, "Anisotropic filtering", "anisotropy", &labels, current, true) {
            graphics.anisotropy = ANISOTROPY_LEVELS[i];
        }
        let filters = TextureFilter::ALL;
        let labels: Vec<&str> = filters.iter().map(|f| f.label()).collect();
        let current = filters.iter().position(|f| *f == graphics.texture_filter);
        if let Some(i) = page::choice_row(ui, cx, rows, "Texture filtering", "texture_filter", &labels, current, true) {
            graphics.texture_filter = filters[i];
        }
        page::switch_row(ui, cx, rows, "HD textures", "hd_textures", &mut graphics.hd_textures);
        // The launcher has rows of its own for the pack: what is there, what making it takes,
        // and the buttons to make, make again and remove it.
        let launcher_row = ui.ctx().data(|d| d.get_temp::<PackRow>(Id::new(PACK_ROW)));
        let hd_note = match (host.hd_pack, graphics.hd_textures) {
            (false, _) if launcher_row.is_some() => None,
            (false, _) => Some("The HD texture pack is not built yet: `sb4 build --hd` makes it."),
            (true, true) => Some("The game's textures, upscaled 4x per side from your own game files."),
            (true, false) => Some("The game's own textures, as the console shows them."),
        };
        if let Some(note) = hd_note {
            rows.note(ui, cx, note, color::FAINT());
        }
        if let Some(row) = &launcher_row {
            pack_rows(ui, cx, rows, row);
        }
        // A game started with them switches them off and on again at once; one started
        // without them reads the pack the next time it starts.
        let hd = graphics.hd_textures;
        host.next_start(ui, cx, rows, |r| hd && !r.graphics.hd_textures, "HD textures come on the next time the game starts.");
        self.texture_pack_rows(ui, cx, rows, host);
        self.lighting_rows(ui, cx, rows, host);

        // The graphics card: the fastest kind by itself, or one chosen by name.
        rows.space(8.0);
        rows.heading(ui, cx, "Graphics card");
        if !host.gpus.is_empty() {
            let control = rows.labeled(ui, cx, "Graphics card", true);
            let keys = rows.keys();
            let chosen = self.settings.graphics.gpu.clone();
            let mut items = vec!["Automatic".to_string()];
            items.extend(host.gpus.iter().cloned());
            let selected = if chosen.is_empty() { Some(0) } else { host.gpus.iter().position(|g| *g == chosen).map(|i| i + 1) };
            let label = if chosen.is_empty() { items[0].clone() } else { chosen };
            if let Some(i) = self.dropdown(ui, cx, control, Id::new("gpu"), &label, items, selected, keys) {
                self.settings.graphics.gpu = if i == 0 { String::new() } else { host.gpus[i - 1].clone() };
            }
            let gpu = self.settings.graphics.gpu.clone();
            host.next_start(ui, cx, rows, |r| r.graphics.gpu != gpu, "The graphics card changes the next time the game starts.");
        }
        rows.note(ui, cx, "The game draws with Vulkan on PC.", color::FAINT());
    }

    /// The Graphics page's Resolution and smoothing rows: the upscaler, the size the game is drawn
    /// at (with an upscaler, as its share of the `output`; without, as a multiple of it), the
    /// anti-aliasing where it is not the upscaler's, sharpening and frame generation. Each row
    /// changes what it says and nothing else; one that does not apply now is not shown.
    fn resolution_rows(&mut self, ui: &Ui, cx: &Cx, rows: &mut Rows, host: &Host, (width, height): (u32, u32)) {
        let sized = |share: f32| ((width as f32 * share).min(LARGEST_PICTURE).round() as u32, (height as f32 * share).min(LARGEST_PICTURE).round() as u32);

        // An upscaler, where its kit was fetched (and the one chosen, so that it can be put
        // back to Off).
        let graphics = &self.settings.graphics;
        let upscalers: Vec<Upscaler> = Upscaler::ALL.into_iter().filter(|u| host.kits.offers(*u) || *u == graphics.upscaler).collect();
        if upscalers.len() > 1 {
            let labels: Vec<&str> = upscalers.iter().map(|u| u.label()).collect();
            let current = upscalers.iter().position(|u| *u == graphics.upscaler);
            // (Side by side while they fit; four, with all three kits, as a list.)
            let picked = if upscalers.len() <= 3 {
                page::choice_row(ui, cx, rows, "Upscaler", "upscaler", &labels, current, true)
            } else {
                let control = rows.labeled(ui, cx, "Upscaler", true);
                let keys = rows.keys();
                let label = graphics.upscaler.label();
                let items: Vec<String> = labels.iter().map(|l| l.to_string()).collect();
                self.dropdown(ui, cx, control, Id::new("upscaler"), label, items, current, keys)
            };
            if let Some(i) = picked {
                self.settings.graphics.upscaler = upscalers[i];
            }
        }
        let graphics = &self.settings.graphics;
        let chosen = graphics.upscaler;
        let upscaling = chosen != Upscaler::Off && host.kits.offers(chosen);
        // (FSR runs everywhere, as the game's own passes where AMD's library is not there: it is
        // missing only where the card cannot run them.)
        let note = if chosen != Upscaler::Off && !host.kits.offers(chosen) {
            Some(upscaler_missing_note(chosen))
        } else if upscaling {
            Some("The game is drawn smaller and the upscaler builds the window's picture from it and the ones before. It is the anti-aliasing too.")
        } else if upscalers.len() > 1 {
            Some("Draws the game smaller and builds the picture from it and the ones before.")
        } else {
            None
        };
        if let Some(note) = note {
            rows.note(ui, cx, note, color::FAINT());
        }
        if let Some(note) = host.kits.upscaler_note(chosen) {
            rows.note(ui, cx, note, color::FAINT());
        }
        // Its size changes at once in the game; the upscaler itself, at the next start.
        host.next_start(ui, cx, rows, |r| r.graphics.upscaler != chosen, "The upscaler changes the next time the game starts.");

        if upscaling {
            // The size drawn, as a share of the window's: the kits' own steps, or the player's.
            let qualities = UpscaleQuality::ALL;
            let own = graphics.upscale_scale;
            let share = |q: UpscaleQuality| q.ratio().map_or(own, |r| 1.0 / r);
            let item = |q: UpscaleQuality| {
                let (w, h) = sized(share(q));
                format!("{}  {:.0}%  ({w} x {h})", q.label(), share(q) * 100.0)
            };
            let control = rows.labeled(ui, cx, "Render resolution", true);
            let keys = rows.keys();
            let items: Vec<String> = qualities.iter().map(|q| item(*q)).collect();
            let selected = qualities.iter().position(|q| *q == graphics.upscale_quality);
            let label = item(graphics.upscale_quality);
            if let Some(i) = self.dropdown(ui, cx, control, Id::new("render_resolution"), &label, items, selected, keys) {
                self.settings.graphics.upscale_quality = qualities[i];
            }
            let graphics = &mut self.settings.graphics;
            if graphics.upscale_quality == UpscaleQuality::Custom {
                page::slider_row(
                    ui,
                    cx,
                    rows,
                    "Your own size",
                    "upscale_scale",
                    &mut graphics.upscale_scale,
                    (1.0 / sb4_settings::MAX_UPSCALE_RATIO, 1.0, 0.01, 0.05),
                    |v| {
                        let (w, h) = sized(v);
                        format!("{:.0}%  ({w} x {h})", v * 100.0)
                    },
                    true,
                );
            }
            let (w, h) = sized(share(graphics.upscale_quality));
            rows.note(ui, cx, &format!("Drawn at {w} x {h}, shown at {width} x {height}."), color::FAINT());
        } else {
            // The size drawn, as a multiple of the window's. (A size named in a file from before,
            // such as 720p, is shown as the multiple it is now, and kept until the slider moves.)
            let graphics = &mut self.settings.graphics;
            let mut multiple = match graphics.internal_resolution {
                InternalResolution::Scale => graphics.internal_scale,
                InternalResolution::Auto => 1.0,
                named => named.lines().map_or(1.0, |lines| lines as f32 / height.max(1) as f32),
            };
            let before = multiple;
            page::slider_row(
                ui,
                cx,
                rows,
                "Render resolution",
                "internal_scale",
                &mut multiple,
                (0.5, sb4_settings::MAX_INTERNAL_SCALE, 0.25, 0.25),
                |v| {
                    let (w, h) = sized(v);
                    format!("{:.0}%  ({w} x {h})", v * 100.0)
                },
                true,
            );
            if multiple != before {
                graphics.internal_resolution = InternalResolution::Scale;
                graphics.internal_scale = multiple;
            }
            rows.note(ui, cx, "Above 100% the game is drawn larger than the window and shrunk to it: finer, and slower.", color::FAINT());

            let names = level_names(&MSAA_LEVELS);
            let labels: Vec<&str> = names.iter().map(String::as_str).collect();
            let current = MSAA_LEVELS.iter().position(|l| *l == graphics.msaa);
            if let Some(i) = page::choice_row(ui, cx, rows, "Anti-aliasing (MSAA)", "msaa", &labels, current, true) {
                graphics.msaa = MSAA_LEVELS[i];
            }
            let msaa = graphics.msaa;
            host.next_start(ui, cx, rows, |r| r.graphics.msaa != msaa, "Anti-aliasing changes the next time the game starts.");
        }

        let graphics = &mut self.settings.graphics;
        let mut sharpening = graphics.sharpening as f32;
        page::slider_row(ui, cx, rows, "Sharpening", "sharpening", &mut sharpening, (0.0, 100.0, 5.0, 5.0), |v| format!("{v:.0}%"), true);
        if sharpening != graphics.sharpening as f32 {
            graphics.sharpening = sharpening.round() as u32;
        }
        page::switch_row(ui, cx, rows, "Console line blending", "console_line_blend", &mut graphics.console_line_blend);
        rows.note(ui, cx, "Blends each line with the one above, as the console's own picture is: softer.", color::FAINT());

        // Frame generation, with an upscaler it goes with (it uses what the upscaler is given),
        // where a kit came with it; and the one chosen, to put it back to Off.
        let generations: Vec<FrameGeneration> =
            FrameGeneration::ALL.into_iter().filter(|g| host.kits.offers_frame_generation(*g) || *g == graphics.frame_generation).collect();
        if generations.len() > 1 && (upscaling || graphics.frame_generation != FrameGeneration::Off) {
            let labels: Vec<&str> = generations.iter().map(|g| g.label()).collect();
            let current = generations.iter().position(|g| *g == graphics.frame_generation);
            if let Some(i) = page::choice_row(ui, cx, rows, "Frame generation", "frame_generation", &labels, current, true) {
                graphics.frame_generation = generations[i];
            }
            rows.note(ui, cx, frame_generation_note(graphics, &host.kits), color::FAINT());
            let generation = graphics.frame_generation;
            host.next_start(ui, cx, rows, |r| r.graphics.frame_generation != generation, "Frame generation changes the next time the game starts.");
        }
    }

    /// The Graphics page's last rows, under their own heading: the player's own texture pack and
    /// dumping textures.
    fn texture_pack_rows(&mut self, ui: &Ui, cx: &Cx, rows: &mut Rows, host: &Host) {
        let s = cx.s;
        let graphics = &mut self.settings.graphics;
        page::switch_row(ui, cx, rows, "Texture pack", "texture_pack", &mut graphics.texture_pack);
        let folder = graphics.texture_pack_folder.as_ref().map(|f| f.display().to_string());
        let (pack_note, pack_color) = match (&folder, host.textures.pack_files) {
            (None, _) if host.textures.choose_pack.is_some() => ("No folder chosen: a pack made for the Dolphin emulator, as PNG or DDS pictures.".to_string(), color::FAINT()),
            (None, _) => ("No folder chosen: the launcher's Graphics settings choose the pack's folder.".to_string(), color::FAINT()),
            (Some(folder), Some(0)) => (format!("No tex1_ pictures found in {folder}"), color::WARN()),
            (Some(folder), Some(count)) => (format!("{count} textures in {folder}"), color::FAINT()),
            (Some(folder), None) => (folder.clone(), color::FAINT()),
        };
        rows.note(ui, cx, &pack_note, pack_color);
        // The launcher's alone: the game has no folder dialog to open.
        if let Some(choose) = host.textures.choose_pack {
            let control = rows.labeled(ui, cx, "Pack folder", true);
            let pressed = rows.keys().is_some_and(|k| k.select);
            let pick = Rect::from_min_size(control.min, vec2(190.0 * s, control.height()));
            let clear = Rect::from_min_size(pos2(pick.right() + 10.0 * s, control.top()), vec2(110.0 * s, control.height()));
            if widgets::button(ui, cx, pick, Id::new("texture_pack_folder"), "Choose Folder", Kind::Normal, true) || pressed {
                choose.set(true);
            }
            if widgets::button(ui, cx, clear, Id::new("texture_pack_clear"), "Clear", Kind::Quiet, folder.is_some()) {
                graphics.texture_pack_folder = None;
            }
        }
        // The game's alone: it reads the pack's folder again, for a pack being made. (The pack
        // switched on or off the game puts in place at once too.)
        if let Some(reload) = host.textures.reload_pack {
            let can = graphics.texture_pack && folder.is_some();
            let control = rows.labeled(ui, cx, "Pack folder", can);
            let pressed = can && rows.keys().is_some_and(|k| k.select);
            let button = Rect::from_min_size(control.min, vec2(190.0 * s, control.height()));
            if widgets::button(ui, cx, button, Id::new("texture_pack_reload"), "Read Again", Kind::Normal, can) || pressed {
                reload.set(true);
            }
        }
        page::switch_row(ui, cx, rows, "Dump textures", "dump_textures", &mut graphics.dump_textures);
        let dump_note = if graphics.dump_textures {
            format!("Each texture the game shows is written once, as a PNG, to {}", host.textures.dump_folder.display())
        } else {
            "Writes the game's textures to files, for making a texture pack.".to_string()
        };
        rows.note(ui, cx, &dump_note, color::FAINT());
    }

    /// The Graphics page's Lighting rows: path tracing, where the graphics card traces rays (see
    /// PLAN.md, "Path tracing"). Above the texture pack and dumping rows, which are for few.
    fn lighting_rows(&mut self, ui: &Ui, cx: &Cx, rows: &mut Rows, host: &Host) {
        if host.kits.ray_tracing {
            rows.space(8.0);
            rows.heading(ui, cx, "Lighting");
            let graphics = &mut self.settings.graphics;
            page::switch_row(ui, cx, rows, "Path tracing", "path_tracing", &mut graphics.path_tracing);
            rows.note(
                ui,
                cx,
                "Traces the light: shadows of the level's lights, light bouncing between surfaces, reflections. It asks a lot of the graphics card.",
                color::FAINT(),
            );
            let bounces: Vec<u8> = (1..=sb4_settings::MAX_BOUNCES).collect();
            let names: Vec<String> = bounces.iter().map(u8::to_string).collect();
            let labels: Vec<&str> = names.iter().map(String::as_str).collect();
            let current = bounces.iter().position(|b| *b == graphics.path_tracing_bounces);
            let on = graphics.path_tracing;
            if let Some(i) = page::choice_row(ui, cx, rows, "Light bounces", "path_tracing_bounces", &labels, current, on) {
                graphics.path_tracing_bounces = bounces[i];
            }
            rows.note(ui, cx, "With more, light reaches further into the shade; each one costs more time.", color::FAINT());
            if sb4_settings::profile().drop_shadow {
                page::switch_row(ui, cx, rows, "Drop shadow when jumping", "path_tracing_jump_shadow", &mut graphics.path_tracing_jump_shadow);
                rows.note(ui, cx, "In the air, Mario's shadow falls straight under him, to show where he will land.", color::FAINT());
            }
            if host.kits.dlss {
                page::switch_row(ui, cx, rows, "Ray Reconstruction", "ray_reconstruction", &mut graphics.ray_reconstruction);
                rows.note(
                    ui,
                    cx,
                    "NVIDIA's denoiser for the traced light, with DLSS as the upscaler. Off, or with another upscaler, the game's own.",
                    color::FAINT(),
                );
            }
        }
    }

    // -----------------------------------------------------------------------------------------
    // Audio
    // -----------------------------------------------------------------------------------------

    pub fn audio(&mut self, ui: &Ui, cx: &Cx, rows: &mut Rows, host: &Host) {
        let s = cx.s;
        let percent = |v: f32| format!("{:.0}%", v * 100.0);
        let volume = (0.0, 1.0, 0.01, 0.05);

        rows.heading(ui, cx, "Volume");
        let audio = &mut self.settings.audio;
        page::slider_row(
            ui,
            cx,
            rows,
            "Master volume",
            "vol_master",
            &mut audio.master_volume,
            volume,
            percent,
            true,
        );
        if offers().sound_classes {
            page::slider_row(
                ui,
                cx,
                rows,
                "Music volume",
                "vol_music",
                &mut audio.music_volume,
                volume,
                percent,
                true,
            );
            page::slider_row(
                ui,
                cx,
                rows,
                "Effects volume",
                "vol_effects",
                &mut audio.effects_volume,
                volume,
                percent,
                true,
            );
        }
        // The launcher's alone: in the game its own sound is the test, every volume acting
        // on it at once.
        if host.running.is_none() {
            let control = rows.labeled(ui, cx, "Test effects", true);
            let pressed = rows.keys().is_some_and(|k| k.select);
            let test = Rect::from_min_size(control.min, vec2(190.0 * s, control.height()));
            let has_sounds = cx.theme.sounds.count() > 0;
            if widgets::button(
                ui,
                cx,
                test,
                Id::new("test_sfx"),
                "Play a Sound",
                Kind::Normal,
                has_sounds,
            ) || (pressed && has_sounds)
            {
                cx.sfx(Sfx::Play);
            }
        }

        rows.space(8.0);
        rows.heading(ui, cx, "Output");
        let control = rows.labeled(ui, cx, "Output device", true);
        let keys = rows.keys();
        let chosen = self.settings.audio.output_device.clone();
        let mut items = vec!["System default".to_string()];
        items.extend(host.audio_devices.iter().cloned());
        let selected = if chosen.is_empty() {
            Some(0)
        } else {
            host.audio_devices
                .iter()
                .position(|d| *d == chosen)
                .map(|i| i + 1)
        };
        let label = if chosen.is_empty() {
            items[0].clone()
        } else {
            chosen
        };
        if let Some(i) = self.dropdown(
            ui,
            cx,
            control,
            Id::new("audio_device"),
            &label,
            items,
            selected,
            keys,
        ) {
            self.settings.audio.output_device = if i == 0 {
                String::new()
            } else {
                host.audio_devices[i - 1].clone()
            };
        }
        let (open, words) = host.audio_status;
        let status = if open {
            Check::Good(words.to_string())
        } else {
            Check::Warn(words.to_string())
        };
        let lines = widgets::status_lines(cx, rows.right - control.left(), &status).len();
        let strip = rows.strip(22.0 + widgets::NOTE_LINE * (lines - 1) as f32);
        widgets::status_line(
            ui,
            cx,
            Rect::from_min_max(pos2(control.left(), strip.top()), strip.max),
            &status,
        );

        // The console's sound setting, which the game reads as it starts.
        let choices = Speakers::ALL;
        let labels: Vec<&str> = choices.iter().map(|c| c.label()).collect();
        let current = choices.iter().position(|c| *c == self.settings.audio.speakers);
        if let Some(i) = page::choice_row(ui, cx, rows, "Speakers", "speakers", &labels, current, true) {
            self.settings.audio.speakers = choices[i];
        }
        rows.note(ui, cx, self.settings.audio.speakers.note(), color::FAINT());
        let now = &self.settings.audio;
        host.next_start(ui, cx, rows, |r| r.audio.speakers != now.speakers, "The speakers change the next time the game starts.");

        if offers().launcher {
            rows.space(8.0);
            rows.heading(ui, cx, "Launcher");
            let mut on = !self.settings.launcher.mute_music;
            page::switch_row(ui, cx, rows, "Launcher music", "launcher_music", &mut on);
            self.settings.launcher.mute_music = !on;
            rows.note(
                ui,
                cx,
                "Pick the track on the Music screen.",
                color::FAINT(),
            );
        }
    }

    // -----------------------------------------------------------------------------------------
    // Controls
    // -----------------------------------------------------------------------------------------

    pub fn controls(&mut self, ui: &Ui, cx: &Cx, rows: &mut Rows, host: &Host) {
        let s = cx.s;
        let full_right = rows.right;
        let wide = rows.width() > 820.0 * s;
        let test_width = (rows.width() * 0.3).min(320.0 * s);
        if wide {
            rows.right = full_right - test_width - 26.0 * s;
        }
        let top = rows.y;
        // Some of this page's labels are long: its label column is as wide as they need.
        rows.fit_labels(
            cx,
            &[
                "Invert stick pointer up and down",
                "Point by turning the gamepad",
                shake_row(),
                "Point with the touchpad",
            ],
        );

        rows.heading(ui, cx, "Button prompts");
        let styles = PromptStyle::ALL;
        let control = rows.labeled(ui, cx, "Show buttons of", true);
        let keys = rows.keys();
        let items: Vec<String> = styles.iter().map(|p| p.label().to_string()).collect();
        let current = styles.iter().position(|p| *p == self.settings.input.prompts);
        let label = self.settings.input.prompts.label().to_string();
        if let Some(i) = self.dropdown(ui, cx, control, Id::new("prompts"), &label, items, current, keys) {
            self.settings.input.prompts = styles[i];
        }
        let note = match self.settings.input.prompts {
            PromptStyle::Auto => format!("Follows what you play on. Now: {}.", cx.theme.prompts().label()),
            PromptStyle::Wii => "The game's own Wii Remote and Nunchuk pictures.".to_string(),
            PromptStyle::Vr => "A VR headset's hand controllers: the kind in use, else Touch controllers.".to_string(),
            _ => "Always these, whatever you play on.".to_string(),
        };
        rows.note(ui, cx, &note, color::DIM());
        rows.space(8.0);

        rows.heading(ui, cx, "Vibration");
        page::switch_row(ui, cx, rows, "Vibration", "rumble", &mut self.settings.input.rumble);
        let rumble = self.settings.input.rumble;
        page::slider_row(
            ui,
            cx,
            rows,
            "Strength",
            "rumble_strength",
            &mut self.settings.input.rumble_strength,
            (0.1, 1.0, 0.05, 0.1),
            |v| format!("{:.0}%", v * 100.0),
            rumble,
        );
        rows.space(8.0);

        rows.heading(ui, cx, "Wii Remote");
        page::switch_row(ui, cx, rows, "Play with a real Wii Remote", "wii_remote", &mut self.settings.input.wii_remote);
        let remote = self.settings.input.wii_remote;
        // (One that is paired and has not connected is not looked for any more.)
        let busy = host.pad.pairing().is_some_and(|p| matches!(p, Pairing::Searching | Pairing::Pairing | Pairing::Again));
        if let Some(pairing) = host.pad.pairing().filter(|_| remote) {
            let label = match pairing {
                _ if busy => "Stop Pairing",
                Pairing::Known => "Pair It Again",
                _ => "Pair a Wii Remote",
            };
            if page::action_row(ui, cx, rows, label, "wii_pair") {
                host.pad.pair(!busy, pairing == Pairing::Known);
            }
            let said = match pairing {
                Pairing::Idle => None,
                Pairing::Searching => Some("Press the red SYNC button inside the remote's battery cover."),
                Pairing::Pairing => Some("Wii Remote found. Pairing it."),
                Pairing::Paired => Some("Paired. Press any button on the remote."),
                Pairing::Connected => Some("The Wii Remote is paired and connected."),
                Pairing::Again => Some("That did not work. Press the SYNC button again."),
                Pairing::NotFound => Some("No Wii Remote was found."),
                Pairing::Known => Some("A Wii Remote is paired already: press any button on it. If it does not connect, pair it again."),
                Pairing::NoBluetooth => Some("This computer has no Bluetooth, or it is switched off."),
            };
            if let Some(said) = said {
                let failed = matches!(pairing, Pairing::Again | Pairing::NotFound | Pairing::NoBluetooth);
                rows.note(ui, cx, said, if failed { color::WARN() } else { color::DIM() });
            }
        }
        match host.pad.wii_remotes().filter(|_| remote) {
            None => rows.note(
                ui,
                cx,
                "A Wii Remote paired with this computer plays as on the console: its buttons, its own shakes and tilts, its Nunchuk and its vibration, and its pointer by how it turns, with a MotionPlus (inside the remote, or plugged into it; no sensor bar is needed). Pair it first: on Windows with the button on this page of the game's own menu, elsewhere in the system's Bluetooth settings. Then press a button on it.",
                color::DIM(),
            ),
            Some(WiiRemotes::Unreadable(why)) => rows.note(ui, cx, &format!("Wii Remotes cannot be read: {why}."), color::WARN()),
            Some(WiiRemotes::Read(remotes)) => {
                match remotes[0] {
                    // (While one is being paired, the line above says what to press.)
                    None if busy => {}
                    None => rows.note(ui, cx, "Looking for a Wii Remote. Press a button on it.", color::DIM()),
                    Some(first) => {
                        let battery = first.battery;
                        let found = if first.nunchuk { format!("Wii Remote and Nunchuk connected, battery {battery} of 4.") } else { format!("Wii Remote connected, battery {battery} of 4.") };
                        rows.note(ui, cx, &found, color::DIM());
                        let pointer = match (first.motion_plus, first.turns_point) {
                            (true, true) => "Its MotionPlus points by how the remote turns.",
                            (true, false) => "Lay the remote down still for a moment: its MotionPlus learns where it rests, then points.",
                            (false, _) => "It has no MotionPlus, so it does not point. A Wii Remote Plus has one inside; an older remote takes the MotionPlus add-on.",
                        };
                        rows.note(ui, cx, pointer, if first.motion_plus { color::DIM() } else { color::WARN() });
                    }
                }
                if sb4_settings::profile().co_star && self.settings.input.co_star == CoStar::WiiRemote {
                    match remotes[1] {
                        None => rows.note(ui, cx, "No second Wii Remote yet. Press a button on it.", color::DIM()),
                        Some(second) => rows.note(ui, cx, &format!("Second Wii Remote connected, battery {} of 4.", second.battery), color::DIM()),
                    }
                }
                if self.settings.input.players > 1 {
                    let more = remotes[1..].iter().flatten().count();
                    if more > 0 {
                        rows.note(ui, cx, &format!("Wii Remotes connected: {}.", more + remotes[0].is_some() as usize), color::DIM());
                    }
                }
            }
        }
        page::slider_row(
            ui,
            cx,
            rows,
            "Remote pointer speed",
            "wii_remote_sensitivity",
            &mut self.settings.input.wii_remote_sensitivity,
            (0.5, 2.0, 0.05, 0.1),
            |v| format!("{v:.2}x"),
            remote,
        );
        rows.space(8.0);

        // Only a game with a second player who helps (the Galaxies' Co-Star) offers one.
        if sb4_settings::profile().co_star {
            rows.heading(ui, cx, "Second player");
            let players = CoStar::ALL;
            // A list: five choices do not fit side by side on a small window.
            let items: Vec<String> = players.iter().map(|p| p.label().to_string()).collect();
            let current = players.iter().position(|p| *p == self.settings.input.co_star);
            let control = rows.labeled(ui, cx, "Co-Star Luma", true);
            let keys = rows.keys();
            let label = self.settings.input.co_star.label();
            if let Some(i) = self.dropdown(ui, cx, control, Id::new("co_star"), label, items, current, keys) {
                self.settings.input.co_star = players[i];
            }
            let note = match self.settings.input.co_star {
                CoStar::Off => "A second player points at the screen and helps Mario: holds enemies still, grabs coins, shoots Star Bits.",
                CoStar::Mouse => "The mouse points. Left click holds and grabs, right click shoots, middle click spins. Player 1 points with the right stick, or with I, J, K and L.",
                CoStar::Gamepad => "The second gamepad: a stick points, A or the right trigger holds and grabs, B or the left trigger shoots, X or Y spins.",
                CoStar::Headset => "The second player wears the headset: the right controller points, its lower button holds and grabs, its trigger shoots, its upper button or a swing spins. Player 1 plays on the computer's screen.",
                CoStar::WiiRemote => "The second Wii Remote, as on the console: it points, A holds and grabs, B shoots, a shake spins. Switch on Wii Remote above.",
            };
            rows.note(ui, cx, note, color::DIM());
            rows.space(8.0);
        }

        // A game several can play: how many do, each with a gamepad or a Wii Remote.
        let most = sb4_settings::profile().players;
        if most > 1 {
            rows.heading(ui, cx, "Players");
            let labels = &["1", "2", "3", "4"][..usize::from(most.min(4))];
            let current = usize::from(self.settings.input.players.clamp(1, most)) - 1;
            if let Some(i) = page::choice_row(ui, cx, rows, "Players on this computer", "players", labels, Some(current), true) {
                self.settings.input.players = i as u8 + 1;
            }
            let several = self.settings.input.players > 1;
            if several {
                page::switch_row(ui, cx, rows, "Player 1 on the keyboard alone", "first_on_keyboard", &mut self.settings.input.first_on_keyboard);
            }
            let note = match (several, self.settings.input.first_on_keyboard) {
                (false, _) => "With one player, every gamepad plays the same Wii Remote.",
                (true, false) => "Each gamepad or Wii Remote is a player of its own, in the order they connect. Player 1 can use the keyboard and mouse as well.",
                (true, true) => "The keyboard and mouse are player 1. Each gamepad or Wii Remote is one of the others, in the order they connect.",
            };
            rows.note(ui, cx, note, color::DIM());
            rows.space(8.0);
        }

        rows.heading(ui, cx, "Pointer and sticks");
        let sources = PointerSource::ALL;
        let labels: Vec<&str> = sources.iter().map(|p| p.label()).collect();
        let current = sources
            .iter()
            .position(|p| *p == self.settings.input.pointer_source);
        if let Some(i) =
            page::choice_row(ui, cx, rows, "Pointer", "pointer_source", &labels, current, true)
        {
            self.settings.input.pointer_source = sources[i];
        }
        let input = &mut self.settings.input;
        page::slider_row(
            ui,
            cx,
            rows,
            "Stick pointer speed",
            "pointer_speed",
            &mut input.pointer_sensitivity,
            (0.1, 5.0, 0.05, 0.1),
            |v| format!("{v:.2}x"),
            input.pointer_source != PointerSource::Mouse,
        );
        let percent = |v: f32| format!("{:.0}%", v * 100.0);
        page::slider_row(
            ui,
            cx,
            rows,
            "Stick deadzone",
            "stick_deadzone",
            &mut input.stick_deadzone,
            (0.0, 0.9, 0.01, 0.05),
            percent,
            true,
        );
        let right_stick = input.pointer_source != PointerSource::Mouse;
        page::slider_row(
            ui,
            cx,
            rows,
            "Pointer stick deadzone",
            "pointer_deadzone",
            &mut input.pointer_deadzone,
            (0.0, 0.9, 0.01, 0.05),
            percent,
            right_stick,
        );
        page::switch_row(ui, cx, rows, "Invert stick pointer up and down", "invert_pointer", &mut input.invert_pointer);
        page::slider_row(
            ui,
            cx,
            rows,
            "Trigger threshold",
            "trigger_threshold",
            &mut input.trigger_threshold,
            (0.05, 0.95, 0.01, 0.05),
            percent,
            true,
        );

        if wide {
            // Live stick test, to the right of the sliders.
            let test = Rect::from_min_size(
                pos2(full_right - test_width, top),
                vec2(test_width, rows.y - top - 8.0 * s),
            );
            self.stick_test(ui, cx, test, host);
            rows.right = full_right;
        }

        rows.space(8.0);
        rows.heading(ui, cx, "Motion and touchpad");
        let input = &mut self.settings.input;
        page::switch_row(ui, cx, rows, "Point by turning the gamepad", "motion_pointer", &mut input.motion_pointer);
        page::slider_row(
            ui,
            cx,
            rows,
            "Turning speed",
            "motion_speed",
            &mut input.motion_speed,
            (0.25, 4.0, 0.05, 0.25),
            |v| format!("{v:.2}x"),
            input.motion_pointer,
        );
        page::switch_row(ui, cx, rows, "Point with the touchpad", "touchpad_pointer", &mut input.touchpad_pointer);
        page::switch_row(ui, cx, rows, shake_row(), "motion_shake", &mut input.motion_shake);
        let tilts = sb4_settings::profile().tilts;
        if tilts || host.wheel {
            page::switch_row(ui, cx, rows, "Tilt the gamepad to steer", "motion_tilt", &mut input.motion_tilt);
        }
        if host.wheel {
            page::switch_row(ui, cx, rows, "Hold the Wii Remote sideways (wheel)", "held_sideways", &mut input.held_sideways);
        }
        if sb4_settings::profile().classic.is_some() {
            page::switch_row(ui, cx, rows, "Gamepads are Classic Controllers", "classic_controller", &mut input.classic_controller);
            if input.classic_controller {
                rows.note(ui, cx, "The game sees a Classic Controller, button for button: the gamepad's own buttons below do not count.", color::DIM());
            }
        }
        rows.note(
            ui,
            cx,
            if sb4_settings::profile().stick_tilts {
                "Turned off, a shake is only the button's. The sensors are PlayStation and Switch pads'; an Xbox pad has none. The right stick tilts the Wii Remote with any gamepad, in the levels with lifts or lights that follow it."
            } else if !tilts {
                "PlayStation and Switch pads. The pointer follows the gamepad while it points."
            } else {
                "PlayStation and Switch pads. The pointer follows the gamepad while it points; clicking the right stick brings it back to the middle. Tilting steers the Star Ball and Fluzzard, level as the gamepad is held when each starts. In a headset, turning the right controller steers them the same way."
            },
            color::DIM(),
        );

        rows.space(8.0);
        rows.heading(ui, cx, "Bindings");
        rows.note(ui, cx, "Each action takes two inputs on each device: either one does it.", color::DIM());
        rows.note(ui, cx, "Choose one, then press the key or button to use. Right-click one to clear it.", color::DIM());
        rows.space(4.0);

        // Column headings: the keyboard's two columns, then the gamepad's two.
        let strip = rows.strip(24.0);
        let gap = 5.0 * s;
        // The action column is as wide as its longest name and the Wii control after it (the
        // rows are 40 tall, the icon 0.62 of that), so the four binding columns get the rest:
        // "L Stick Right" and "R Stick Click" are their longest, and need the room.
        let widest_action = sb4_settings::profile()
            .actions()
            .map(|a| cx.theme.measure(Face::Body, a.does(), TEXT * s))
            .fold(0.0, f32::max);
        let label_width = (widest_action + 40.0 * s * 0.62 + 7.0 * s).min(strip.width() * 0.25);
        let column = (strip.width() - label_width - gap * 5.0) * 0.25;
        let column_x = |i: usize| strip.left() + label_width + gap + i as f32 * (column + gap) + if i >= 2 { gap } else { 0.0 };
        // The gamepad's inputs are named as the prompts name them: by the kind the prompt
        // setting fixes, else by the pad that is connected.
        let kind = match cx.theme.prompts() {
            sb4_settings::Prompts::Gamepad(kind) => kind,
            _ => host.pad.kind(),
        };
        let pad_heading = format!("Gamepad ({})", kind.label());
        for (x, text) in [(strip.left(), "Action"), (column_x(0), "Keyboard and mouse"), (column_x(2), pad_heading.as_str())] {
            cx.theme.text(
                ui.painter(),
                Face::Body,
                pos2(x, strip.center().y),
                Align2::LEFT_CENTER,
                text,
                SMALL * s,
                color::FAINT(),
            );
        }

        let threshold = self.settings.input.trigger_threshold;
        for action in sb4_settings::profile().actions() {
            let strip = rows.row(ui, cx, 40.0);
            rows.y -= 2.0 * s;
            let keys = rows.keys();
            if let Some(k) = keys {
                let column = (*self.bind_column as i32 + i32::from(k.right) - i32::from(k.left)).clamp(0, 3) as usize;
                if column != *self.bind_column {
                    *self.bind_column = column;
                    cx.sfx(Sfx::Hover);
                }
            }
            // What it does, and at the end the Wii control it is, as the game pictures it.
            let icon = strip.height() * 0.62;
            let drawn = cx.theme.icon(
                ui.painter(),
                Wii::of(action).glyph(),
                Rect::from_center_size(pos2(strip.left() + label_width - icon * 0.5, strip.center().y), vec2(icon, icon)),
                Color32::WHITE,
            );
            let label_room = drawn.map_or(label_width, |r| r.left() - strip.left()) - 6.0 * s;
            widgets::left_text(
                ui,
                cx,
                Rect::from_min_size(strip.min, vec2(label_room.max(10.0), strip.height())),
                action.does(),
                TEXT * s,
                color::TEXT(),
            );
            let listening = match &*self.capture {
                Some(c) if c.action == action && !c.fast_forward => Some((c.kind, c.slot)),
                _ => None,
            };
            let pressed = keys.is_some_and(|k| k.select);
            for (i, (device, slot)) in [
                (CaptureKind::Keyboard, Slot::Main),
                (CaptureKind::Keyboard, Slot::Alt),
                (CaptureKind::Gamepad, Slot::Main),
                (CaptureKind::Gamepad, Slot::Alt),
            ]
            .into_iter()
            .enumerate()
            {
                let rect = Rect::from_min_size(pos2(column_x(i), strip.top()), vec2(column, strip.height()));
                // With the keys on this row, the chosen column is marked by the game's arrow.
                let chosen = keys.is_some() && *self.bind_column == i;
                let (label, held) = match device {
                    CaptureKind::Keyboard => {
                        let bind = self.settings.input.keyboard.slot(action, slot);
                        (bind.map(|b| b.label()).unwrap_or_default(), bind.is_some_and(|b| host.held.contains(&b)))
                    }
                    CaptureKind::Gamepad => {
                        let bind = self.settings.input.gamepad.slot(action, slot);
                        (bind.map(|b| b.label_for(kind)).unwrap_or_default(), bind.is_some_and(|b| host.pad.is_held(b, threshold)))
                    }
                };
                let state = if listening == Some((device, slot)) {
                    BindState::Listening
                } else if held {
                    BindState::Held
                } else {
                    BindState::Idle
                };
                let id = Id::new(("bind", action, i));
                // An empty alternate is an empty field: only a main binding says "Not bound".
                let empty = if slot == Slot::Main { "Not bound" } else { "" };
                let (clicked, cleared) = widgets::bind_button(ui, cx, rect, id, &label, empty, state);
                if chosen {
                    cx.theme.pic(
                        ui.painter(),
                        Pic::Arrow,
                        Rect::from_center_size(
                            pos2(rect.right() - 10.0 * s, strip.center().y),
                            vec2(strip.height() * 0.3, strip.height() * 0.46),
                        ),
                        color::ACCENT(),
                        false,
                    );
                }
                if clicked || (pressed && chosen) {
                    if pressed {
                        cx.sfx(Sfx::Select);
                    }
                    self.start_capture(device, action, slot, cx.time);
                } else if cleared {
                    match device {
                        CaptureKind::Keyboard => self.settings.input.keyboard.set_slot(action, slot, None),
                        CaptureKind::Gamepad => self.settings.input.gamepad.set_slot(action, slot, None),
                    }
                }
            }
        }

        // An action nothing does is said so, not left to be found out in the game. (One that
        // does nothing there may stay unbound.)
        let input = &self.settings.input;
        let game = sb4_settings::profile();
        let missing = |unbound: &dyn Fn(Action) -> bool| -> Vec<&'static str> {
            game.actions().filter(|a| !game.idle.contains(a) && unbound(*a)).map(|a| a.does()).collect()
        };
        for (device, names) in [
            ("keyboard and mouse", missing(&|a| input.keyboard.shown(a).is_none())),
            ("gamepad", missing(&|a| input.gamepad.shown(a).is_none())),
        ] {
            if !names.is_empty() {
                let names: Vec<_> = names.iter().map(|name| cx.theme.say(name)).collect();
                rows.note(ui, cx, &format!("Nothing on the {device} does: {}", names.join(", ")), color::WARN());
            }
        }

        rows.space(8.0);
        // The gamepad's bottom and right buttons swapped, under the gamepad's columns.
        let swap_strip = rows.row(ui, cx, ROW);
        let swap = Rect::from_min_size(pos2(column_x(2), swap_strip.top()), vec2(column * 2.0 + gap, swap_strip.height()));
        if widgets::button(ui, cx, swap, Id::new("swap_ab"), "Swap A and B", Kind::Quiet, true) || rows.keys().is_some_and(|k| k.select) {
            sb4_settings::swap_face_buttons(&mut self.settings.input.gamepad);
            // (One input does one thing: fast forward gives way where a binding now has its.)
            self.settings.input.keep_fast_forward_apart();
        }
        let strip = rows.row(ui, cx, ROW);
        let keys = rows.keys();
        if let Some(k) = keys {
            if k.left || k.right {
                *self.bind_column = if k.right { 2 } else { 0 };
            }
        }
        let pressed = keys.is_some_and(|k| k.select);
        let reset_keys =
            Rect::from_min_size(pos2(column_x(0), strip.top()), vec2(column * 2.0 + gap, strip.height()));
        if widgets::button(
            ui,
            cx,
            reset_keys,
            Id::new("reset_keys"),
            "Reset Keyboard and Mouse",
            Kind::Quiet,
            true,
        ) || (pressed && *self.bind_column < 2)
        {
            self.settings.input.keyboard = sb4_settings::Bindings::default();
            self.settings.input.keep_fast_forward_apart();
        }
        let reset_pad =
            Rect::from_min_size(pos2(column_x(2), strip.top()), vec2(column * 2.0 + gap, strip.height()));
        if widgets::button(
            ui,
            cx,
            reset_pad,
            Id::new("reset_pad"),
            "Reset Gamepad",
            Kind::Quiet,
            true,
        ) || (pressed && *self.bind_column >= 2)
        {
            self.settings.input.gamepad = sb4_settings::Bindings::default();
            self.settings.input.keep_fast_forward_apart();
        }

        if !wide {
            rows.space(8.0);
            let test = rows.strip(260.0);
            self.stick_test(ui, cx, test, host);
        }
    }

    /// Shows the connected gamepad's sticks moving over their deadzones.
    fn stick_test(&self, ui: &Ui, cx: &Cx, rect: Rect, host: &Host) {
        let s = cx.s;
        let painter = ui.painter();
        let title = Rect::from_min_size(rect.min, vec2(rect.width(), 34.0 * s));
        widgets::heading(ui, cx, title, "Gamepad");
        let name = host.pad.name();
        let check = match &name {
            Some(name) => Check::Good(name.clone()),
            None => Check::Note("No gamepad connected".into()),
        };
        let lines = widgets::status_lines(cx, rect.width(), &check).len();
        let line = Rect::from_min_size(
            pos2(rect.left(), title.bottom() + 8.0 * s),
            vec2(rect.width(), (22.0 + widgets::NOTE_LINE * (lines - 1) as f32) * s),
        );
        widgets::status_line(ui, cx, line, &check);

        let input = &self.settings.input;
        let area = Rect::from_min_max(pos2(rect.left(), line.bottom() + 12.0 * s), rect.max);
        let radius = (area.width() * 0.22).min(area.height() * 0.36).max(10.0);
        for (i, (label, deadzone)) in [
            ("Left stick", input.stick_deadzone),
            ("Right stick", input.pointer_deadzone),
        ]
        .into_iter()
        .enumerate()
        {
            let centre = pos2(
                area.left() + area.width() * (0.26 + 0.48 * i as f32),
                area.top() + radius + 4.0 * s,
            );
            // The stick's reach is the game's system window drawn round, its deadzone a round
            // name plate; the stick itself is the game's power star.
            let reach = Rect::from_center_size(centre, egui::Vec2::splat(radius * 2.0));
            let mut ring = cx.panel_style();
            ring.corner = radius;
            ring.shadow_offset = vec2(3.0, 3.0) * s;
            cx.theme.game_box(painter, reach, ring);
            let dead = (radius * deadzone).max(2.0 * s);
            cx.theme.game_box(
                painter,
                Rect::from_center_size(centre, egui::Vec2::splat(dead * 2.0)),
                cx.plate_style(fade(color::ACCENT(), 0.3), dead),
            );
            let (x, y) = host.pad.stick(i == 0);
            let live = (x * x + y * y).sqrt() > deadzone;
            let star = Rect::from_center_size(
                centre + vec2(x, -y) * radius,
                egui::Vec2::splat(26.0 * s),
            );
            let tint = if name.is_none() {
                fade(Color32::WHITE, 0.4)
            } else if live {
                Color32::WHITE
            } else {
                Color32::from_gray(200)
            };
            if cx
                .theme
                .pic(painter, Pic::PowerStar, star, tint, false)
                .is_none()
            {
                cx.theme.pic(painter, Pic::Sparkle, star, tint, false);
            }
            cx.theme.text(
                painter,
                Face::Body,
                pos2(centre.x, centre.y + radius + 8.0 * s),
                Align2::CENTER_TOP,
                label,
                SMALL * s,
                color::DIM(),
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// HDR: the brightness settings, and the calibration screen
// ---------------------------------------------------------------------------------------------

/// What the system says of the HDR of the screen `display` is on: the chosen monitor, found by
/// what it is rather than by its device name, which the system may have given another screen since
/// the settings were written. Asked at most once a second.
fn hdr_screen(known: Option<Option<crate::hdr::Screen>>, display: &DisplaySettings, monitors: &[Monitor]) -> Option<crate::hdr::Screen> {
    if let Some(screen) = known {
        return screen;
    }
    let device = monitors.get(monitor_index(display, monitors)).map_or(display.monitor_name.as_str(), |m| m.device.as_str());
    crate::hdr::cached(device)
}

/// What to say where paper white is brighter than max brightness, which nothing passes.
fn over_the_peak(display: &DisplaySettings, screen: Option<crate::hdr::Screen>) -> Option<&'static str> {
    let peak = display.max_brightness(screen.and_then(|s| s.peak));
    let paper = display.paper_white(screen.and_then(|s| s.sdr_white));
    (paper > peak).then_some("Paper white is over the max brightness: the HUD and menus are shown at the max brightness.")
}

/// HDR's brightness settings as slider rows, those `which` says, in this order: max
/// brightness, paper white, midpoint, highlights, saturation. Their ids start with `id`, so the
/// Display page's and the calibration's are told apart. Max brightness and paper white have
/// "automatic" one step under their lowest: the screen's own peak and the brightness the system
/// shows its own windows at, from `screen`; the first step up from automatic is to that value.
#[allow(clippy::too_many_arguments)]
fn hdr_sliders(ui: &Ui, cx: &Cx, rows: &mut Rows, id: &str, display: &mut DisplaySettings, screen: Option<crate::hdr::Screen>, enabled: bool, which: [bool; 5]) {
    // (A setting is written only when its slider was moved: a number put in the file by hand
    // stays as it is until then.)
    let keyed = !ui.input(|i| i.pointer.any_down());
    let automatic = |rows: &mut Rows, label: &str, key: &str, stored: &mut u32, (lowest, highest): (u32, u32), (step, key_step): (f32, f32), auto: f32| {
        let lowest = lowest as f32;
        let was = if *stored == 0 { lowest - key_step } else { *stored as f32 };
        let mut v = was;
        let text = |v: f32| if v < lowest { format!("Automatic ({auto:.0} nits)") } else { format!("{v:.0} nits") };
        page::slider_row(ui, cx, rows, label, &format!("{id}_{key}"), &mut v, (lowest - key_step, highest as f32, step, key_step), text, enabled);
        if v != was {
            *stored = if v < lowest - key_step / 2.0 {
                0
            } else if keyed && *stored == 0 && v == lowest {
                // One step up from automatic with the keys: what automatic was.
                ((auto / 10.0).round() as u32 * 10).clamp(lowest as u32, highest)
            } else {
                ((v / 10.0).round() as u32 * 10).clamp(lowest as u32, highest)
            };
        }
    };
    if which[0] {
        let auto = display.max_brightness(screen.and_then(|s| s.peak));
        automatic(rows, "Max brightness", "peak", &mut display.hdr_peak, HDR_PEAK, (10.0, 50.0), auto);
    }
    if which[1] {
        let auto = display.paper_white(screen.and_then(|s| s.sdr_white));
        automatic(rows, "Paper white", "paper", &mut display.hdr_paper_white, HDR_PAPER_WHITE, (10.0, 10.0), auto);
    }
    let plain = |rows: &mut Rows, label: &str, key: &str, stored: &mut u32, (lowest, highest): (u32, u32), step: f32, text: &dyn Fn(f32) -> String| {
        let was = *stored as f32;
        let mut v = was;
        page::slider_row(ui, cx, rows, label, &format!("{id}_{key}"), &mut v, (lowest as f32, highest as f32, step, step), text, enabled);
        if v != was {
            *stored = ((v / step).round() * step).clamp(lowest as f32, highest as f32) as u32;
        }
    };
    if which[2] {
        // "Automatic" one step under the lowest too: the world's white as bright as paper white.
        let paper = display.paper_white(screen.and_then(|s| s.sdr_white)).min(display.max_brightness(screen.and_then(|s| s.peak)));
        let auto = display.midpoint(paper) * 100.0;
        let (lowest, highest, step) = (HDR_MIDPOINT.0 as f32, HDR_MIDPOINT.1 as f32, 5.0);
        let stored = &mut display.hdr_midpoint;
        let was = if *stored == 0 { lowest - step } else { *stored as f32 };
        let mut v = was;
        let text = |v: f32| if v < lowest { format!("Automatic ({:.2})", auto / 100.0) } else { format!("{:.2}", v / 100.0) };
        page::slider_row(ui, cx, rows, "Midpoint", &format!("{id}_midpoint"), &mut v, (lowest - step, highest, step, step), text, enabled);
        if v != was {
            *stored = if v < lowest - step / 2.0 {
                0
            } else if keyed && *stored == 0 && v == lowest {
                // One step up from automatic with the keys: what automatic was.
                ((auto / step).round() * step).clamp(lowest, highest) as u32
            } else {
                ((v / step).round() * step).clamp(lowest, highest) as u32
            };
        }
    }
    if which[3] {
        plain(rows, "Highlights", "highlights", &mut display.hdr_highlights, HDR_HIGHLIGHTS, 5.0, &|v| {
            if v < 0.5 { "Off".into() } else { format!("{v:.0}%") }
        });
    }
    if which[4] {
        plain(rows, "Saturation", "saturation", &mut display.hdr_saturation, HDR_SATURATION, 5.0, &|v| {
            if v < 0.5 { "As the game".into() } else { format!("{v:.0}%") }
        });
    }
}

const CALIBRATION: &str = "hdr_calibration";
const CALIBRATION_REQUEST: &str = "hdr_calibration_request";
const CALIBRATION_PATCHES: &str = "hdr_calibration_patches";

/// What the HDR calibration keeps between frames (in egui's memory, so the programs showing
/// the settings keep nothing for it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Calibration {
    open: bool,
    /// The step shown (see [`STEPS`]).
    step: usize,
    /// The row the keys are on: the step's settings, then its buttons.
    row: usize,
    /// On the buttons' row, the button the keys are on: Back, Reset, Next (or Done).
    button: usize,
    /// The last step shows the picture as without HDR beside it.
    compare: bool,
    /// The game was started to show it and nothing else.
    alone: bool,
}

/// The calibration's steps: their headings, and how many settings rows each has.
const STEPS: [(&str, usize); 4] = [
    ("Step 1 of 4: Max Brightness", 1),
    ("Step 2 of 4: Paper White", 1),
    ("Step 3 of 4: Shadows", 1),
    ("Step 4 of 4: The World", 5),
];

/// The buttons under each step, by the keys' order.
const BACK: usize = 0;
const RESET: usize = 1;
const NEXT: usize = 2;

fn calibration(ctx: &egui::Context) -> Calibration {
    ctx.data(|d| d.get_temp(Id::new(CALIBRATION))).unwrap_or_default()
}

/// Whether the HDR calibration is open: it has the keys then.
pub fn calibrating(ctx: &egui::Context) -> bool {
    calibration(ctx).open
}

/// Opens the HDR calibration over the settings screen; `alone` when the game was started to
/// show it and nothing else.
pub fn open_calibration(ctx: &egui::Context, alone: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::new(CALIBRATION), Calibration { open: true, button: NEXT, alone, ..Calibration::default() }));
}

/// Puts the open HDR calibration on step `step` (from 0), with the picture as without HDR
/// beside it or not: for what goes through every screen (the tests).
pub fn calibration_at(ctx: &egui::Context, step: usize, compare: bool) {
    let state = calibration(ctx);
    if state.open {
        let step = step.min(STEPS.len() - 1);
        ctx.data_mut(|d| d.insert_temp(Id::new(CALIBRATION), Calibration { step, row: 0, button: NEXT, compare, ..state }));
    }
}

/// Closes the HDR calibration, if it is open: for when the screen it is on is closed.
pub fn close_calibration(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove_temp::<Calibration>(Id::new(CALIBRATION));
        d.remove_temp::<Vec<HdrPatch>>(Id::new(CALIBRATION_PATCHES));
    });
}

/// In the launcher: whether the Display page's Calibrate HDR button was pressed since this was
/// last asked. The launcher's own window is not HDR, so it has the game show the calibration.
pub fn take_calibration_request(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| d.remove_temp::<bool>(Id::new(CALIBRATION_REQUEST))).unwrap_or(false)
}

/// A test patch of the HDR calibration, for the program that shows the page in HDR: inside
/// `rect` (in the page's points) the page's own brightness, from black to white, stands for a
/// level between the two `levels`: nits, or with `signal` values of the game's own signal
/// (1 = white) shown as the game's picture is. With `compare`, the levels mean nothing: inside
/// `rect` the game's picture is shown as it is without HDR (all of it as its interface is, white
/// at paper white), beside the rest in HDR.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HdrPatch {
    pub rect: Rect,
    pub levels: [f32; 2],
    pub signal: bool,
    pub compare: bool,
}

/// The test patches the calibration drew this frame (none while it is closed).
pub fn take_patches(ctx: &egui::Context) -> Vec<HdrPatch> {
    ctx.data_mut(|d| d.remove_temp::<Vec<HdrPatch>>(Id::new(CALIBRATION_PATCHES))).unwrap_or_default()
}

/// The shadows test's stars, as signal values (1 = white), shown as the world is: from a
/// thirteen-thousandth of white's light to a hundred-and-thirtieth. On a screen that shows the
/// console's darks, all can be seen against black, the first only just.
const SHADOW_STARS: [f32; 5] = [0.02, 0.035, 0.05, 0.075, 0.11];
/// The shadows patch's level for the page's white: the brightest star's, and a little over.
const SHADOW_TOP: f32 = 0.12;

/// The Shadows row (HDR's `hdr_black_level`), its id starting with `id`.
fn shadows_row(ui: &Ui, cx: &Cx, rows: &mut Rows, id: &str, display: &mut DisplaySettings, enabled: bool) {
    let (lowest, highest) = HDR_BLACK_LEVEL;
    let mut v = display.hdr_black_level as f32;
    let text = |v: f32| if v.abs() < 0.5 { "As the game".to_string() } else { format!("{v:+.0}") };
    page::slider_row(ui, cx, rows, "Shadows", &format!("{id}_shadows"), &mut v, (lowest as f32, highest as f32, 5.0, 5.0), text, enabled);
    if v != display.hdr_black_level as f32 {
        display.hdr_black_level = ((v / 5.0).round() * 5.0).clamp(lowest as f32, highest as f32) as i32;
    }
}

/// The Glow strength row, its id starting with `id`.
fn glow_row(ui: &Ui, cx: &Cx, rows: &mut Rows, id: &str, display: &mut DisplaySettings) {
    let mut glow = display.hdr_glow as f32;
    page::slider_row(ui, cx, rows, "Glow strength", id, &mut glow, (HDR_GLOW.0 as f32, HDR_GLOW.1 as f32, 10.0, 10.0), |v| format!("{v:.0}%"), true);
    if glow != display.hdr_glow as f32 {
        display.hdr_glow = glow.round() as u32;
    }
}

/// What the system says of the screen, for the calibration: the numbers the automatic settings
/// come from.
fn screen_says(screen: Option<crate::hdr::Screen>) -> String {
    let nits = |n: Option<f32>| n.map_or("?".to_string(), |n| format!("{n:.0} nits"));
    if cfg!(target_os = "macos") {
        // A Mac says no nits, only how many times the white of its own windows the screen shows
        // (see `hdr::edr_screen`).
        return match screen.and_then(|s| s.peak) {
            Some(peak) => format!("macOS says: the screen shows up to {:.1} times the white of its own windows now.", peak / crate::hdr::EDR_WHITE),
            None => "macOS did not say what this screen can show.".into(),
        };
    }
    let Some(screen) = screen else {
        return "Windows did not say what this screen can show.".into();
    };
    format!(
        "Windows says: brightest {}, over the whole screen {}, its own windows' white {}.",
        nits(screen.peak),
        nits(screen.full_frame),
        nits(screen.sdr_white)
    )
}

/// Puts the settings of calibration step `step` back to their defaults.
fn reset_step(display: &mut DisplaySettings, step: usize) {
    let d = DisplaySettings::default();
    match step {
        0 => display.hdr_peak = d.hdr_peak,
        1 => display.hdr_paper_white = d.hdr_paper_white,
        2 => display.hdr_black_level = d.hdr_black_level,
        _ => {
            display.hdr_midpoint = d.hdr_midpoint;
            display.hdr_highlights = d.hdr_highlights;
            display.hdr_saturation = d.hdr_saturation;
            display.hdr_glow = d.hdr_glow;
        }
    }
}

/// The HDR calibration, when open: a panel down the left of `below`, beside the game's own
/// picture, in four steps, each with its settings and a test picture made of the game's star.
/// The keys are its own while it is open (`cx.nav`): up and down through the rows, Back to the
/// step before. Returns, when it is closed, whether the game was started for it alone.
///
/// 1. Max brightness: a box as bright as an HDR signal can say (brighter than any screen goes)
///    with a star as bright as the setting. While the setting is above what the screen can
///    show, box and star are the same brightest white and the star cannot be seen. Beside it,
///    what the system says the screen shows.
/// 2. Paper white: a box of the interface's white, beside one of the system's own white.
/// 3. Shadows: stars from very dark to dark grey on the world's black, shown as the world is.
/// 4. The world: midpoint, highlights, saturation and glow, seen on the game's picture, with
///    the picture as without HDR beside it to compare.
///
/// `active` says the picture is being shown in HDR; where it is not, the test pictures mean
/// nothing, and the screen says why instead of what to do with them. `host`'s screen and
/// monitors say which screen that is.
pub fn draw_calibration(ctx: &egui::Context, cx: &Cx, below: Rect, display: &mut DisplaySettings, host: &Host, active: bool) -> Option<bool> {
    let mut state = calibration(ctx);
    if !state.open {
        return None;
    }
    let nav = cx.nav;
    let count = STEPS[state.step].1;
    // The buttons' row is the last; up and down go through the rows, left and right through
    // the buttons there.
    if nav.up && state.row > 0 {
        state.row -= 1;
        cx.sfx(Sfx::Hover);
    }
    if nav.down && state.row < count {
        state.row += 1;
        state.button = NEXT;
        cx.sfx(Sfx::Hover);
    }
    let on_buttons = state.row == count;
    if on_buttons && nav.left && state.button > BACK {
        state.button -= 1;
        cx.sfx(Sfx::Hover);
    }
    if on_buttons && nav.right && state.button < NEXT {
        state.button += 1;
        cx.sfx(Sfx::Hover);
    }
    let mut pressed = (on_buttons && nav.select).then_some(state.button);
    if nav.back {
        pressed = Some(BACK);
    }
    let screen = hdr_screen(host.screen, display, host.monitors);
    let not_shown = crate::hdr::why_not(screen).unwrap_or("The picture is not being shown in HDR: the test pictures are not at their true brightness.");
    let s = cx.s;
    let mut patches: Vec<HdrPatch> = Vec::new();
    let step = state.step;
    let last = step + 1 == STEPS.len();
    page::overlay(ctx, cx, CALIBRATION, below, 0.0, |ui| {
        // Down the left, so the game's picture is seen beside it.
        let margin = 24.0 * s;
        let width = (below.width() * 0.42).clamp(540.0 * s, 760.0 * s).min(below.width() - 2.0 * margin);
        let rect = Rect::from_min_max(pos2(below.left() + margin, below.top() + margin), pos2(below.left() + margin + width, below.bottom() - margin));
        // The settings pages' own window, so the rows in it look as they do there.
        widgets::panel(ui, cx, rect);
        widgets::panel_title(ui, cx, rect, "HDR Calibration");
        let inner = rect.shrink2(vec2(32.0 * s, 0.0));
        let buttons_top = rect.bottom() - 84.0 * s;
        let area = Rect::from_min_max(pos2(inner.left(), rect.top() + 78.0 * s), pos2(inner.right(), buttons_top - 12.0 * s));
        let mut rows = Rows::new(area, s).with_focus((state.row < count).then_some(state.row), nav);
        rows.fit_labels(cx, &["Max brightness", "Paper white", "Glow strength", "Compare"]);
        rows.heading(ui, cx, STEPS[step].0);
        if !active {
            rows.note(ui, cx, not_shown, color::WARN());
        }
        match step {
            0 => {
                hdr_sliders(ui, cx, &mut rows, "calibration", display, screen, true, [true, false, false, false, false]);
                rows.note(ui, cx, "Raise it until the star in the bright box cannot be seen, then lower it until it just can.", color::DIM());
                rows.note(ui, cx, &screen_says(screen), color::FAINT());
            }
            1 => {
                hdr_sliders(ui, cx, &mut rows, "calibration", display, screen, true, [false, true, false, false, false]);
                match over_the_peak(display, screen) {
                    Some(over) => rows.note(ui, cx, over, color::WARN()),
                    None if cfg!(target_os = "macos") => rows.note(ui, cx, "How bright the HUD, menus and text are: the left box. Automatic is as bright as macOS shows its own windows (the right box). With the midpoint automatic, the world's white follows it.", color::DIM()),
                    None => rows.note(ui, cx, "How bright the HUD, menus and text are: the left box. Automatic is as bright as Windows shows its own windows (the right box). With the midpoint automatic, the world's white follows it.", color::DIM()),
                }
            }
            2 => {
                shadows_row(ui, cx, &mut rows, "calibration", display, true);
                rows.note(ui, cx, "All five stars should be seen against the black, the first only just. Raise the shadows if some cannot be seen; lower them if the first is plain to see.", color::DIM());
            }
            _ => {
                hdr_sliders(ui, cx, &mut rows, "calibration", display, screen, true, [false, false, true, true, true]);
                glow_row(ui, cx, &mut rows, "calibration_glow", display);
                page::switch_row(ui, cx, &mut rows, "Compare", "calibration_compare", &mut state.compare);
                rows.note(ui, cx, "Seen on the game's own picture. The midpoint is how bright the world is (automatic: its white at paper white); highlights raise its brightest colours past white; saturation gives it more colour; glow is the light it adds. Compare shows the picture as without HDR on the left.", color::DIM());
            }
        }
        // The test picture, under the rows: the box, and the star (or stars) in it.
        let room = Rect::from_min_max(pos2(inner.left(), rows.y + 12.0 * s), pos2(inner.right(), area.bottom()));
        let painter = ui.painter();
        let star = |painter: &egui::Painter, at: Rect, tint: Color32| {
            if cx.theme.pic(painter, Pic::PowerStar, at, tint, false).is_none() {
                cx.theme.pic(painter, Pic::Sparkle, at, tint, false);
            }
        };
        if step < 3 && room.height() > 60.0 * s {
            let height = room.height().min(room.width() * 0.55);
            let patch = Rect::from_min_size(room.min, vec2(room.width(), height));
            cx.theme.outline(painter, patch.expand(2.0 * s), (2.0 * s).max(1.0), color::CHOSEN());
            let size = vec2(height * 0.6, height * 0.6);
            match step {
                // The box at the top of the signal, the star (black on the page) at the setting.
                0 => {
                    cx.theme.fill(painter, patch, Color32::WHITE);
                    star(painter, Rect::from_center_size(patch.center(), size), Color32::BLACK);
                    let peak = display.max_brightness(screen.and_then(|s| s.peak));
                    patches.push(HdrPatch { rect: patch, levels: [peak, 10_000.0], signal: false, compare: false });
                }
                // The interface's white, and beside it the system's own (where it says).
                1 => {
                    cx.theme.fill(painter, patch, Color32::WHITE);
                    if let Some(white) = screen.and_then(|s| s.sdr_white) {
                        let right = Rect::from_min_max(pos2(patch.center().x, patch.top()), patch.max);
                        patches.push(HdrPatch { rect: right, levels: [0.0, white], signal: false, compare: false });
                        painter.line_segment([pos2(right.left(), right.top()), pos2(right.left(), right.bottom())], egui::Stroke::new((2.0 * s).max(1.0), color::CHOSEN()));
                    }
                }
                // Black, with the stars from the darkest up, each at its level of the patch's.
                _ => {
                    cx.theme.fill(painter, patch, Color32::BLACK);
                    let each = patch.width() / SHADOW_STARS.len() as f32;
                    let side = (each * 0.8).min(height * 0.6);
                    for (i, level) in SHADOW_STARS.iter().enumerate() {
                        let at = pos2(patch.left() + each * (i as f32 + 0.5), patch.center().y);
                        let grey = (level / SHADOW_TOP * 255.0).round() as u8;
                        star(painter, Rect::from_center_size(at, vec2(side, side)), Color32::from_gray(grey));
                    }
                    patches.push(HdrPatch { rect: patch, levels: [0.0, SHADOW_TOP], signal: true, compare: false });
                }
            }
        }
        // To compare: the left half of the picture beside the panel as without HDR, the right
        // as it is, each named at the top.
        if step == 3 && state.compare {
            let view = Rect::from_min_max(pos2(rect.right() + margin, below.top()), below.max);
            if view.width() > 120.0 * s {
                let left = Rect::from_min_max(view.min, pos2(view.center().x, view.bottom()));
                patches.push(HdrPatch { rect: left, levels: [0.0, 0.0], signal: false, compare: true });
                painter.line_segment([pos2(view.center().x, view.top()), pos2(view.center().x, view.bottom())], egui::Stroke::new((2.0 * s).max(1.0), Color32::WHITE));
                for (text, x) in [("Without HDR", left.center().x), ("HDR", view.center().x + view.width() / 4.0)] {
                    let tag = Rect::from_center_size(pos2(x, view.top() + 40.0 * s), vec2(cx.theme.measure(Face::Body, text, TEXT * s) + 32.0 * s, 36.0 * s));
                    cx.theme.fill(painter, tag, fade(Color32::from_rgb(2, 4, 18), 0.75));
                    widgets::centered_text(ui, cx, tag, text, TEXT * s, Color32::WHITE);
                }
            }
        }
        // Back (Close on the first step), Reset, Next (Done on the last).
        let labels = [if step == 0 { "Close" } else { "Back" }, "Reset", if last { "Done" } else { "Next" }];
        let size = vec2(((inner.width() - 24.0 * s) / 3.0).min(190.0 * s), 46.0 * s);
        let total = size.x * 3.0 + 24.0 * s;
        for (i, label) in labels.iter().enumerate() {
            let at = pos2(rect.center().x - total / 2.0 + (size.x + 12.0 * s) * i as f32, buttons_top + 10.0 * s);
            let kind = if on_buttons && state.button == i { Kind::Primary } else { Kind::Normal };
            if widgets::button(ui, cx, Rect::from_min_size(at, size), Id::new(("hdr_calibration_button", i)), label, kind, true) {
                pressed = Some(i);
            }
        }
    });
    let mut close = false;
    match pressed {
        Some(BACK) if step == 0 => close = true,
        Some(BACK) => {
            cx.sfx(Sfx::Back);
            state = Calibration { step: step - 1, row: 0, button: NEXT, ..state };
        }
        Some(RESET) => {
            cx.sfx(Sfx::Select);
            reset_step(display, step);
        }
        Some(_) if last => close = true,
        Some(_) => {
            cx.sfx(Sfx::Select);
            state = Calibration { step: step + 1, row: 0, button: NEXT, ..state };
        }
        None => {}
    }
    if close {
        cx.sfx(Sfx::Back);
        state.open = false;
    }
    ctx.data_mut(|d| {
        d.insert_temp(Id::new(CALIBRATION), state);
        if state.open {
            d.insert_temp(Id::new(CALIBRATION_PATCHES), patches);
        }
    });
    close.then_some(state.alone)
}

// ---------------------------------------------------------------------------------------------
// The screen: the menu of pages, and the page that is open
// ---------------------------------------------------------------------------------------------

/// Where the keys are on the settings screen, kept by the program showing it.
pub struct Screen<'a> {
    /// The pages offered, in the menu's order.
    pub tabs: &'a [Tab],
    /// Over the game: the menu begins with Resume and ends in Restart Game and Quit Game, in
    /// place of Back after the pages.
    pub in_game: bool,
    /// The page that is open.
    pub tab: &'a mut Tab,
    /// The menu's cursor, over its items in order (see [`menu_place`]).
    pub cursor: &'a mut usize,
    pub focus: &'a mut Focus,
    /// The panel row the keyboard or gamepad is on, how many rows the panel had last frame,
    /// and whether the row must be scrolled into view.
    pub row: &'a mut usize,
    pub row_count: &'a mut usize,
    pub row_moved: &'a mut bool,
    /// When the settings were last written, for the "Saved" tick.
    pub saved_at: Option<f64>,
}

impl Screen<'_> {
    /// Moves the keyboard and gamepad into the panel's rows, starting at the top.
    fn enter_panel(&mut self) {
        *self.focus = Focus::Panel;
        *self.row = 0;
        *self.row_moved = true;
    }

    /// Moves the panel row by `delta`, staying within the rows the panel has.
    fn move_row(&mut self, delta: i32) {
        let last = self.row_count.saturating_sub(1) as i32;
        *self.row = (*self.row as i32 + delta).clamp(0, last) as usize;
        *self.row_moved = true;
    }

    /// Up, Down and Back while the keys are in the panel. Returns the moves left for the menu.
    fn panel_keys(&mut self, nav: NavInput) -> NavInput {
        if *self.focus != Focus::Panel {
            return nav;
        }
        if nav.up {
            self.move_row(-1);
        }
        if nav.down {
            self.move_row(1);
        }
        if nav.back {
            *self.focus = Focus::Menu;
        }
        NavInput::default()
    }
}

/// What the VR page needs beside the settings (see [`VrPage`]).
pub struct VrHost<'a> {
    /// Puts the screen in front of where the player is looking; returns what to tell them.
    pub recenter: &'a mut dyn FnMut() -> &'static str,
    /// A line under VR mode saying when a change to it takes effect, if not at once.
    pub mode_note: Option<&'a str>,
}

/// Where `tab` is in the menu of `tabs`: over the game, Resume comes before the pages.
pub fn menu_place(tabs: &[Tab], tab: Tab, in_game: bool) -> Option<usize> {
    tabs.iter().position(|t| *t == tab).map(|at| at + usize::from(in_game))
}

/// The settings screen's menu, among egui's things.
pub fn menu_id() -> Id {
    Id::new("settings_menu")
}

/// How the player leaves the settings screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    /// Back (over the game, Resume) was chosen, or B pressed on the menu.
    Back,
    /// Restart Game was chosen.
    Restart,
    /// Quit Game was chosen.
    Quit,
}

/// The settings screen: the menu of `screen.tabs` and then Back (over the game, Resume, the
/// pages, Restart Game and Quit Game) in the layout's menu column, and the open page in its window. `nav` is this frame's moves (none
/// while a list, a prompt or a question has the keys). Returns how the player left the screen,
/// when they did.
#[allow(clippy::too_many_arguments)]
pub fn settings_screen(
    ui: &mut Ui,
    cx: &Cx,
    l: &Layout,
    nav: NavInput,
    mut screen: Screen,
    mut pages: Pages,
    host: &Host,
    vr: VrHost,
) -> Option<Leave> {
    let tabs = screen.tabs;
    // The first page's place in the menu.
    let first = usize::from(screen.in_game);
    // Over the game, the place of Restart Game; Quit Game comes after it.
    let restart = first + tabs.len();
    let mut items: Vec<MenuItem> = Vec::with_capacity(tabs.len() + 3);
    if screen.in_game {
        items.push(MenuItem::new("Resume").back());
    }
    items.extend(tabs.iter().map(|t| MenuItem::new(t.label()).current(*t == *screen.tab)));
    if screen.in_game {
        items.push(MenuItem::new("Restart Game"));
        items.push(MenuItem::new("Quit Game"));
    } else {
        items.push(MenuItem::new("Back").back());
    }
    let page_at = |item: usize| item.checked_sub(first).and_then(|at| tabs.get(at)).copied();
    // A long menu (in a headset, with the VR page) is set a little smaller, to end above the
    // button hints.
    let menu_text = (MENU_TEXT * cx.s).min(l.menu.height() / widgets::menu_row(items.len() as f32));

    let in_panel = *screen.focus == Focus::Panel;
    let nav_menu = screen.panel_keys(nav);
    if !in_panel {
        if nav.back {
            cx.sfx(Sfx::Back);
            return Some(Leave::Back);
        }
        // Only Select steps into a page. If Right did too, Left would look like the way back
        // out, and in a page it changes the row the keys are on: on the Audio page the master
        // volume, down a step with each press.
    }
    // The page shown follows the menu cursor, which only the keys and clicks move: the
    // pointer passing over the menu lights items without turning pages. With the cursor on
    // an item that is no page, the last page stays up.
    let before = *screen.cursor;
    let picked = widgets::menu(
        ui,
        cx,
        menu_id(),
        l.menu.left(),
        l.menu.top(),
        l.menu.width(),
        menu_text,
        &items,
        screen.cursor,
        nav_menu,
    );
    // The pointer moving the cursor takes the keys back to the menu.
    if *screen.cursor != before && *screen.focus == Focus::Panel {
        *screen.focus = Focus::Menu;
    }
    match picked {
        Some(i) => match page_at(i) {
            Some(tab) => {
                *screen.tab = tab;
                // Chosen with the keys: carry on into the page.
                if nav_menu.select {
                    screen.enter_panel();
                }
            }
            None if !screen.in_game || i == 0 => return Some(Leave::Back),
            None if i == restart => return Some(Leave::Restart),
            None => return Some(Leave::Quit),
        },
        None => {}
    }
    if let Some(tab) = page_at(*screen.cursor) {
        *screen.tab = tab;
    }

    let s = cx.s;
    let panel = l.panel;
    widgets::panel(ui, cx, panel);
    widgets::panel_title(ui, cx, panel, screen.tab.label());
    page::saved_mark(ui, cx, panel, screen.saved_at);

    let content = page::panel_content(panel, s);
    if let Some(at) = tabs.iter().position(|t| *t == *screen.tab) {
        widgets::panel_page(ui, cx, panel, &format!("{}/{}", at + 1, tabs.len()));
    }
    let tab = *screen.tab;
    // The press that brought the keys into the page stays with the menu: only presses made
    // once the page already had them reach its rows.
    let keys = if in_panel && *screen.focus == Focus::Panel {
        nav
    } else {
        NavInput::default()
    };
    let focus = (*screen.focus == Focus::Panel).then_some(*screen.row);
    let scroll_to = std::mem::take(screen.row_moved);
    let count = page::scrolled_rows(ui, cx, content, ("settings_page", tab), keys, focus, scroll_to, |ui, rows| {
        match tab {
            Tab::Display => pages.display(ui, cx, rows, host),
            Tab::Graphics => pages.graphics(ui, cx, rows, host),
            Tab::Audio => pages.audio(ui, cx, rows, host),
            Tab::Controls => pages.controls(ui, cx, rows, host),
            Tab::Game => pages.game(ui, cx, rows, host),
            Tab::Vr => page::vr_page(
                ui,
                cx,
                rows,
                VrPage {
                    vr: &mut pages.settings.vr,
                    popup: pages.popup,
                    picked: pages.picked,
                    toast: pages.toast,
                    recenter: vr.recenter,
                    mode_note: vr.mode_note,
                },
            ),
        }
        if page::reset_row(ui, cx, rows) {
            pages.reset(tab, host);
        }
    });
    if let Some(count) = count {
        *screen.row_count = count;
    }
    if *screen.row_count > 0 && *screen.row >= *screen.row_count {
        *screen.row = *screen.row_count - 1;
    }
    None
}

/// What the Controls page calls shaking the gamepad: the Galaxies' spin, or just the shake.
fn shake_row() -> &'static str {
    if sb4_settings::profile().co_star { "Shake the gamepad to spin" } else { "Shake with the gamepad" }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FSR is offered wherever the card runs it, so it can only be missing for the card: its note
    /// says so, whatever the system (not that XeSS's and DLSS's kits are Windows programs).
    #[test]
    fn fsr_missing_is_the_cards_fault_whatever_the_system() {
        assert_eq!(upscaler_missing_note(Upscaler::Fsr), FSR_CARD_NOTE);
        assert_ne!(upscaler_missing_note(Upscaler::Xess), FSR_CARD_NOTE);
        assert_ne!(upscaler_missing_note(Upscaler::Dlss), FSR_CARD_NOTE);
    }

    /// The note on NVIDIA's updater is shown with DLSS chosen and able to run, and only then.
    #[test]
    fn the_dlss_updater_note_is_shown_only_with_dlss_on() {
        let kits = Kits { dlss: true, fsr: true, fsr_kit: true, ..Kits::default() };
        assert_eq!(kits.upscaler_note(Upscaler::Dlss), Some(DLSS_UPDATER_NOTE));
        for other in [Upscaler::Off, Upscaler::Fsr, Upscaler::Xess] {
            assert_eq!(kits.upscaler_note(other), None, "{other:?}");
        }
        // FSR without AMD's program is the game's own, and says so (and only then).
        assert_eq!(Kits { fsr: true, ..Kits::default() }.upscaler_note(Upscaler::Fsr), Some(if cfg!(windows) { FSR_OWN_NOTE } else { FSR_OWN_NOTE_HERE }));
        // Chosen, but its kit is not there: drawn without it, so Streamline never runs.
        assert_eq!(Kits::default().upscaler_note(Upscaler::Dlss), None);
    }

    /// The Frame generation row says why it is not at work, and what it does when it is.
    #[test]
    fn the_frame_generation_note_says_why_it_is_not_at_work() {
        let kits = Kits { fsr: true, xess: true, dlss: true, fsr_frame_generation: true, ..Kits::default() };
        let mut graphics = sb4_settings::GraphicsSettings { frame_generation: FrameGeneration::Fsr, ..Default::default() };
        assert!(frame_generation_note(&graphics, &kits).starts_with("Needs an upscaler"));
        for upscaler in [Upscaler::Fsr, Upscaler::Xess] {
            graphics.upscaler = upscaler;
            assert!(frame_generation_note(&graphics, &kits).starts_with("Makes a picture"), "{upscaler:?}");
        }
        // The upscaler's own kit missing: no upscaler, so no frame generation either.
        let no_xess = Kits { xess: false, ..kits };
        assert!(frame_generation_note(&graphics, &no_xess).starts_with("The upscaler's kit is not there"));
        graphics.upscaler = Upscaler::Dlss;
        assert!(frame_generation_note(&graphics, &kits).starts_with("FSR frame generation works with"));
        // DLSS's kit is offered only with an NVIDIA card: the note does not blame the kit alone.
        graphics.frame_generation = FrameGeneration::Dlss;
        assert!(frame_generation_note(&graphics, &kits).starts_with(if cfg!(windows) { "Needs NVIDIA's kit" } else { "Frame generation's kits are Windows programs" }));
        assert!(kits.offers_frame_generation(FrameGeneration::Off) && !kits.offers_frame_generation(FrameGeneration::Dlss));
        graphics.frame_generation = FrameGeneration::Fsr;
        let no_fsr = Kits { fsr_frame_generation: false, ..kits };
        // (Elsewhere no kit is ever there, as they are Windows programs.)
        let missing = if cfg!(windows) { "Its kit was not fetched (`sb4 build --fsr`" } else { "Frame generation's kits are Windows programs" };
        assert!(frame_generation_note(&graphics, &no_fsr).starts_with(missing));
    }

    #[test]
    fn layout_keeps_menu_left_of_panel_at_every_size() {
        for (w, h) in [(960.0, 562.0), (1280.0, 762.0), (3440.0, 1402.0)] {
            let area = Rect::from_min_size(pos2(0.0, 38.0), vec2(w, h));
            let s = (h / 720.0).min(w / 1180.0).clamp(0.7, 2.5);
            let l = layout(area, s, Some(1.9));
            assert!(l.menu.right() < l.panel.left(), "{w}x{h}");
            assert!(l.logo.bottom() < l.menu.top(), "{w}x{h}");
            assert!(l.panel.bottom() < l.footer.top(), "{w}x{h}");
            assert!(area.contains_rect(l.panel) && area.contains_rect(l.footer));
            // Resume, the five pages, Restart Game and Quit Game fit above the footer; so do
            // the launcher's six pages and Back.
            assert!(l.menu.top() + 8.0 * MENU_TEXT * s * 1.55 < l.footer.top(), "{w}x{h}");
        }
    }

    #[test]
    fn an_older_files_monitor_is_known_by_its_id_once_it_is_seen() {
        let monitor = |device: &str, id: &str| {
            let current = crate::monitors::Mode { width: 1920, height: 1080, refresh: 60 };
            Monitor { device: device.into(), id: id.into(), label: id.into(), primary: id == "wide", current, modes: vec![current] }
        };
        let both = [monitor("D2", "wide"), monitor("D1", "upright")];
        let older = |place, name: &str| DisplaySettings { monitor: place, monitor_name: name.into(), ..Default::default() };
        let adopted = |mut display: DisplaySettings, monitors: &[Monitor]| {
            adopt_monitor(&mut display, monitors);
            (display.monitor_id, display.monitor_name)
        };
        // The primary one was chosen, by a name that is another's now.
        assert_eq!(adopted(older(0, "D1"), &both), ("wide".into(), "D2".into()));
        assert_eq!(adopted(older(1, "D1"), &both), ("upright".into(), "D1".into()));
        // The second one, which is not connected today: kept as it is for when it is back.
        assert_eq!(adopted(older(1, "D1"), &both[..1]), (String::new(), "D1".into()));
        // One already known is left alone.
        let known = DisplaySettings { monitor_id: "upright".into(), ..older(0, "old") };
        assert_eq!(adopted(known, &both), ("upright".into(), "old".into()));
    }

    #[test]
    fn pages_have_command_line_names() {
        for tab in Tab::ALL {
            assert!(!tab.label().is_empty());
        }
        assert_eq!(Tab::from_name("Display"), Some(Tab::Display));
        assert_eq!(Tab::from_name("input"), Some(Tab::Controls));
        assert_eq!(Tab::from_name("nope"), None);
    }

    struct Presses(Option<GamepadBind>);

    impl PadPresses for Presses {
        fn clear_pressed(&mut self) {
            self.0 = None;
        }

        fn take_pressed(&mut self) -> Option<GamepadBind> {
            self.0.take()
        }
    }

    fn prompt(kind: CaptureKind, action: Action, started: f64) -> Option<Capture> {
        prompt_for(kind, action, Slot::Main, started)
    }

    fn prompt_for(kind: CaptureKind, action: Action, slot: Slot, started: f64) -> Option<Capture> {
        Some(Capture { kind, action, slot, started, armed: false, fresh: true, fast_forward: false })
    }

    #[test]
    fn a_keyboard_prompt_waits_for_release_and_says_what_it_took_from() {
        use sb4_settings::{Key, MouseButton};
        let mut input = InputSettings::default();
        let mut toast = None;
        let mut pads = Presses(None);
        let click = InputBind::Mouse(MouseButton::Left);
        let space = InputBind::Key(Key::Space);
        assert_eq!(input.keyboard.get(Action::A), Some(space));
        let mut capture = prompt(CaptureKind::Keyboard, Action::Shake, 1.0);
        // The click that opened it is still held.
        update_capture(&mut capture, &mut input, &mut toast, 1.0, &[click], &mut pads);
        assert!(capture.as_ref().is_some_and(|c| !c.armed));
        update_capture(&mut capture, &mut input, &mut toast, 1.1, &[], &mut pads);
        assert!(capture.as_ref().is_some_and(|c| c.armed));
        update_capture(&mut capture, &mut input, &mut toast, 1.2, &[space], &mut pads);
        assert!(capture.is_none());
        assert_eq!(input.keyboard.get(Action::Shake), Some(space));
        assert_eq!(input.keyboard.get(Action::A), None);
        // Jump still has Enter, its alternate, and the message says so.
        assert_eq!(input.keyboard.shown(Action::A), Some(InputBind::Key(Key::Enter)));
        assert!(toast.as_ref().is_some_and(|t| t.0.contains("Jump") && t.0.contains("keeps")), "{toast:?}");
        // Its last input taken too, it is unbound, and the message says that.
        let mut capture = prompt_for(CaptureKind::Keyboard, Action::Shake, Slot::Alt, 2.0);
        update_capture(&mut capture, &mut input, &mut toast, 2.0, &[], &mut pads);
        update_capture(&mut capture, &mut input, &mut toast, 2.1, &[InputBind::Key(Key::Enter)], &mut pads);
        assert!(capture.is_none());
        assert_eq!(input.keyboard.both(Action::Shake), [Some(space), Some(InputBind::Key(Key::Enter))]);
        assert_eq!(input.keyboard.both(Action::A), [None, None]);
        assert!(toast.as_ref().is_some_and(|t| t.0.contains("Jump is now unbound")), "{toast:?}");
        // The port's own keys are not taken: the prompt stays open and says why.
        toast = None;
        let mut capture = prompt(CaptureKind::Keyboard, Action::C, 2.5);
        update_capture(&mut capture, &mut input, &mut toast, 2.5, &[], &mut pads);
        update_capture(&mut capture, &mut input, &mut toast, 2.6, &[InputBind::Key(Key::F2)], &mut pads);
        assert!(capture.is_some() && toast.as_ref().is_some_and(|t| t.0.contains("F2")), "{toast:?}");
        assert_eq!(input.keyboard.get(Action::C), InputSettings::default().keyboard.get(Action::C));
        // An action's own other input moved to this slot takes nothing from anyone.
        toast = None;
        let mut capture = prompt_for(CaptureKind::Keyboard, Action::Shake, Slot::Alt, 3.0);
        update_capture(&mut capture, &mut input, &mut toast, 3.0, &[], &mut pads);
        update_capture(&mut capture, &mut input, &mut toast, 3.1, &[space], &mut pads);
        assert_eq!(input.keyboard.both(Action::Shake), [None, Some(space)]);
        assert!(toast.is_none());
    }

    #[test]
    fn a_gamepad_prompt_ignores_what_was_pressed_before_it_and_gives_up_in_time() {
        use sb4_settings::PadButton;
        let mut input = InputSettings::default();
        let mut toast = None;
        let north = GamepadBind::Button(PadButton::North);
        let mut pads = Presses(Some(north));
        let mut capture = prompt(CaptureKind::Gamepad, Action::B, 5.0);
        let before = input.gamepad.get(Action::B);
        update_capture(&mut capture, &mut input, &mut toast, 5.0, &[], &mut pads);
        assert!(capture.is_some(), "the press made before the prompt is thrown away");
        assert_eq!(input.gamepad.get(Action::B), before);
        pads.0 = Some(north);
        update_capture(&mut capture, &mut input, &mut toast, 5.1, &[], &mut pads);
        assert!(capture.is_none());
        assert_eq!(input.gamepad.get(Action::B), Some(north));

        let mut capture = prompt(CaptureKind::Gamepad, Action::Z, 5.0);
        update_capture(&mut capture, &mut input, &mut toast, 5.0 + CAPTURE_SECONDS - 0.1, &[], &mut pads);
        assert!(capture.is_some());
        update_capture(&mut capture, &mut input, &mut toast, 5.0 + CAPTURE_SECONDS + 0.1, &[], &mut pads);
        assert!(capture.is_none());
    }

    #[test]
    fn the_fast_forward_prompt_takes_a_free_input_and_an_action_takes_it_back() {
        let mut input = InputSettings::default();
        let mut toast = None;
        use sb4_settings::{Key, PadButton};
        let mut pads = Presses(None);
        let space = InputBind::Key(Key::Space);
        let v = InputBind::Key(Key::KeyV);
        let fast = |kind, started| Some(Capture { fast_forward: true, ..prompt(kind, Action::A, started).unwrap() });
        // Space jumps: it is not taken, the prompt stays, and nothing is unbound.
        let mut capture = fast(CaptureKind::Keyboard, 0.0);
        update_capture(&mut capture, &mut input, &mut toast, 0.1, &[], &mut pads);
        update_capture(&mut capture, &mut input, &mut toast, 0.2, &[space], &mut pads);
        assert!(capture.is_some());
        assert!(toast.as_ref().is_some_and(|(text, _)| text.contains("Jump")), "{toast:?}");
        assert_eq!(input.keyboard.user_of(space), Some((Action::A, Slot::Main)));
        // Still held, it is not asked about again; let go, a free key is taken.
        update_capture(&mut capture, &mut input, &mut toast, 0.3, &[space], &mut pads);
        update_capture(&mut capture, &mut input, &mut toast, 0.4, &[], &mut pads);
        update_capture(&mut capture, &mut input, &mut toast, 0.5, &[v], &mut pads);
        assert!(capture.is_none());
        assert_eq!(input.fast_forward_key.0, Some(v));
        assert_eq!(input.keyboard, InputSettings::default().keyboard, "no action's binding changed");
        // The gamepad's: a button an action has is refused, a free one taken.
        let south = GamepadBind::Button(PadButton::South);
        let free = PadButton::ALL.iter().copied().map(GamepadBind::Button).find(|b| input.gamepad.user_of(*b).is_none()).expect("a button no action has");
        let left_stick = Some(GamepadBind::Button(PadButton::LeftThumb));
        assert_eq!(input.fast_forward_button.0, left_stick, "the left stick's click to start with");
        let mut capture = fast(CaptureKind::Gamepad, 1.0);
        update_capture(&mut capture, &mut input, &mut toast, 1.1, &[], &mut pads);
        pads.0 = Some(south);
        update_capture(&mut capture, &mut input, &mut toast, 1.2, &[], &mut pads);
        assert!(capture.is_some() && input.fast_forward_button.0 == left_stick, "refused: the button stays as it was");
        pads.0 = Some(free);
        update_capture(&mut capture, &mut input, &mut toast, 1.3, &[], &mut pads);
        assert!(capture.is_none());
        assert_eq!(input.fast_forward_button.0, Some(free));
        // An action bound to the fast-forward key afterwards takes it: one input, one thing.
        let mut capture = prompt(CaptureKind::Keyboard, Action::Z, 2.0);
        update_capture(&mut capture, &mut input, &mut toast, 2.1, &[], &mut pads);
        update_capture(&mut capture, &mut input, &mut toast, 2.2, &[v], &mut pads);
        assert_eq!(input.keyboard.get(Action::Z), Some(v));
        assert_eq!(input.fast_forward_key.0, None);
        assert!(toast.as_ref().is_some_and(|(text, _)| text.contains("fast-forward")), "{toast:?}");
    }

    #[test]
    fn reset_puts_one_page_back_and_keeps_vr_mode() {
        let mut settings = Settings::default();
        settings.graphics.msaa = 8;
        settings.graphics.texture_pack = true;
        settings.graphics.texture_pack_folder = Some("packs/mine".into());
        settings.graphics.dump_textures = true;
        // (The Display page's Frame rate rows, kept with the graphics settings.)
        settings.graphics.framerate_cap = sb4_settings::FramerateCap::Custom;
        settings.graphics.framerate_custom = 144;
        settings.graphics.frame_interpolation = !Settings::default().graphics.frame_interpolation;
        settings.audio.master_volume = 0.2;
        settings.vr.enabled = true;
        settings.vr.screen_width = 7.0;
        let (mut popup, mut picked, mut toast, mut capture, mut column) = (None, None, None, None, 0);
        let host = Host {
            monitors: &[],
            audio_devices: &[],
            audio_status: (false, ""),
            hd_pack: false,
            textures: Textures::none(),
            world: 0,
            pad: &NoPad,
            held: &[],
            running: None,
            hdr_active: false,
            screen: None,
            gpus: &[],
            kits: Kits::default(),
            region: Default::default(),
            wheel: true,
        };
        let mut pages = Pages {
            settings: &mut settings,
            popup: &mut popup,
            picked: &mut picked,
            toast: &mut toast,
            capture: &mut capture,
            bind_column: &mut column,
        };
        pages.reset(Tab::Graphics, &host);
        pages.reset(Tab::Vr, &host);
        // The Graphics page's reset leaves the Display page's rows as they are.
        assert_eq!(pages.settings.graphics.msaa, Settings::default().graphics.msaa);
        assert_eq!((pages.settings.graphics.framerate_cap, pages.settings.graphics.framerate_custom), (sb4_settings::FramerateCap::Custom, 144));
        assert_ne!(pages.settings.graphics.frame_interpolation, Settings::default().graphics.frame_interpolation);
        // And the Display page's puts them back.
        pages.reset(Tab::Display, &host);
        // The texture pack is switched off like everything else, but the folder chosen for it
        // stays: the game's own menu could not choose it again.
        assert_eq!(settings.graphics.texture_pack_folder.take(), Some("packs/mine".into()));
        assert_eq!(settings.graphics, Settings::default().graphics);
        assert_eq!(settings.audio.master_volume, 0.2, "the other pages are left alone");
        assert!(settings.vr.enabled);
        assert_eq!(settings.vr.screen_width, Settings::default().vr.screen_width);
    }
}
