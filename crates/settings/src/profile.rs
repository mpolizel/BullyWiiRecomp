//! What the settings know of each game: which of the Wii Remote's inputs it uses, what they do
//! there, where a gamepad has them from the start, and which rows of the menus say anything in
//! it. A game is known by the start of its disc's code ([`Profile::of`]); one that nobody has
//! described yet gets [`PLAIN`], whose menus name the remote's buttons and nothing more.

use crate::bindings::{Action, Bindings, GamepadBind, InputBind, Key, MouseButton, PadButton, Slot};
use std::sync::RwLock;

/// How a shake asked for by a key or a button moves the remote in the records the game reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Swing {
    /// The remote and the Nunchuk together, thrown to the side and held there a moment: what
    /// the Galaxies take for a spin.
    Together,
    /// The remote and the Nunchuk together, up and down over and over, the other way each time
    /// the game reads them: for games that count the frames in which a hand turned round.
    UpAndDown,
    /// Each hand by itself ([`Action::Shake`] the remote, [`Action::NunchukShake`] the Nunchuk),
    /// thrown forward and back over and over: for games that measure how much a hand shakes.
    EachHand,
}

/// The Classic Controller's buttons a shake is one of, in the games that take one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassicButton {
    /// Up on the D-pad: Mario Kart Wii's trick.
    Up,
    /// Rayman's blow. There B is also the button that says yes and jumps, and A does nothing.
    Y,
}

/// What the settings know of a game.
#[derive(Debug)]
pub struct Profile {
    /// How the game's disc code begins, in each of its versions.
    pub codes: &'static [&'static str],
    /// What the actions do in the game, for the menus. One not named here goes by its control's
    /// own name ([`Action::label`]).
    pub does: &'static [(Action, &'static str)],
    /// The actions that do nothing in the game, or so little that they may stay unbound: the
    /// menus do not warn of them.
    pub idle: &'static [Action],
    /// Where a gamepad has the actions from the start, where that is not as in
    /// [`crate::bindings::default_gamepad`]'s own layout.
    pub gamepad: &'static [(Action, Slot, Option<PadButton>)],
    /// The same for the keyboard and mouse ([`crate::bindings::default_keyboard`]).
    pub keyboard: &'static [(Action, Slot, Option<InputBind>)],
    pub swing: Swing,
    /// A second player points at the screen and helps (the Galaxies' Co-Star Luma).
    pub co_star: bool,
    /// How many can play it at once on one console, each with a remote (and Nunchuk) of their
    /// own: the Controls page offers so many. 1 where the co-star is the only other player.
    pub players: u8,
    /// The game takes a Classic Controller as well, and the button of one that does what a shake of the
    /// remote does (for a key: a gamepad has all of a Classic Controller's own).
    pub classic: Option<ClassicButton>,
    /// Tilting the remote steers something in the game, so a gamepad can be tilted for it.
    pub tilts: bool,
    /// Rolling the remote is all the right hand does besides its buttons (nothing is pointed
    /// at), so a gamepad's right stick rolls it, with or without motion sensors.
    pub stick_tilts: bool,
    /// Played with the remote alone, held sideways: the stick is its D-pad, which lies turned
    /// with it (a push to the right of the screen is its Down).
    pub sideways: bool,
    /// How tall the hero stands, in the units of the game's world: what the path tracer takes the
    /// scale of it from (what is near, how far a roof can be).
    pub hero: f32,
    /// The game is seen from the side, its levels cut open to be looked into: what is nearer the
    /// camera than the hero shades less of what is behind it, path traced.
    pub from_the_side: bool,
    /// The game's hero has a shadow that the path tracer can drop straight under him.
    pub drop_shadow: bool,
}

/// Super Mario Galaxy and Super Mario Galaxy 2.
pub static GALAXY: Profile = Profile {
    codes: &["RMG", "SB4"],
    does: &[
        (Action::StickUp, "Move Up"),
        (Action::StickDown, "Move Down"),
        (Action::StickLeft, "Move Left"),
        (Action::StickRight, "Move Right"),
        (Action::A, "Jump"),
        (Action::B, "Shoot, Tongue"),
        (Action::Z, "Crouch"),
        (Action::C, "Center Camera"),
        (Action::Plus, "Pause"),
        (Action::Minus, "Pause (Minus)"),
        (Action::DpadUp, "Look Around"),
        (Action::DpadDown, "Camera Back"),
        (Action::DpadLeft, "Camera Left"),
        (Action::DpadRight, "Camera Right"),
        (Action::Shake, "Spin"),
    ],
    idle: &[Action::One, Action::Two],
    gamepad: &[],
    keyboard: &[],
    swing: Swing::Together,
    co_star: true,
    players: 1,
    classic: None,
    tilts: true,
    stick_tilts: false,
    sideways: false,
    hero: 150.0,
    from_the_side: false,
    drop_shadow: true,
};

/// The 1 and 2 buttons on the sticks' clicks: the Galaxies leave them out, other games use them.
const ONE_AND_TWO: [(Action, Slot, Option<PadButton>); 2] =
    [(Action::One, Slot::Main, Some(PadButton::LeftThumb)), (Action::Two, Slot::Main, Some(PadButton::RightThumb))];

/// A game nobody has described yet.
pub static PLAIN: Profile = PLAIN_GAME;

/// Two play Donkey Kong Country Returns, and nobody has said more of it yet.
pub static DONKEY_KONG: Profile = Profile { codes: &["SF8"], players: 2, hero: 3.5, from_the_side: true, ..PLAIN_GAME };

/// One plays Disney Epic Mickey, and nobody has said more of it yet.
pub static EPIC_MICKEY: Profile = Profile { codes: &["SEM"], players: 1, hero: 0.9, ..PLAIN_GAME };

/// Mario Kart Wii: its tricks and wheelies are the Classic Controller's D-pad.
pub static MARIO_KART: Profile = Profile { codes: &["RMC"], classic: Some(ClassicButton::Up), ..PLAIN_GAME };

/// Rayman Origins: a blow is a shake, or the Classic Controller's Y.
pub static RAYMAN: Profile = Profile { codes: &["SOJ"], classic: Some(ClassicButton::Y), ..PLAIN_GAME };

/// Kirby's Return to Dreamland, played with the remote alone, held sideways.
pub static KIRBY: Profile = Profile {
    codes: &["SUK"],
    does: &[
        (Action::StickUp, "Up, Enter Door"),
        (Action::StickDown, "Crouch, Swallow"),
        (Action::StickLeft, "Move Left"),
        (Action::StickRight, "Move Right"),
        (Action::One, "Inhale, Back"),
        (Action::Two, "Jump, Confirm"),
        (Action::Plus, "Pause, Join"),
    ],
    idle: &[Action::Z, Action::C],
    gamepad: &[
        (Action::Two, Slot::Main, Some(PadButton::South)),
        (Action::Two, Slot::Alt, Some(PadButton::East)),
        (Action::One, Slot::Main, Some(PadButton::West)),
        (Action::A, Slot::Main, Some(PadButton::North)),
        (Action::A, Slot::Alt, None),
        (Action::B, Slot::Alt, None),
        (Action::Shake, Slot::Main, Some(PadButton::RightTrigger)),
        (Action::Shake, Slot::Alt, Some(PadButton::LeftTrigger)),
        (Action::Z, Slot::Main, None),
        (Action::C, Slot::Main, None),
    ],
    keyboard: &[
        (Action::Two, Slot::Main, Some(InputBind::Key(Key::Space))),
        (Action::Two, Slot::Alt, Some(InputBind::Key(Key::Enter))),
        (Action::One, Slot::Main, Some(InputBind::Mouse(MouseButton::Left))),
        (Action::One, Slot::Alt, Some(InputBind::Key(Key::Backspace))),
        (Action::A, Slot::Main, Some(InputBind::Key(Key::KeyQ))),
        (Action::A, Slot::Alt, None),
        (Action::B, Slot::Main, Some(InputBind::Key(Key::KeyG))),
        (Action::B, Slot::Alt, None),
    ],
    hero: 1.33,
    from_the_side: true,
    sideways: true,
    ..PLAIN_GAME
};

const PLAIN_GAME: Profile = Profile {
    codes: &[],
    does: &[],
    idle: &[],
    gamepad: &ONE_AND_TWO,
    keyboard: &[],
    swing: Swing::Together,
    co_star: false,
    players: 4,
    classic: None,
    tilts: false,
    stick_tilts: false,
    sideways: false,
    hero: 150.0,
    from_the_side: false,
    drop_shadow: false,
};

/// Bully: Scholarship Edition. It keeps each hand's shake as a button of its own (801f7d5c: the
/// remote's is bit 0x20, the Nunchuk's 0x40), down while the hand's acceleration changes by more
/// than 1.8 g from one sample to the next, averaged over 15 samples: a punch with that hand.
/// The names are those of the game's own Controls page.
pub static BULLY: Profile = Profile {
    codes: &["RB7"],
    does: &[
        (Action::StickUp, "Move Up"),
        (Action::StickDown, "Move Down"),
        (Action::StickLeft, "Move Left"),
        (Action::StickRight, "Move Right"),
        (Action::A, "Sprint"),
        (Action::B, "Shoot, Back"),
        (Action::Z, "Grab, Interact"),
        (Action::C, "Lock On"),
        (Action::One, "Pause"),
        (Action::Two, "Objectives"),
        (Action::Plus, "Next Item"),
        (Action::Minus, "Previous Item"),
        (Action::DpadUp, "Zoom In, Brake"),
        (Action::DpadDown, "Jump, Zoom Out"),
        (Action::DpadLeft, "Camera Left"),
        (Action::DpadRight, "Camera Right"),
        (Action::Shake, "Right Punch"),
        (Action::NunchukShake, "Left Punch"),
    ],
    idle: &[],
    gamepad: &[
        // The punches on the two upper face buttons, the lock and the shot on the triggers, and
        // Start pauses (the game's pause is the 1 button).
        (Action::Shake, Slot::Alt, None),
        (Action::NunchukShake, Slot::Main, Some(PadButton::North)),
        (Action::C, Slot::Main, Some(PadButton::LeftTrigger2)),
        (Action::Z, Slot::Main, Some(PadButton::LeftTrigger)),
        (Action::A, Slot::Alt, None),
        (Action::Plus, Slot::Main, Some(PadButton::RightTrigger)),
        (Action::Minus, Slot::Main, Some(PadButton::LeftThumb)),
        (Action::One, Slot::Main, Some(PadButton::Start)),
        (Action::Two, Slot::Main, Some(PadButton::Select)),
        (Action::DpadDown, Slot::Alt, Some(PadButton::RightThumb)),
    ],
    keyboard: &[
        (Action::Shake, Slot::Main, Some(InputBind::Mouse(MouseButton::Right))),
        (Action::Shake, Slot::Alt, None),
        (Action::NunchukShake, Slot::Main, Some(InputBind::Key(Key::KeyE))),
        (Action::One, Slot::Main, Some(InputBind::Key(Key::Escape))),
        (Action::One, Slot::Alt, Some(InputBind::Key(Key::Digit1))),
        (Action::Plus, Slot::Main, Some(InputBind::Key(Key::KeyT))),
    ],
    swing: Swing::EachHand,
    co_star: false,
    players: 2,
    classic: None,
    tilts: false,
    stick_tilts: false,
    sideways: false,
    hero: 1.6,
    from_the_side: false,
    drop_shadow: false,
};

/// New Super Mario Bros. Wii, played with the Nunchuk. Its pads (800b5c60) turn that way's
/// buttons into the sideways remote's (800b6080): A is 2 (jump), Z is 1 (dash and grab), B is
/// both 1 and B, C, 1 and 2 are A. A shake (800b6250) is four frames in which the remote's pull up
/// and down changed by 0.28 g or more, with fewer than three without in between; the way along
/// the remote must not change the most. It tilts lifts and lights by the remote's roll (800b61a0).
pub static NEW_BROS: Profile = Profile {
    codes: &["SMN"],
    does: &[
        (Action::StickUp, "Up, Enter Door"),
        (Action::StickDown, "Crouch, Pipe"),
        (Action::StickLeft, "Move Left"),
        (Action::StickRight, "Move Right"),
        (Action::A, "Jump, Confirm"),
        (Action::B, "Run, Back, Items"),
        (Action::Z, "Run, Grab"),
        (Action::C, "Bubble, View Map"),
        (Action::Plus, "Pause"),
        (Action::Minus, "Select World"),
        (Action::Shake, "Spin, Fly"),
    ],
    idle: &[Action::One, Action::Two],
    // As on the later consoles' games of the series: run on the left face button, the shake on a
    // shoulder, where the thumb need not leave jump and run.
    gamepad: &[
        (Action::A, Slot::Alt, None),
        (Action::B, Slot::Main, Some(PadButton::West)),
        (Action::Shake, Slot::Main, Some(PadButton::RightTrigger)),
        (Action::Z, Slot::Alt, Some(PadButton::RightTrigger2)),
    ],
    keyboard: &[],
    swing: Swing::UpAndDown,
    co_star: false,
    players: 4,
    classic: None,
    tilts: true,
    stick_tilts: true,
    sideways: false,
    hero: 150.0,
    from_the_side: false,
    drop_shadow: false,
};

static DESCRIBED: [&Profile; 8] = [&GALAXY, &BULLY, &NEW_BROS, &KIRBY, &DONKEY_KONG, &EPIC_MICKEY, &MARIO_KART, &RAYMAN];

impl Profile {
    /// What is known of the game whose disc's code is `game_id` ("RB7E54").
    pub fn of(game_id: &str) -> &'static Profile {
        DESCRIBED.into_iter().find(|p| p.codes.iter().any(|code| game_id.starts_with(code))).unwrap_or(&PLAIN)
    }

    /// What `action` does in the game, for menus.
    pub fn does(&self, action: Action) -> &'static str {
        self.does.iter().find(|(a, _)| *a == action).map_or(action.label(), |(_, does)| does)
    }

    /// Whether the game has the action at all: the Nunchuk's own shake is one only where each
    /// hand shakes by itself.
    pub fn has(&self, action: Action) -> bool {
        action != Action::NunchukShake || self.swing == Swing::EachHand
    }

    /// The game's actions, in the menus' order.
    pub fn actions(&self) -> impl Iterator<Item = Action> + '_ {
        Action::ALL.into_iter().filter(|a| self.has(*a))
    }

    /// Puts the game's own places for the actions into a gamepad's layout.
    pub(crate) fn place(&self, bindings: &mut Bindings<GamepadBind>) {
        for &(action, slot, button) in self.gamepad {
            bindings.set_slot(action, slot, button.map(GamepadBind::Button));
        }
    }

    /// The same for the keyboard's.
    pub(crate) fn place_keys(&self, bindings: &mut Bindings<InputBind>) {
        for &(action, slot, bind) in self.keyboard {
            bindings.set_slot(action, slot, bind);
        }
    }
}

/// The game that runs. The Galaxies', whose launcher this was, until the game says otherwise.
static CURRENT: RwLock<&'static Profile> = RwLock::new(&GALAXY);

/// Says which game runs. Before the settings are read: their defaults are the game's.
pub fn set_profile(profile: &'static Profile) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = profile;
}

/// What is known of the game that runs ([`set_profile`]).
pub fn profile() -> &'static Profile {
    *CURRENT.read().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::{gamepad_for, keyboard_for};

    #[test]
    fn a_game_is_known_by_its_disc_code() {
        for (id, want) in [("RMGE01", &GALAXY), ("SB4P01", &GALAXY), ("RB7E54", &BULLY), ("SMNE01", &NEW_BROS), ("SUKE01", &KIRBY), ("", &PLAIN)] {
            assert!(std::ptr::eq(Profile::of(id), want), "{id}");
        }
    }

    #[test]
    fn every_game_names_its_actions_and_gives_a_gamepad_each_of_them_once() {
        for game in DESCRIBED.into_iter().chain([&PLAIN]) {
            let pad = gamepad_for(game);
            for action in Action::ALL {
                let does = game.does(action);
                assert!(!does.is_empty() && does.len() <= 17, "{:?} {action:?}", game.codes);
                let bound = pad.shown(action).is_some();
                assert_eq!(bound, game.has(action) && !game.idle.contains(&action), "{:?} {action:?}", game.codes);
            }
            let all: Vec<_> = pad.iter_all().filter_map(|(_, _, bind)| bind).collect();
            for (i, bind) in all.iter().enumerate() {
                assert!(!all[..i].contains(bind), "{:?} {bind}", game.codes);
            }
            let keys = keyboard_for(game);
            assert!(Action::ALL.into_iter().all(|a| keys.shown(a).is_some() == game.has(a)), "{:?}", game.codes);
            let all: Vec<_> = keys.iter_all().filter_map(|(_, _, bind)| bind).collect();
            for (i, bind) in all.iter().enumerate() {
                assert!(!all[..i].contains(bind), "{:?} {bind}", game.codes);
            }
        }
    }

    #[test]
    fn a_game_nobody_described_names_the_remotes_buttons() {
        assert_eq!((PLAIN.does(Action::A), GALAXY.does(Action::A)), ("A Button", "Jump"));
        assert!(!PLAIN.actions().any(|a| a == Action::NunchukShake) && BULLY.actions().any(|a| a == Action::NunchukShake));
    }
}
