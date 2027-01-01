//! Wii Remote library (KPAD) status records built from the player's input.
//!
//! The game reads its controller through KPAD, which turns raw remote reports (200 a second)
//! into 240-byte status records: buttons with press/release edges and auto-repeat, the
//! accelerometers in g, the pointer, and the Nunchuk. [`Synth`] produces the same records from
//! a [`Remote`], so the game's own input code runs unchanged on top of them. The layout and
//! value conventions are this game's SDK version (KPAD build of December 2009).

use crate::wiimote::Moment;
use sb4_settings::Swing;

use crate::wiimote::protocol::{MOST_NUNCHUK_PULLS, MOST_PULLS, at_most};
use crate::{Remote, button};

/// Size of one status record.
pub const STATUS_SIZE: usize = 0xF0;
/// Remote reports per second, the rate KPAD samples at.
pub const SAMPLE_RATE: f64 = 200.0;
/// Most records produced for one read (a long stall does not replay seconds of samples).
const MAX_PER_READ: usize = 16;

/// Button bits in `hold`, `trig` and `release`. The D-pad is named as seen holding the remote
/// pointed at the screen.
pub mod bits {
    pub const LEFT: u32 = 0x0001;
    pub const RIGHT: u32 = 0x0002;
    pub const DOWN: u32 = 0x0004;
    pub const UP: u32 = 0x0008;
    pub const PLUS: u32 = 0x0010;
    pub const TWO: u32 = 0x0100;
    pub const ONE: u32 = 0x0200;
    pub const B: u32 = 0x0400;
    pub const A: u32 = 0x0800;
    pub const MINUS: u32 = 0x1000;
    /// Nunchuk.
    pub const Z: u32 = 0x2000;
    pub const C: u32 = 0x4000;
    /// Set in `hold` on frames where held buttons auto-repeat.
    pub const REPEAT: u32 = 0x8000_0000;
}

/// Device types (`dev_type`).
/// A remote with nothing plugged in.
pub const DEV_CORE: u8 = 0;
pub const DEV_NUNCHUK: u8 = 1;
pub const DEV_CLASSIC: u8 = 2;
pub const DEV_NONE: u8 = 253;
/// Data format of a remote with a Classic Controller reporting buttons, acceleration and pointer.
pub const FORMAT_CLASSIC_ACC_POINTER: u8 = 8;
/// Data format of a remote with a Nunchuk reporting buttons, acceleration and pointer.
pub const FORMAT_NUNCHUK_ACC_POINTER: u8 = 5;
/// The format of a remote alone: buttons, acceleration and pointer.
pub const FORMAT_CORE_ACC_POINTER: u8 = 2;

/// The Classic Controller's buttons, as its part of a record has them.
pub mod classic {
    pub const UP: u32 = 0x0001;
    pub const LEFT: u32 = 0x0002;
    pub const ZR: u32 = 0x0004;
    pub const X: u32 = 0x0008;
    pub const A: u32 = 0x0010;
    pub const Y: u32 = 0x0020;
    pub const B: u32 = 0x0040;
    pub const ZL: u32 = 0x0080;
    pub const R: u32 = 0x0200;
    pub const PLUS: u32 = 0x0400;
    pub const MINUS: u32 = 0x1000;
    pub const L: u32 = 0x2000;
    pub const DOWN: u32 = 0x4000;
    pub const RIGHT: u32 = 0x8000;
}

/// A Classic Controller plugged into the remote, as it is held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Classic {
    /// Held buttons ([`classic`]).
    pub buttons: u32,
    /// The sticks, x right and y up.
    pub left: [f32; 2],
    pub right: [f32; 2],
    /// How far L and R are pressed, 0 to 1.
    pub triggers: [f32; 2],
}

/// The remote at rest, held level and pointed at the screen: gravity along -y, in g.
const REST: [f32; 3] = [0.0, -1.0, 0.0];
/// Shake pose: 1.5 g from rest along x only, so the game's swing test (at least 1 g between
/// samples 20 apart) fires and its twist test (on the z axis) does not.
const SHAKE: [f32; 3] = [1.5, -1.0, 0.0];
/// The Nunchuk's swing test needs 2 g; KPAD clamps Nunchuk acceleration to ±2.1 g.
const NUNCHUK_SHAKE: [f32; 3] = [2.1, 0.0, 0.0];
/// How far up and down a hand is thrown with [`Swing::UpAndDown`], in g from rest.
const BOUNCE: f32 = 1.0;
/// Samples a shake pose is held. Exactly this long: a shorter pulse makes the game see a
/// second swing when the pulse leaves its 20-sample comparison window.
const SHAKE_SAMPLES: u32 = 20;
/// Samples from one shake's start to the next (the swing window plus the spin's cooldown).
const SHAKE_PERIOD: u32 = 70;
/// How far forward and back a hand is thrown, in g, where each hand shakes by itself
/// ([`Swing::EachHand`]): the other way at every sample, so that its acceleration changes by
/// twice this from one to the next. (No further than KPAD lets a Nunchuk's go.)
const THRUST: f32 = 2.1;
/// Samples such a throw lasts, and from one's start to the next when each is asked for by a
/// press of its own: long enough for the game to see the hand still in between (it averages 15
/// samples), short enough for blows as fast as a player can press. [`SHAKE_PERIOD`] apart they
/// come while the button is held.
const THRUST_SAMPLES: u32 = 12;
const THRUST_PERIOD: u32 = 28;
/// After its throw the Nunchuk is held for a moment where it was pushed to ([`pushed`]): games
/// that ask which way it went look once a frame, 7 samples at 30 frames a second.
const HOLD_SAMPLES: u32 = 8;
/// Both hands' buttons this many samples apart or less are pressed together ([`Hands`]): one
/// reading of a game's that reads 30 times a second.
const HANDS_APART: u32 = 7;
/// Distance to the sensor bar reported with the pointer, in metres.
const POINTER_DISTANCE: f32 = 1.5;
/// Samples over which the step fades out between the made-up remote's acceleration and a real
/// remote's, when one takes over from the other (half a second). A real remote is rarely held
/// as the made-up one lies, and the game's swing test compares samples 20 apart: spread over
/// this many, the largest step there can be (a remote held upside down, 2 g) is 0.4 g to that
/// test, and a remote picked up or put down is never taken for a swing.
const CARRY_SAMPLES: u32 = 100;

/// KPAD's auto-repeat state for one channel, in samples: the four u16 fields that
/// `KPADSetBtnRepeat` sets and every read updates. Turning auto-repeat off sets a delay of
/// [`Repeat::NEVER`], which the count never reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Repeat {
    /// Samples the buttons have been held unchanged (kept below `NEVER`).
    pub count: u16,
    /// Count at which the next repeat fires.
    pub threshold: u16,
    /// Samples from a press to the first repeat.
    pub delay: u16,
    /// Samples between later repeats.
    pub pulse: u16,
}

impl Default for Repeat {
    /// Auto-repeat off, as KPAD starts.
    fn default() -> Self {
        Self::new(Self::NEVER, 0)
    }
}

impl Repeat {
    /// The count wraps here, so a delay this large never fires.
    pub const NEVER: u16 = 40000;
    /// How far count and threshold are lowered together once the count passes it.
    const REBASE: u16 = 20000;

    /// As `KPADSetBtnRepeat` leaves it.
    pub const fn new(delay: u16, pulse: u16) -> Self {
        Self { count: 0, threshold: delay, delay, pulse }
    }

    /// Advances over one read of `samples` samples with these buttons; true when the read
    /// carries the repeat flag. KPAD sets it on a press when repeat is on, and while buttons
    /// stay held each time the count reaches the threshold, which then moves on by `pulse`.
    fn step(&mut self, hold: u32, trig: u32, release: u32, samples: usize) -> bool {
        if trig | release != 0 {
            self.count = 0;
            self.threshold = self.delay;
            return trig != 0 && self.pulse != 0;
        }
        if hold == 0 {
            return false;
        }
        // KPAD stores these as u16, so sums wrap the same way.
        self.count = self.count.wrapping_add(samples as u16);
        if self.count >= Self::NEVER {
            self.count -= Self::NEVER;
        }
        if self.count < self.threshold {
            return false;
        }
        self.threshold = self.threshold.wrapping_add(self.pulse);
        if self.count >= Self::REBASE {
            self.count -= Self::REBASE;
            self.threshold = self.threshold.wrapping_sub(Self::REBASE);
        }
        true
    }
}

/// One status record.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Status {
    pub hold: u32,
    pub trig: u32,
    pub release: u32,
    pub acc: [f32; 3],
    pub acc_value: f32,
    pub acc_speed: f32,
    pub pos: [f32; 2],
    pub vec: [f32; 2],
    pub speed: f32,
    pub horizon: [f32; 2],
    pub hori_vec: [f32; 2],
    pub hori_speed: f32,
    pub dist: f32,
    pub dist_vec: f32,
    pub dist_speed: f32,
    pub acc_vertical: [f32; 2],
    pub dev_type: u8,
    pub wpad_err: i8,
    pub dpd_valid_fg: i8,
    pub data_format: u8,
    /// Nunchuk stick, x right and y up.
    pub stick: [f32; 2],
    pub nunchuk_acc: [f32; 3],
    pub nunchuk_acc_value: f32,
    pub nunchuk_acc_speed: f32,
    /// The Classic Controller, where one is plugged in, with the buttons just pressed and just
    /// let go.
    pub classic: Option<(Classic, [u32; 2])>,
    /// Which sample of a shake asked for by a key or a button this is, from 1 (0: none). Not
    /// in the console's record: WPAD's raw reports carry the whole swing (see the host's
    /// `KPADGetUnifiedWpadStatus`), where KPAD's carries only the pose above.
    pub shaking: u32,
}

impl Status {
    /// The record as the console stores it (big-endian). Bytes not listed (the MotionPlus
    /// block this game never enables, padding) are zero.
    pub fn to_bytes(&self) -> [u8; STATUS_SIZE] {
        let mut b = [0u8; STATUS_SIZE];
        let mut put = |at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_be_bytes());
        put(0x00, self.hold);
        put(0x04, self.trig);
        put(0x08, self.release);
        let floats: [(usize, &[f32]); 17] = [
            (0x0C, &self.acc),
            (0x18, &[self.acc_value]),
            (0x1C, &[self.acc_speed]),
            (0x20, &self.pos),
            (0x28, &self.vec),
            (0x30, &[self.speed]),
            (0x34, &self.horizon),
            (0x3C, &self.hori_vec),
            (0x44, &[self.hori_speed]),
            (0x48, &[self.dist]),
            (0x4C, &[self.dist_vec]),
            (0x50, &[self.dist_speed]),
            (0x54, &self.acc_vertical),
            (0x60, &self.stick),
            (0x68, &self.nunchuk_acc),
            (0x74, &[self.nunchuk_acc_value]),
            (0x78, &[self.nunchuk_acc_speed]),
        ];
        for (at, values) in floats {
            for (i, v) in values.iter().enumerate() {
                put(at + 4 * i, v.to_bits());
            }
        }
        // (In the Nunchuk's place.)
        if let Some((held, [trig, release])) = &self.classic {
            let [l, r] = held.triggers;
            let floats = [held.left, held.right, [l, r]].concat();
            for (i, word) in [held.buttons, *trig, *release].into_iter().chain(floats.into_iter().map(f32::to_bits)).enumerate() {
                b[0x60 + 4 * i..0x64 + 4 * i].copy_from_slice(&word.to_be_bytes());
            }
        }
        b[0x5C] = self.dev_type;
        b[0x5D] = self.wpad_err as u8;
        b[0x5E] = self.dpd_valid_fg as u8;
        b[0x5F] = self.data_format;
        b
    }
}

/// The game's button bits for a [`Remote`]'s buttons.
pub fn buttons(held: u32) -> u32 {
    const MAP: [(u32, u32); 12] = [
        (button::A, bits::A),
        (button::B, bits::B),
        (button::ONE, bits::ONE),
        (button::TWO, bits::TWO),
        (button::PLUS, bits::PLUS),
        (button::MINUS, bits::MINUS),
        (button::UP, bits::UP),
        (button::DOWN, bits::DOWN),
        (button::LEFT, bits::LEFT),
        (button::RIGHT, bits::RIGHT),
        (button::Z, bits::Z),
        (button::C, bits::C),
    ];
    MAP.iter().filter(|(from, _)| held & from != 0).fold(0, |acc, (_, to)| acc | to)
}

fn length(v: &[f32]) -> f32 {
    v.iter().map(|x| x * x).sum::<f32>().sqrt()
}

fn distance(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum::<f32>().sqrt()
}

/// What a remote held as a gamepad is leant ([`crate::motion::lean`]: rolled right, tipped
/// forwards) feels of its own weight. (On KPAD's axes: x falls with a roll to the right, and a
/// remote pointed at the ceiling feels it all along -z.)
fn leant([roll, tip]: [f32; 2]) -> [f32; 3] {
    [-roll.sin(), -roll.cos() * tip.cos(), roll.cos() * tip.sin()]
}

/// How far the wheel turns with the stick pushed all the way.
pub const WHEEL_FULL_TURN: f32 = 50.0 * std::f32::consts::PI / 180.0;

/// The acceleration of a remote held sideways as a wheel, upright, its pointer end to the
/// left and its buttons to the player, turned `turn` radians clockwise as the player sees it:
/// level, the pull is along its width.
fn wheel_turned(turn: f32) -> [f32; 3] {
    [turn.cos(), 0.0, -turn.sin()]
}

/// What the player does with a remote pointed at the screen and a Nunchuk, as the hands do
/// it with a remote held sideways: A (and 2) drives on 2, B (and 1) is 1, Z and C are the B
/// trigger under the fingers, the D-pad is turned a quarter to the left with the remote, the
/// stick turns the wheel (the turn, in radians, beside it) and moves nothing else.
fn sideways(remote: &Remote) -> (Remote, f32) {
    use button as b;
    let held = remote.buttons;
    let mut buttons = held & (b::PLUS | b::MINUS | b::HOME);
    for (from, to) in [
        (b::A | b::TWO, b::TWO),
        (b::B | b::ONE, b::ONE),
        (b::Z | b::C, b::B),
        (b::UP, b::RIGHT),
        (b::DOWN, b::LEFT),
        (b::LEFT, b::UP),
        (b::RIGHT, b::DOWN),
    ] {
        if held & from != 0 {
            buttons |= to;
        }
    }
    let turn = remote.stick[0].clamp(-1.0, 1.0) * WHEEL_FULL_TURN;
    (Remote { buttons, stick: [0.0; 2], ..*remote }, turn)
}

/// KPAD's tilt summary of an acceleration: (horizontal part, -z) over the length.
fn vertical(acc: [f32; 3]) -> [f32; 2] {
    let len = length(&acc);
    if len == 0.0 {
        return [1.0, 0.0];
    }
    [(acc[0] * acc[0] + acc[1] * acc[1]).sqrt() / len, -acc[2] / len]
}

/// Builds status records from the player's input, keeping what KPAD keeps between reads:
/// the previous buttons, the pointer, motion, and samples owed. (The auto-repeat state lives
/// in the game's KPAD block, where `KPADSetBtnRepeat` resets it, and is passed to each read.)
#[derive(Clone, Debug)]
pub struct Synth {
    prev_hold: u32,
    prev_classic: u32,
    /// Samples owed for elapsed time (can dip below zero after a read that had to return one
    /// sample early).
    owed: f64,
    /// Last pointer position (kept while the pointer is off screen, as KPAD does).
    pos: Option<[f32; 2]>,
    /// The pointer was on screen at the last read.
    pointing: bool,
    acc: [f32; 3],
    nunchuk_acc: [f32; 3],
    swing: Swing,
    /// Which way the hands go in this read, with [`Swing::UpAndDown`].
    up: bool,
    /// The remote's shake, and with [`Swing::Together`] the Nunchuk's too.
    shake: Shaker,
    /// The Nunchuk's own, with [`Swing::EachHand`].
    nunchuk_shake: Shaker,
    hands: Hands,
    /// A Nunchuk is plugged in (the first player's remote); the second player's has none.
    nunchuk: bool,
    /// The last record was a real remote's, and what that remote felt at the end of the last
    /// read (see [`crate::wiimote::Real::at`]).
    was_real: bool,
    real_before: Moment,
    /// What is left of the step between the made-up acceleration and a real remote's since one
    /// took over from the other, and for how many samples more (see [`CARRY_SAMPLES`]).
    carry: Moment,
    carry_left: u32,
    /// A gamepad's lean tilts the remote in the records, and did in the last one.
    tilts: bool,
    was_leant: bool,
    /// The remote is held sideways, as a wheel (see [`Synth::held_sideways`]).
    sideways: bool,
}

impl Default for Synth {
    fn default() -> Self {
        Self::new()
    }
}

impl Synth {
    pub fn new() -> Self {
        Self {
            prev_hold: 0,
            prev_classic: 0,
            owed: 0.0,
            pos: None,
            pointing: false,
            acc: REST,
            nunchuk_acc: REST,
            swing: Swing::Together,
            up: false,
            shake: Shaker::STILL,
            nunchuk_shake: Shaker::STILL,
            hands: Hands::STILL,
            nunchuk: true,
            was_real: false,
            tilts: false,
            was_leant: false,
            sideways: false,
            real_before: Moment::REST,
            carry: Moment { acc: [0.0; 3], nunchuk_acc: [0.0; 3] },
            carry_left: 0,
        }
    }

    /// A remote with no Nunchuk: its records say so, and carry no stick.
    pub fn core() -> Self {
        Self { nunchuk: false, ..Self::new() }
    }

    /// How a shake asked for by a key or a button moves the hands.
    pub fn swinging(self, swing: Swing) -> Self {
        Self { swing, ..self }
    }

    /// Whether a gamepad's lean ([`Remote::lean`]) tilts the remote in its records.
    pub fn tilting(self, tilts: bool) -> Self {
        Self { tilts, ..self }
    }

    /// A remote alone, held sideways as a wheel (Mario Kart Wii's): what the player does with a
    /// remote pointed at the screen and a Nunchuk becomes what the hands do with the wheel (see
    /// [`sideways`]). A real remote's buttons and motion are its own, held as the player holds it.
    pub fn held_sideways(self, sideways: bool) -> Self {
        if sideways { Self { sideways, nunchuk: false, ..self } } else { Self { sideways, ..self } }
    }

    /// Records for one read, newest first: as many as `elapsed` seconds of 200 Hz sampling
    /// owe, at least one (the game treats a read without records as a stalled remote) and at
    /// most `max`. Advances the channel's auto-repeat state by the samples returned.
    pub fn read(&mut self, remote: &Remote, elapsed: f64, max: usize, repeat: &mut Repeat) -> Vec<Status> {
        if max == 0 {
            return Vec::new();
        }
        let turned = (self.sideways && remote.real.is_none() && remote.classic.is_none()).then(|| sideways(remote));
        let (remote, wheel) = match &turned {
            Some((turned, wheel)) => (turned, Some(*wheel)),
            None => (remote, None),
        };
        self.owed += elapsed.max(0.0) * SAMPLE_RATE;
        let n = (self.owed.floor().max(1.0) as usize).min(max).min(MAX_PER_READ);
        self.owed = (self.owed - n as f64).clamp(-1.0, 1.0);

        // Buttons: one set per read, as KPAD computes them from the newest report.
        let hold = buttons(remote.buttons);
        let trig = hold & !self.prev_hold;
        let release = self.prev_hold & !hold;
        self.prev_hold = hold;
        let classic = remote.classic.map(|held| {
            let before = std::mem::replace(&mut self.prev_classic, held.buttons);
            (held, [held.buttons & !before, before & !held.buttons])
        });
        let nunchuk = self.nunchuk && classic.is_none();
        let hold = if repeat.step(hold, trig, release, n) { hold | bits::REPEAT } else { hold };

        // Glide from the last position only while pointing continues; a pointer coming back on
        // screen appears where it is.
        let start = match (self.pos, remote.pointer) {
            (Some(p), Some(_)) if self.pointing => p,
            (_, Some(target)) => target,
            (p, None) => p.unwrap_or([0.0, 0.0]),
        };
        let mut prev_pos = start;
        // (Turned once a read: a game that compares what it read with the frame before sees each.)
        self.up = !self.up;
        let mut out = Vec::with_capacity(n);
        let add = |a: [f32; 3], b: [f32; 3]| [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
        let less = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        // A real remote that was not read until now starts from where it is, not from where it
        // was when it was last read.
        if let Some(real) = remote.real.filter(|_| !self.was_real) {
            self.real_before = if real.count > 0 { real.moments[0] } else { real.last };
        }
        // The wheel's turn is a lean of its own, with the gamepad's added to it.
        let lean = remote.lean.filter(|_| self.tilts && remote.real.is_none());
        let lean = wheel.map(|turn| lean.map_or(turn, |[roll, _]| turn + roll)).map(|turn| [turn, 0.0]).or(lean.filter(|_| !self.sideways));
        for i in 0..n {
            // Motion: start a shake when asked and allowed.
            let (shaking, nunchuk_shaking, together) = match self.swing {
                Swing::Together | Swing::UpAndDown => (self.shake.step(remote.shake), 0, None),
                Swing::EachHand => {
                    let ([right, left], together) = self.hands.sample([remote.shake, remote.nunchuk_shake]);
                    (self.shake.throw(right), self.nunchuk_shake.push(left), together)
                }
            };
            let (acc, nunchuk_acc) = match self.swing {
                Swing::Together if shaking > 0 => (SHAKE, NUNCHUK_SHAKE),
                Swing::UpAndDown if shaking > 0 => {
                    let thrown = [0.0, if self.up { BOUNCE } else { -BOUNCE } + REST[1], 0.0];
                    (thrown, thrown)
                }
                Swing::Together | Swing::UpAndDown => (REST, REST),
                Swing::EachHand => (together.unwrap_or(thrust(shaking)), together.unwrap_or(pushed(nunchuk_shaking, self.hands.were_both, remote.stick))),
            };
            // A real remote's own acceleration, with a shake asked for by a key or a gamepad
            // button added to it.
            // (No axis says more than the console's library lets it: see `wiimote::protocol`.)
            let (mut acc, mut nunchuk_acc) = match &remote.real {
                Some(real) => {
                    let felt = real.at(&self.real_before, (i + 1) as f32 / n as f32);
                    (at_most(add(felt.acc, less(acc, REST)), MOST_PULLS), at_most(add(felt.nunchuk_acc, less(nunchuk_acc, REST)), MOST_NUNCHUK_PULLS))
                }
                // A gamepad's lean, with a shake added to it the same way.
                None => match lean {
                    Some([turn, _]) if self.sideways => (at_most(add(wheel_turned(turn), less(acc, REST)), MOST_PULLS), nunchuk_acc),
                    Some(lean) => (at_most(add(leant(lean), less(acc, REST)), MOST_PULLS), nunchuk_acc),
                    None => (acc, nunchuk_acc),
                },
            };
            if (remote.real.is_some(), lean.is_some()) != (self.was_real, self.was_leant) {
                self.was_leant = lean.is_some();
                self.was_real = remote.real.is_some();
                self.carry = Moment { acc: less(self.acc, acc), nunchuk_acc: less(self.nunchuk_acc, nunchuk_acc) };
                self.carry_left = CARRY_SAMPLES;
            }
            if self.carry_left > 0 {
                self.carry_left -= 1;
                let part = self.carry_left as f32 / CARRY_SAMPLES as f32;
                acc = add(acc, self.carry.acc.map(|g| g * part));
                nunchuk_acc = add(nunchuk_acc, self.carry.nunchuk_acc.map(|g| g * part));
            }
            let acc_speed = distance(&acc, &self.acc);
            let nunchuk_acc_speed = distance(&nunchuk_acc, &self.nunchuk_acc);
            self.acc = acc;
            self.nunchuk_acc = nunchuk_acc;

            // Pointer: move evenly across this read's samples.
            let (pos, valid) = match remote.pointer {
                Some(target) => {
                    let t = (i + 1) as f32 / n as f32;
                    ([start[0] + (target[0] - start[0]) * t, start[1] + (target[1] - start[1]) * t], 2)
                }
                None => (start, 0),
            };
            let vec = if valid != 0 { [pos[0] - prev_pos[0], pos[1] - prev_pos[1]] } else { [0.0, 0.0] };
            prev_pos = pos;
            // How a real remote sees the sensor bar lie, and how far off; the made-up one is held
            // level at a usual distance.
            let (horizon, dist) = remote.real.and_then(|real| real.horizon).unwrap_or(([1.0, 0.0], POINTER_DISTANCE));

            out.push(Status {
                hold,
                trig,
                release,
                acc,
                acc_value: length(&acc),
                acc_speed,
                pos,
                vec,
                speed: length(&vec),
                horizon,
                hori_vec: [0.0, 0.0],
                hori_speed: 0.0,
                dist,
                dist_vec: 0.0,
                dist_speed: 0.0,
                acc_vertical: vertical(acc),
                dev_type: if classic.is_some() { DEV_CLASSIC } else if nunchuk { DEV_NUNCHUK } else { DEV_CORE },
                wpad_err: 0,
                dpd_valid_fg: valid,
                data_format: if classic.is_some() { FORMAT_CLASSIC_ACC_POINTER } else if nunchuk { FORMAT_NUNCHUK_ACC_POINTER } else { FORMAT_CORE_ACC_POINTER },
                stick: if nunchuk { remote.stick } else { [0.0; 2] },
                nunchuk_acc: if nunchuk { nunchuk_acc } else { [0.0; 3] },
                nunchuk_acc_value: if nunchuk { length(&nunchuk_acc) } else { 0.0 },
                nunchuk_acc_speed: if nunchuk { nunchuk_acc_speed } else { 0.0 },
                classic,
                shaking,
            });
        }
        self.pos = remote.pointer.map(|_| prev_pos).or(self.pos);
        self.pointing = remote.pointer.is_some();
        if let Some(real) = &remote.real {
            self.real_before = real.last;
        }
        out.reverse();
        out
    }
}

/// The timing of one hand's shakes.
#[derive(Clone, Debug)]
struct Shaker {
    /// Samples left in the current shake.
    left: u32,
    /// Samples since the last one started.
    since: u32,
    /// [`Shaker::throw`]: the button was down at the last sample, and a press of it has not had
    /// its throw yet.
    held: bool,
    owed: bool,
}

impl Shaker {
    const STILL: Shaker = Shaker { left: 0, since: SHAKE_PERIOD, held: false, owed: false };

    /// One sample on: starts a shake when `asked` and allowed. Which sample of a shake this is,
    /// from 1 (0: none).
    fn step(&mut self, asked: bool) -> u32 {
        self.since = self.since.saturating_add(1);
        if asked && self.left == 0 && self.since >= SHAKE_PERIOD {
            (self.left, self.since) = (SHAKE_SAMPLES, 0);
        }
        self.sample_of(SHAKE_SAMPLES)
    }

    /// As [`Shaker::step`], for a hand that throws ([`thrust`]): every press gets a throw, one
    /// that comes too soon after the last as soon as it may.
    fn throw(&mut self, asked: bool) -> u32 {
        self.throw_for(asked, THRUST_SAMPLES)
    }

    /// As [`Shaker::throw`], for the Nunchuk, which goes on to where it is pushed ([`pushed`]).
    fn push(&mut self, asked: bool) -> u32 {
        self.throw_for(asked, THRUST_SAMPLES + HOLD_SAMPLES)
    }

    fn throw_for(&mut self, asked: bool, samples: u32) -> u32 {
        self.since = self.since.saturating_add(1);
        self.owed |= asked && !self.held;
        self.held = asked;
        if self.left == 0 && (self.owed && self.since >= THRUST_PERIOD || asked && self.since >= SHAKE_PERIOD) {
            (self.left, self.since, self.owed) = (samples, 0, false);
        }
        self.sample_of(samples)
    }

    /// Counts one of the `whole` samples of the shake under way: which one it is.
    fn sample_of(&mut self, whole: u32) -> u32 {
        if self.left == 0 {
            return 0;
        }
        self.left -= 1;
        whole - self.left
    }
}

/// Both hands' buttons, told apart from one hand's: pressed within [`HANDS_APART`] of each other
/// they are one move of both hands, down and then up, before each is thrown. (Thrown straight
/// away they would be two punches: Bully takes whom it holds down, and lifts him again, by both
/// remotes at once, and a punch comes first.)
#[derive(Clone, Copy, Debug)]
struct Hands {
    held: [bool; 2],
    /// Samples a hand's press still waits for the other's, plus one (0: none waits).
    waits: [u32; 2],
    /// Samples left of the move of both hands.
    both: u32,
    /// The throws under way come after such a move.
    were_both: bool,
}

impl Hands {
    const STILL: Hands = Hands { held: [false; 2], waits: [0; 2], both: 0, were_both: false };

    /// One sample on, with the buttons as they are: which hands are to be thrown, and where both
    /// are held if they move together.
    fn sample(&mut self, asked: [bool; 2]) -> ([bool; 2], Option<[f32; 3]>) {
        for ((wait, asked), held) in self.waits.iter_mut().zip(asked).zip(self.held) {
            if asked && !held && self.both == 0 {
                *wait = HANDS_APART + 1;
            }
        }
        self.held = asked;
        if self.waits.iter().all(|&w| w > 0) {
            (self.waits, self.both, self.were_both) = ([0; 2], 2 * HOLD_SAMPLES, true);
        }
        if self.both > 0 {
            self.both -= 1;
            let way = if self.both >= HOLD_SAMPLES { DOWN } else { UP };
            // (Its last sample is each hand's press.)
            return ([self.both == 0; 2], Some(way));
        }
        let mut thrown = [false; 2];
        for ((thrown, wait), asked) in thrown.iter_mut().zip(&mut self.waits).zip(asked) {
            let waited = *wait;
            *wait = waited.saturating_sub(1);
            if waited == 1 {
                self.were_both = false;
            }
            *thrown = waited == 1 || waited == 0 && asked;
        }
        (thrown, None)
    }
}

/// A hand at rest, or at sample `n` of being thrown forward and back ([`THRUST`]).
fn thrust(n: u32) -> [f32; 3] {
    match n {
        0 => REST,
        n if n % 2 == 1 => [REST[0], REST[1], THRUST],
        _ => [REST[0], REST[1], -THRUST],
    }
}

const UP: [f32; 3] = [0.0, THRUST, 0.0];
const DOWN: [f32; 3] = [0.0, -THRUST, 0.0];

/// The Nunchuk at sample `n` of a push: thrown as [`thrust`] has it, then held where it went: up,
/// or where the stick points if it points down or to a side. Bully throws whom it holds by where
/// the Nunchuk was pushed (80021f6c): any way but straight ahead. (`after_both`: the hands moved
/// together just before, and it goes nowhere more.)
fn pushed(n: u32, after_both: bool, stick: [f32; 2]) -> [f32; 3] {
    let Some(held) = n.checked_sub(THRUST_SAMPLES + 1) else { return thrust(n) };
    let [x, y] = stick;
    match held {
        _ if after_both || held >= HOLD_SAMPLES => REST,
        _ if x.abs() > 0.6 && x.abs() > y.abs() => [THRUST.copysign(x), 0.0, 0.0],
        _ if y < -0.6 => DOWN,
        _ => UP,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_classic_controller_is_in_the_nunchuks_place() {
        let mut synth = Synth::new();
        let held = Classic { buttons: classic::A | classic::R, left: [1.0, 0.0], right: [0.0, -1.0], triggers: [0.0, 1.0] };
        let remote = Remote { classic: Some(held), ..Remote::default() };
        let first = synth.read(&remote, 0.0, 1, &mut Repeat::default())[0];
        let b = first.to_bytes();
        let word = |at: usize| u32::from_be_bytes(b[at..at + 4].try_into().unwrap());
        assert_eq!((b[0x5C], b[0x5F], word(0)), (DEV_CLASSIC, FORMAT_CLASSIC_ACC_POINTER, 0));
        assert_eq!([word(0x60), word(0x64), word(0x68)], [0x210, 0x210, 0]);
        assert_eq!([word(0x6C), word(0x78), word(0x80)].map(f32::from_bits), [1.0, -1.0, 1.0]);
        // Held on, then taken out: the Nunchuk again.
        let next = synth.read(&Remote { classic: Some(Classic::default()), ..remote }, 0.0, 1, &mut Repeat::default())[0];
        assert_eq!(next.classic.unwrap().1, [0, 0x210]);
        assert_eq!(synth.read(&Remote::default(), 0.0, 1, &mut Repeat::default())[0].dev_type, DEV_NUNCHUK);
    }

    const FRAME: f64 = 1.0 / 60.0;
    /// The game's setting: about 0.42 s to the first repeat, then every 0.085 s.
    fn game_repeat() -> Repeat {
        Repeat::new(83, 17)
    }

    fn press(buttons: u32) -> Remote {
        Remote { buttons, ..Remote::default() }
    }

    #[test]
    fn a_remote_alone_says_so_and_carries_no_stick() {
        let remote = Remote { buttons: button::A, stick: [0.5, 0.5], pointer: Some([0.1, 0.2]), shake: false, nunchuk_shake: false, lean: None, real: None, classic: None };
        let mut repeat = game_repeat();
        let alone = Synth::core().read(&remote, FRAME, 16, &mut repeat);
        let r = alone[0];
        assert_eq!((r.dev_type, r.wpad_err, r.data_format), (DEV_CORE, 0, FORMAT_CORE_ACC_POINTER));
        assert_eq!((r.hold & !bits::REPEAT, r.pos, r.dpd_valid_fg), (bits::A, [0.1, 0.2], 2));
        assert_eq!((r.stick, r.nunchuk_acc, r.nunchuk_acc_value), ([0.0; 2], [0.0; 3], 0.0));
        // The first player's still has its Nunchuk.
        let with = Synth::new().read(&remote, FRAME, 16, &mut game_repeat());
        assert_eq!((with[0].dev_type, with[0].stick), (DEV_NUNCHUK, [0.5, 0.5]));
    }

    #[test]
    fn a_leant_gamepad_tilts_the_remote_where_the_game_wants_it() {
        use std::f32::consts::FRAC_PI_2;
        let settled = |mut synth: Synth, lean: [f32; 2]| {
            let mut repeat = game_repeat();
            let remote = Remote { lean: Some(lean), ..Remote::default() };
            (0..60).map(|_| synth.read(&remote, FRAME, 16, &mut repeat)[0].acc).last().unwrap()
        };
        let near = |a: [f32; 3], b: [f32; 3]| assert!(distance(&a, &b) < 1e-3, "{a:?} {b:?}");
        near(settled(Synth::new().tilting(true), [0.0, 0.0]), REST);
        near(settled(Synth::new().tilting(true), [0.0, -FRAC_PI_2]), [0.0, 0.0, -1.0]);
        near(settled(Synth::new().tilting(true), [FRAC_PI_2, 0.0]), [-1.0, 0.0, 0.0]);
        near(settled(Synth::new(), [FRAC_PI_2, 0.0]), REST);
        // The same way round as what Galaxy 2's own reader is given for a full push (it returns
        // KPAD's x negated, z, y negated).
        for (stick, lean) in [([0.0, -1.0], [0.0, -0.8]), ([0.0, 1.0], [0.0, 0.6]), ([1.0, 0.0], [0.8, -0.4]), ([-1.0, 0.0], [-0.8, -0.4])] {
            let read = crate::tilt::acceleration(crate::tilt::Ride::Fluzzard, stick);
            let felt = leant(lean);
            let felt = [-felt[0], felt[2], -felt[1]];
            for (a, b) in read.iter().zip(felt) {
                assert!(a.abs() < 1e-3 || a.signum() == b.signum(), "{stick:?}: {read:?} {felt:?}");
            }
        }
    }

    #[test]
    fn a_remote_held_sideways_is_a_wheel_the_stick_turns() {
        let read = |remote: Remote| {
            let (mut synth, mut repeat) = (Synth::new().tilting(true).held_sideways(true), game_repeat());
            (0..60).map(|_| synth.read(&remote, FRAME, 16, &mut repeat)[0]).last().unwrap()
        };
        let near = |a: [f32; 3], b: [f32; 3]| assert!(distance(&a, &b) < 1e-3, "{a:?} {b:?}");
        // Alone, level: the pull along its width; A drives on 2, the D-pad turned with it.
        let level = read(Remote { buttons: button::A | button::UP | button::Z, stick: [0.0, 0.7], ..Remote::default() });
        assert_eq!((level.dev_type, level.stick), (DEV_CORE, [0.0; 2]));
        assert_eq!(level.hold & !bits::REPEAT, buttons(button::TWO | button::RIGHT | button::B));
        near(level.acc, [1.0, 0.0, 0.0]);
        // The stick to the right turns it clockwise, a leant gamepad further.
        let turn = WHEEL_FULL_TURN;
        near(read(Remote { stick: [1.0, 0.0], ..Remote::default() }).acc, [turn.cos(), 0.0, -turn.sin()]);
        near(read(Remote { stick: [-1.0, 0.0], ..Remote::default() }).acc, [turn.cos(), 0.0, turn.sin()]);
        near(read(Remote { stick: [0.5, 0.0], lean: Some([turn / 2.0, 0.3]), ..Remote::default() }).acc, [turn.cos(), 0.0, -turn.sin()]);
        // Not held so, the remote and Nunchuk are as they were.
        let (mut synth, mut repeat) = (Synth::new().held_sideways(false), game_repeat());
        let r = synth.read(&Remote { buttons: button::A, stick: [1.0, 0.0], ..Remote::default() }, FRAME, 16, &mut repeat)[0];
        assert_eq!((r.dev_type, r.stick, r.hold & !bits::REPEAT), (DEV_NUNCHUK, [1.0, 0.0], buttons(button::A)));
    }

    #[test]
    fn taking_up_a_leant_gamepad_is_no_shake() {
        let (mut synth, mut repeat) = (Synth::new().tilting(true), game_repeat());
        let mut last = synth.read(&Remote::default(), FRAME, 16, &mut repeat)[0].acc;
        let remote = Remote { lean: Some([1.2, -0.9]), ..Remote::default() };
        for _ in 0..60 {
            for record in synth.read(&remote, FRAME, 16, &mut repeat).iter().rev() {
                assert!(distance(&record.acc, &last) < 0.05, "{:?} {last:?}", record.acc);
                last = record.acc;
            }
        }
    }

    #[test]
    fn layout_matches_the_sdk() {
        let s = Status {
            hold: 0x800,
            acc: REST,
            pos: [0.5, -0.25],
            dist: 1.5,
            dev_type: DEV_NUNCHUK,
            wpad_err: -1,
            dpd_valid_fg: 2,
            data_format: 5,
            stick: [0.0, 1.0],
            nunchuk_acc: REST,
            ..Status::default()
        };
        let b = s.to_bytes();
        assert_eq!(&b[0..4], &[0, 0, 8, 0]);
        assert_eq!(f32::from_be_bytes(b[0x10..0x14].try_into().unwrap()), -1.0);
        assert_eq!(f32::from_be_bytes(b[0x20..0x24].try_into().unwrap()), 0.5);
        assert_eq!(f32::from_be_bytes(b[0x24..0x28].try_into().unwrap()), -0.25);
        assert_eq!(f32::from_be_bytes(b[0x48..0x4C].try_into().unwrap()), 1.5);
        assert_eq!(&b[0x5C..0x60], &[1, 0xFF, 2, 5]);
        assert_eq!(f32::from_be_bytes(b[0x64..0x68].try_into().unwrap()), 1.0);
        assert_eq!(f32::from_be_bytes(b[0x6C..0x70].try_into().unwrap()), -1.0);
        assert!(b[0x7C..].iter().all(|&x| x == 0));
    }

    #[test]
    fn about_200_samples_a_second() {
        let mut s = Synth::new();
        let total: usize = (0..60).map(|_| s.read(&Remote::default(), FRAME, 120, &mut game_repeat()).len()).sum();
        assert!((198..=202).contains(&total), "{total}");
        // Never zero, never more than asked for.
        assert_eq!(s.read(&Remote::default(), 0.0, 120, &mut game_repeat()).len(), 1);
        assert_eq!(s.read(&Remote::default(), 1.0, 2, &mut game_repeat()).len(), 2);
    }

    #[test]
    fn button_edges_and_repeat() {
        let mut s = Synth::new();
        let mut repeat = game_repeat();
        let a = press(button::A);
        let first = s.read(&a, FRAME, 120, &mut repeat);
        assert!(first.iter().all(|r| r.hold == bits::A | bits::REPEAT && r.trig == bits::A && r.release == 0));
        let mut repeats = 0;
        for _ in 0..60 {
            let r = s.read(&a, FRAME, 120, &mut repeat)[0];
            assert_eq!(r.trig, 0);
            assert_eq!(r.hold & bits::A, bits::A);
            if r.hold & bits::REPEAT != 0 {
                repeats += 1;
            }
        }
        // Held for one second: first repeat after ~0.42 s, then every ~0.085 s.
        assert!((6..=8).contains(&repeats), "{repeats}");
        // A release restarts the count and carries no repeat flag.
        let up = s.read(&Remote::default(), FRAME, 120, &mut repeat)[0];
        assert_eq!((up.hold, up.trig, up.release), (0, 0, bits::A));
        assert_eq!((repeat.count, repeat.threshold), (0, 83));
        // Repeat off.
        let mut s = Synth::new();
        let r = s.read(&a, FRAME, 120, &mut Repeat::default())[0];
        assert_eq!(r.hold, bits::A);
    }

    /// The auto-repeat state, step by step as KPAD's code runs it.
    #[test]
    fn repeat_follows_kpad() {
        const A: u32 = bits::A;
        let fires = |r: &mut Repeat, reads: usize, samples: usize| {
            let mut at = Vec::new();
            for _ in 0..reads {
                if r.step(A, 0, 0, samples) {
                    at.push(r.count);
                }
            }
            at
        };

        // A press repeats at once when a pulse is set; then the delay, then every pulse, also
        // when the delay is shorter than the pulse.
        let mut r = Repeat::new(5, 17);
        assert!(r.step(A, A, 0, 3));
        assert_eq!((r.count, r.threshold), (0, 5));
        assert_eq!(fires(&mut r, 60, 1), [5, 22, 39, 56]);
        // A release never repeats, and restarts the count.
        assert!(!r.step(0, 0, A, 1));
        assert_eq!((r.count, r.threshold), (0, 5));
        // A delay of 0 does not repeat on every read.
        let mut r = Repeat::new(0, 17);
        r.step(A, A, 0, 1);
        assert_eq!(fires(&mut r, 40, 1), [1, 17, 34]);

        // No pulse: no repeat on the press, then every read once the delay is reached.
        let mut r = Repeat::new(4, 0);
        assert!(!r.step(A, A, 0, 1));
        assert_eq!(fires(&mut r, 6, 1), [4, 5, 6]);

        // Off: never, however long the buttons are held (the count wraps before it).
        let mut r = Repeat::default();
        assert!(!r.step(A, A, 0, 1));
        assert!(fires(&mut r, 1000, 120).is_empty());

        // Long holds: count and threshold drop by 20000 together and keep the rhythm.
        let mut r = Repeat::new(10, 7);
        r.step(A, A, 0, 1);
        let mut last = None;
        for sample in 1..=30000u32 {
            if r.step(A, 0, 0, 1) {
                let gap = last.map_or(sample, |l| sample - l);
                assert_eq!(gap, if last.is_none() { 10 } else { 7 }, "at {sample}");
                last = Some(sample);
            }
        }
        assert!(r.count < Repeat::REBASE);
    }

    #[test]
    fn nunchuk_buttons_and_stick() {
        let mut s = Synth::new();
        let r = Remote { buttons: button::Z | button::C, stick: [0.0, 1.0], ..Remote::default() };
        let r = s.read(&r, FRAME, 120, &mut Repeat::default())[0];
        assert_eq!(r.hold, bits::Z | bits::C);
        assert_eq!(r.stick, [0.0, 1.0]);
        assert_eq!((r.dev_type, r.wpad_err, r.data_format), (DEV_NUNCHUK, 0, FORMAT_NUNCHUK_ACC_POINTER));
        assert_eq!(r.acc, REST);
        assert_eq!(r.acc_vertical, [1.0, 0.0]);
    }

    /// The game's swing test, run over the samples oldest first: true when the acceleration
    /// differs by `threshold` g from the sample 20 earlier. Returns how many times it turns on.
    fn swings(history: &[[f32; 3]], threshold: f32) -> usize {
        let mut count = 0;
        let mut was = false;
        for i in 20..history.len() {
            let on = distance(&history[i], &history[i - 20]) >= threshold;
            if on && !was {
                count += 1;
            }
            was = on;
        }
        count
    }

    #[test]
    fn one_press_of_shake_is_one_swing_of_each() {
        let mut s = Synth::new();
        let (mut core, mut nunchuk) = (Vec::new(), Vec::new());
        for frame in 0..90 {
            let remote = Remote { shake: frame == 10, ..Remote::default() };
            let mut read = s.read(&remote, FRAME, 120, &mut game_repeat());
            read.reverse(); // oldest first
            for r in read {
                core.push(r.acc);
                nunchuk.push(r.nunchuk_acc);
                // The twist test (z) never sees motion.
                assert_eq!(r.acc[2], 0.0);
            }
        }
        assert_eq!(swings(&core, 1.0), 1);
        assert_eq!(swings(&nunchuk, 2.0), 1);
        // The pose is held for exactly 20 samples.
        assert_eq!(core.iter().filter(|a| **a == SHAKE).count(), 20);
    }

    /// New Super Mario Bros. Wii's own test (800b6250), as its profile tells it: how many shakes
    /// it finds in the remote's acceleration as read in each frame.
    fn bounces(frames: &[[f32; 3]]) -> usize {
        let (mut count, mut moved, mut quiet, mut wait) = (0, 0, 0, 0);
        for pair in frames.windows(2) {
            if wait > 0 {
                wait -= 1;
                continue;
            }
            let [x, y, z]: [f32; 3] = std::array::from_fn(|i| (pair[1][i] - pair[0][i]).abs());
            if y < 0.28 {
                if moved != 0 {
                    quiet += 1;
                    if quiet >= 3 {
                        (moved, quiet) = (0, 0);
                    }
                }
                continue;
            }
            moved += 1;
            if moved >= 4 && !(x > y && x > z) {
                (count, moved, wait) = (count + 1, 0, 5);
            }
        }
        count
    }

    #[test]
    fn a_press_bounces_the_remote_once_for_a_game_that_counts_frames() {
        let shakes = |swing, frame_time: f64, held: std::ops::Range<usize>, lean| {
            let mut s = Synth::new().swinging(swing).tilting(true);
            let frames: Vec<_> = (0..120)
                .map(|f| s.read(&Remote { shake: held.contains(&f), lean, ..Remote::default() }, frame_time, 16, &mut game_repeat())[0].acc)
                .collect();
            bounces(&frames)
        };
        for rate in [59.94, 60.0, 61.0] {
            for lean in [None, Some([0.0, 0.0]), Some([0.8, 0.0])] {
                assert_eq!(shakes(Swing::UpAndDown, 1.0 / rate, 10..11, lean), 1, "{rate} {lean:?}");
                assert_eq!(shakes(Swing::UpAndDown, 1.0 / rate, 10..18, lean), 1, "{rate} {lean:?}");
            }
        }
        // Held down it goes on, a shake at a time; Galaxy's own shake is none here.
        assert!((4..=7).contains(&shakes(Swing::UpAndDown, FRAME, 0..120, None)));
        assert_eq!(shakes(Swing::Together, FRAME, 0..120, None), 0);
    }

    /// A real remote that felt these accelerations since the last read (the last of them, or
    /// `last`, being what it feels now), its Nunchuk lying still.
    fn real(felt: &[[f32; 3]], last: [f32; 3]) -> Remote {
        let moment = |acc: [f32; 3]| Moment { acc, nunchuk_acc: REST };
        let moments: Vec<Moment> = felt.iter().map(|acc| moment(*acc)).collect();
        Remote { real: Some(crate::wiimote::Real::of(&moments, moment(last))), ..Remote::default() }
    }

    /// Reads one frame and adds its accelerations to `history`, oldest first.
    fn frame(s: &mut Synth, remote: &Remote, history: &mut Vec<[f32; 3]>) {
        let mut read = s.read(remote, FRAME, 120, &mut game_repeat());
        read.reverse();
        history.extend(read.iter().map(|r| r.acc));
    }

    #[test]
    fn a_real_remotes_own_movement_is_what_the_records_say() {
        let mut s = Synth::new();
        let four = 4.0 / SAMPLE_RATE + 1e-9;
        // Held still and tipped: once the hand-over has faded, the records say what it feels.
        let tipped = [0.0, -0.8, 0.6];
        for _ in 0..60 {
            s.read(&real(&[tipped, tipped], tipped), FRAME, 120, &mut game_repeat());
        }
        let r = s.read(&real(&[tipped, tipped], tipped), four, 120, &mut game_repeat());
        assert_eq!(r.len(), 4);
        assert!(r.iter().all(|r| r.acc == tipped && r.acc_speed == 0.0 && (r.acc_value - 1.0).abs() < 1e-6), "{:?}", r[0].acc);
        assert_eq!((r[0].nunchuk_acc, r[0].horizon, r[0].dist), (REST, [1.0, 0.0], POINTER_DISTANCE));
        // Two reports in a read of four records: the records between lie between them, the
        // newest first, and the speed is the step from one record to the next.
        let r = s.read(&real(&[[0.2, -0.8, 0.6], [0.6, -0.8, 0.6]], tipped), four, 120, &mut game_repeat());
        let x: Vec<f32> = r.iter().rev().map(|r| r.acc[0]).collect();
        let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
        assert!(near(x[0], 0.1) && near(x[1], 0.2) && near(x[2], 0.4) && near(x[3], 0.6), "{x:?}");
        assert!(near(r[0].acc_speed, 0.2) && near(r[3].acc_speed, 0.1));
        // No report since the last read: as it was.
        let now = [0.6, -0.8, 0.6];
        let r = s.read(&real(&[], now), four, 120, &mut game_repeat());
        assert!(r.iter().all(|r| r.acc == now && r.acc_speed == 0.0));
        // A shake asked for by a key is added to what the remote feels.
        let shaken = Remote { shake: true, ..real(&[now], now) };
        let r = s.read(&shaken, four, 120, &mut game_repeat());
        assert!(near(r[0].acc[0], 0.6 + 1.5) && near(r[0].acc[1], -0.8) && near(r[0].nunchuk_acc[0], 2.1));
        // How it sees the sensor bar lie and how far off are the records' too.
        let mut seeing = real(&[now], now);
        seeing.real.as_mut().unwrap().horizon = Some(([0.0, -1.0], 2.25));
        seeing.pointer = Some([0.1, 0.1]);
        let r = s.read(&seeing, four, 120, &mut game_repeat());
        assert_eq!((r[0].horizon, r[0].dist, r[0].dpd_valid_fg), ([0.0, -1.0], 2.25, 2));
    }

    #[test]
    fn a_remote_picked_up_or_put_down_is_not_a_swing() {
        let mut s = Synth::new();
        let mut history = Vec::new();
        for _ in 0..30 {
            frame(&mut s, &Remote::default(), &mut history);
        }
        // A real remote takes over, held upside down: as far from the made-up one's rest as a
        // remote can be held. Later it is put down, and the made-up one is back.
        let upside_down = [0.0, 1.0, 0.0];
        for _ in 0..60 {
            frame(&mut s, &real(&[upside_down, upside_down], upside_down), &mut history);
        }
        assert_eq!(*history.last().unwrap(), upside_down);
        for _ in 0..60 {
            frame(&mut s, &Remote::default(), &mut history);
        }
        assert_eq!(*history.last().unwrap(), REST);
        assert_eq!(swings(&history, 1.0), 0);
        // No two neighbours are further apart than the fade's step.
        let step = history.windows(2).map(|pair| distance(&pair[0], &pair[1])).fold(0.0f32, f32::max);
        assert!(step < 0.03, "{step}");
        // One that was read before, left, and is back held another way starts from where it is.
        let on_its_side = [-1.0, 0.0, 0.0];
        let before = history.len();
        for _ in 0..60 {
            frame(&mut s, &real(&[on_its_side, on_its_side], on_its_side), &mut history);
        }
        assert_eq!(*history.last().unwrap(), on_its_side);
        assert_eq!(swings(&history[before - 20..], 1.0), 0);
    }

    #[test]
    fn a_real_shake_is_a_swing_though_the_remote_was_only_just_picked_up() {
        let mut s = Synth::new();
        let mut history = Vec::new();
        for _ in 0..30 {
            frame(&mut s, &Remote::default(), &mut history);
        }
        // Picked up with a shake: it stirs, then is thrown to the side and back.
        let still = [0.0, -1.0, 0.0];
        frame(&mut s, &real(&[[0.15, -1.0, 0.0]], still), &mut history);
        let before = history.len();
        for _ in 0..6 {
            frame(&mut s, &real(&[[2.5, -1.0, 0.0], [2.5, -1.0, 0.0]], still), &mut history);
        }
        for _ in 0..30 {
            frame(&mut s, &real(&[still, still], still), &mut history);
        }
        assert!(swings(&history, 1.0) >= 1);
        // The fade takes nothing off it worth the name.
        let most = history[before..].iter().map(|acc| acc[0]).fold(0.0f32, f32::max);
        assert!(most > 2.3, "{most}");
    }

    /// Bully's measure of a hand's shaking (801f7f10): the change of its acceleration from
    /// sample to sample, averaged over 15 with the newest counted five times over; the hand
    /// punches when it passes 1.8.
    #[test]
    fn each_hand_punches_by_itself_in_bully() {
        let punches_at = |shake: bool, nunchuk_shake: bool, pressed: &dyn Fn(usize) -> bool| {
            let mut s = Synth::new().swinging(Swing::EachHand);
            let mut repeat = game_repeat();
            let mut samples = Vec::new();
            for frame in 0..60 {
                let now = pressed(frame);
                let remote = Remote { shake: shake && now, nunchuk_shake: nunchuk_shake && now, ..Remote::default() };
                samples.extend(s.read(&remote, FRAME, 16, &mut repeat).into_iter().rev());
            }
            [|r: &Status| r.acc_speed, |r: &Status| r.nunchuk_acc_speed].map(|speed| {
                let speeds: Vec<f32> = samples.iter().map(speed).collect();
                let down: Vec<bool> = speeds.windows(15).map(|w| (w.iter().sum::<f32>() + 4.0 * w[14]) / 15.0 > 1.8).collect();
                down.windows(2).filter(|w| !w[0] && w[1]).count()
            })
        };
        let punches = |shake, nunchuk_shake| punches_at(shake, nunchuk_shake, &|f| f == 10);
        assert_eq!(punches(true, false), [1, 0]);
        assert_eq!(punches(false, true), [0, 1]);
        assert_eq!(punches(true, true), [1, 1]);
        // As a player presses: down for some frames, and again and again; each press is a blow.
        assert_eq!(punches_at(false, true, &|f| (10..50).contains(&f) && f % 10 < 4), [0, 4], "the left hand's too");
        assert_eq!(punches_at(true, false, &|f| (10..16).contains(&f)), [1, 0]);
        assert_eq!(punches_at(true, false, &|f| (10..50).contains(&f) && f % 10 < 4), [4, 0], "six a second");
        assert_eq!(punches_at(true, false, &|f| [10, 13].contains(&f)), [2, 0], "a press too soon has its blow a little later");
    }

    /// Bully's look at where the Nunchuk was pushed (80021f6c), once in each of its frames of a
    /// thirtieth of a second: it asks for more than 1.8 g to a side, 2 g down or 1.5 g up.
    #[test]
    fn the_nunchuk_is_seen_pushed_where_it_was_meant_to_go() {
        let looks = |shake: Option<usize>, nunchuk_shake: Option<usize>, stick: [f32; 2]| {
            let mut s = Synth::new().swinging(Swing::EachHand);
            let mut repeat = game_repeat();
            let mut seen = Vec::new();
            for frame in 0..40 {
                let at = |press: Option<usize>| press.is_some_and(|p| (p..p + 3).contains(&frame));
                let remote = Remote { shake: at(shake), nunchuk_shake: at(nunchuk_shake), stick, ..Remote::default() };
                let newest = s.read(&remote, FRAME * 2.0, 16, &mut repeat)[0];
                if (newest.acc[1].abs() > 1.6) != (shake.is_some() && nunchuk_shake.is_some() && newest.nunchuk_acc[1].abs() > 1.6) {
                    seen.push("apart");
                }
                let newest = newest.nunchuk_acc;
                let way = match newest {
                    [x, ..] if x > 1.8 => "right",
                    [x, ..] if x < -1.8 => "left",
                    [_, y, _] if y < -2.0 => "down",
                    [_, y, _] if y > 1.5 => "up",
                    _ => continue,
                };
                if seen.last() != Some(&way) {
                    seen.push(way);
                }
            }
            seen
        };
        for press in 5..9 {
            assert_eq!(looks(None, Some(press), [0.0, 0.0]), ["up"]);
            assert_eq!(looks(None, Some(press), [-1.0, 0.2]), ["left"]);
            assert_eq!(looks(None, Some(press), [0.9, 0.2]), ["right"]);
            assert_eq!(looks(None, Some(press), [0.0, -1.0]), ["down"]);
            assert_eq!(looks(Some(press), Some(press), [0.0, 0.0]), ["down", "up"], "both hands");
            assert_eq!(looks(Some(press + 1), Some(press), [0.0, 0.0]), ["down", "up"], "nearly at once");
            assert_eq!(looks(Some(press), None, [0.0, 0.0]), [""; 0]);
        }
    }

    #[test]
    fn holding_shake_repeats_with_gaps() {
        let mut s = Synth::new();
        let mut core = Vec::new();
        for _ in 0..120 {
            let mut read = s.read(&Remote { shake: true, ..Remote::default() }, FRAME, 120, &mut game_repeat());
            read.reverse();
            core.extend(read.iter().map(|r| r.acc));
        }
        let n = swings(&core, 1.0);
        // Two seconds of 400 samples at one shake per 70.
        assert!((5..=6).contains(&n), "{n}");
    }

    #[test]
    fn pointer_moves_evenly_and_goes_off_screen() {
        let mut s = Synth::new();
        let at = |p| Remote { pointer: Some(p), ..Remote::default() };
        let r = s.read(&at([0.0, 0.0]), FRAME, 120, &mut game_repeat());
        assert!(r.iter().all(|r| r.dpd_valid_fg == 2 && r.pos == [0.0, 0.0] && r.speed == 0.0));
        let r = s.read(&at([0.3, 0.0]), 3.0 / SAMPLE_RATE + 1e-9, 120, &mut game_repeat());
        assert_eq!(r.len(), 3);
        // Newest first: 0.3, 0.2, 0.1.
        for (rec, x) in r.iter().zip([0.3, 0.2, 0.1]) {
            assert!((rec.pos[0] - x).abs() < 1e-6 && (rec.vec[0] - 0.1).abs() < 1e-6, "{rec:?}");
        }
        let off = s.read(&Remote::default(), FRAME, 120, &mut game_repeat());
        assert!(off.iter().all(|r| r.dpd_valid_fg == 0 && r.speed == 0.0 && (r.pos[0] - 0.3).abs() < 1e-6));
        // Back on screen elsewhere: no sweep from the old spot.
        let back = s.read(&at([-0.5, 0.5]), FRAME, 120, &mut game_repeat());
        assert!(back.iter().all(|r| r.pos == [-0.5, 0.5]));
    }
}
