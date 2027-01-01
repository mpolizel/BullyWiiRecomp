//! The Wii Remotes of any game: the player's keyboard, mouse, gamepad or real Wii Remote
//! (`sb4_input`) given to the game through the console's own controller library, KPAD and WPAD,
//! which is linked into each game.
//!
//! The first player's remote is on channel 0, with a Nunchuk unless the game says otherwise
//! ([`PadLibrary::nunchuk`]); the other players' are on the next ones, the same way, while there are any
//! (the Galaxies' second player, who only points, has no Nunchuk). The
//! library's read of a remote is native here and returns records built from the player's input;
//! on the first read the game's own connect and extension callbacks are called, as the library
//! would when a remote connects. The Bluetooth stack underneath sees no remote and stays idle.
//!
//! The remote's speaker works too, where the game gives [`PadLibrary::speaker`]: the game's
//! speaker commands are answered through their callbacks a little later, as the Bluetooth link
//! would, and its sound is taken just before it is encoded and played on the PC (or, where a game
//! sends what it did not just encode, decoded from the packet as the remote would).
//!
//! What a game gives: [`PadLibrary`] (from `Port::pads`), [`crate::pad_hooks!`] and, for the
//! speaker, [`crate::speaker_hooks!`], with the hooks they define named in its configuration.

use crate::port;
use sb4_input::kpad::{self, Repeat, STATUS_SIZE, Synth};
use sb4_runtime::{Cpu, Mem, eprintln};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Where the controller library keeps what the engine reads and writes in it. Addresses are
/// this version of the game's; offsets are in a channel's block.
#[derive(Clone, Copy, Debug)]
pub struct PadLibrary {
    /// KPAD's block for channel 0; each channel's follows the one before.
    pub kpad_channel0: u32,
    pub kpad_channel_size: u32,
    /// The callback the game is told of a remote by.
    pub connect_callback: Callback,
    /// Offset of the auto-repeat state, four u16 in samples: count, threshold, then the delay
    /// and pulse set with `KPADSetBtnRepeat`.
    pub repeat: u32,
    /// The size of the records this version of the library fills: 0xF0 with the MotionPlus
    /// block, less in older ones, whose fields are taken to be the same up to there.
    pub status_size: usize,
    /// WPAD's table of every channel's block.
    pub wpad_blocks: u32,
    /// Offset in WPAD's block of the callback set with `WPADSetExtensionCallback`.
    pub extension_callback: u32,
    /// The console setting "Wii Remote rumble" as WPAD loaded it (a 32-bit BOOL).
    pub motor_enabled: Option<u32>,
    /// The video library's mark that no remote has been used since the last field
    /// (`VIResetRFIdle` clears it). While it stands, the console counts towards dimming the
    /// picture, and some games turn their sound down with it.
    pub remote_idle: Option<u32>,
    /// The first player's remote has a Nunchuk plugged in.
    pub nunchuk: bool,
    pub speaker: Option<Speaker>,
    /// The game can be played with the first remote held sideways as a wheel, without its
    /// Nunchuk, when the player's settings say so (`held_sideways`).
    pub wheel: bool,
}

/// Where a channel's connect callback is: its offset in the block of the library that has it.
#[derive(Clone, Copy, Debug)]
pub enum Callback {
    /// Set with `KPADSetConnectCallback`.
    Kpad(u32),
    /// Set with `WPADSetConnectCallback`: games whose KPAD is older and has none.
    Wpad(u32),
    /// None set: the game reads its remotes and asks `WPADProbe` whether one is there (Mario
    /// Kart Wii, whose HOME Button menu sets callbacks of its own only while it is open). A
    /// remote is there from the game's first read on.
    None,
}

/// Where the game keeps its remotes' speaker sound.
#[derive(Clone, Copy, Debug)]
pub struct Speaker {
    /// The speaker volume WPAD loaded from the console's settings (`BT.SPKV`, 0 to 127).
    pub volume: u32,
}

/// The size of the records of KPAD's first version (2006, Rayman Raving Rabbids), which differ
/// from the later ones: see [`first_version`].
pub const STATUS_2006: usize = 0x88;

/// A record as KPAD's first version had it: the kind of remote in a whole word, and what the
/// later ones have beside the kind at the end.
fn first_version(record: &[u8; STATUS_SIZE]) -> [u8; STATUS_2006] {
    let mut old = [0u8; STATUS_2006];
    old[..0x7C].copy_from_slice(&record[..0x7C]);
    old[0x5C..0x60].copy_from_slice(&u32::from(record[0x5C]).to_be_bytes());
    (old[0x84], old[0x85]) = (record[0x5E], record[0x5D]);
    old
}

/// The channels that can have a remote: one for each player.
const REMOTES: usize = sb4_input::PLAYERS;
/// The speaker's sample rate: what the library's configuration of it (rate value 2000) makes of
/// the remote's 12 MHz clock.
const SPEAKER_RATE: u32 = 6000;
/// Samples in a packet: 20 bytes of 4-bit ADPCM.
const PACKET_SAMPLES: usize = 40;
/// A packet is not accepted while this many samples (50 ms) wait to be played.
const MAX_BACKLOG: usize = 300;
/// How long the Bluetooth link takes over each speaker command.
const ENABLE_TIME: Duration = Duration::from_millis(100);
const COMMAND_TIME: Duration = Duration::from_millis(30);

const ERR_NONE: u32 = 0;
const ERR_NO_CONTROLLER: u32 = -2i32 as u32;
/// `WPADSendStreamData`'s answer when the packet cannot be taken.
const ERR_NOT_SENT: u32 = -2i32 as u32;
const WPAD_ERR_NO_CONTROLLER: u8 = -1i8 as u8;

/// Defines the `hle_kpad_*` and `hle_wpad_*` functions a game's configuration names, but the
/// speaker's: `kpad_read_ex` (or `kpad_read`, which older games call), `wpad_probe`,
/// `wpad_get_info_async` and `wpad_control_motor`. Given are the translated originals of the
/// last three, which still serve the channels without a remote.
#[macro_export]
macro_rules! pad_hooks {
    (probe: $probe:ident, get_info_async: $info:ident, control_motor: $motor:ident $(,)?) => {
        unsafe extern "Rust" {
            safe fn $probe(c: &mut $crate::Cpu);
            safe fn $info(c: &mut $crate::Cpu);
            safe fn $motor(c: &mut $crate::Cpu);
        }

        #[unsafe(no_mangle)]
        pub fn hle_kpad_read_ex(c: &mut $crate::Cpu) {
            $crate::pad::read_ex(c);
        }
        #[unsafe(no_mangle)]
        pub fn hle_kpad_read(c: &mut $crate::Cpu) {
            $crate::pad::read(c);
        }
        #[unsafe(no_mangle)]
        pub fn hle_kpad_get_unified_wpad_status(c: &mut $crate::Cpu) {
            $crate::pad::unified(c);
        }
        #[unsafe(no_mangle)]
        pub fn hle_wpad_probe(c: &mut $crate::Cpu) {
            $crate::pad::probe(c, |c| $probe(c));
        }
        #[unsafe(no_mangle)]
        pub fn hle_wpad_get_info_async(c: &mut $crate::Cpu) {
            $crate::pad::get_info_async(c, |c| $info(c));
        }
        #[unsafe(no_mangle)]
        pub fn hle_wpad_control_motor(c: &mut $crate::Cpu) {
            $crate::pad::control_motor(c, |c| $motor(c));
        }
    };
}

/// Defines the hooks of the remote's speaker: `wpad_control_speaker`,
/// `wpad_is_speaker_enabled`, `wpad_can_send_stream_data`, `wpad_send_stream_data` and
/// `wenc_get_encode_data`. Given are their translated originals.
#[macro_export]
macro_rules! speaker_hooks {
    (control: $control:ident, is_enabled: $enabled:ident, can_send: $can:ident, send: $send:ident, encode: $encode:ident $(,)?) => {
        unsafe extern "Rust" {
            safe fn $control(c: &mut $crate::Cpu);
            safe fn $enabled(c: &mut $crate::Cpu);
            safe fn $can(c: &mut $crate::Cpu);
            safe fn $send(c: &mut $crate::Cpu);
            safe fn $encode(c: &mut $crate::Cpu);
        }

        #[unsafe(no_mangle)]
        pub fn hle_wpad_control_speaker(c: &mut $crate::Cpu) {
            $crate::pad::control_speaker(c, |c| $control(c));
        }
        #[unsafe(no_mangle)]
        pub fn hle_wpad_is_speaker_enabled(c: &mut $crate::Cpu) {
            $crate::pad::is_speaker_enabled(c, |c| $enabled(c));
        }
        #[unsafe(no_mangle)]
        pub fn hle_wpad_can_send_stream_data(c: &mut $crate::Cpu) {
            $crate::pad::can_send_stream_data(c, |c| $can(c));
        }
        #[unsafe(no_mangle)]
        pub fn hle_wpad_send_stream_data(c: &mut $crate::Cpu) {
            $crate::pad::send_stream_data(c, |c| $send(c));
        }
        #[unsafe(no_mangle)]
        pub fn hle_wenc_get_encode_data(c: &mut $crate::Cpu) {
            $crate::pad::encode(c, |c| $encode(c));
        }
    };
}

/// A translated function of the game.
type Original = fn(&mut Cpu);

impl PadLibrary {
    /// KPAD's block for `chan`.
    pub fn kpad_block(&self, chan: u32) -> u32 {
        self.kpad_channel0 + self.kpad_channel_size * chan
    }

    /// The game's connect callback for `chan`, once it is set.
    fn connect(&self, mem: Mem, chan: u32) -> Option<u32> {
        match self.connect_callback {
            Callback::Kpad(offset) => pointer(mem, self.kpad_block(chan) + offset),
            Callback::Wpad(offset) => pointer(mem, self.wpad_blocks + 4 * chan).and_then(|block| pointer(mem, block + offset)),
            Callback::None => None,
        }
    }

    /// What is plugged into the remote on `chan`.
    fn device(&self, chan: u32) -> u8 {
        if CLASSIC.get(chan as usize).is_some_and(|c| c.load(Ordering::Acquire)) {
            return kpad::DEV_CLASSIC;
        }
        if self.nunchuk && (chan == 0 || !sb4_settings::profile().co_star) && !self.sideways() { kpad::DEV_NUNCHUK } else { kpad::DEV_CORE }
    }

    /// The remotes are held sideways, as a wheel.
    fn sideways(&self) -> bool {
        self.wheel && sb4_input::held_sideways()
    }
}

fn library() -> &'static PadLibrary {
    port().pads().expect("a game whose controller functions are hooked says where they keep things (`Port::pads`)")
}

/// Each channel's virtual remote has been announced to the game.
static CONNECTED: [AtomicBool; REMOTES] = [const { AtomicBool::new(false) }; REMOTES];

/// What is plugged into each channel's remote is a Classic Controller, as last read.
static CLASSIC: [AtomicBool; REMOTES] = [const { AtomicBool::new(false) }; REMOTES];

/// Takes what is plugged into the remote on `chan` now, and tells the game when it changed, as the
/// library does.
fn plug(c: &mut Cpu, chan: u32, classic: bool) {
    let Some(before) = CLASSIC.get(chan as usize).map(|was| was.swap(classic, Ordering::AcqRel)) else { return };
    if before == classic || !connected(chan) {
        return;
    }
    let (mem, library) = (c.mem, library());
    if let Some(extension) = pointer(mem, library.wpad_blocks + 4 * chan).and_then(|block| pointer(mem, block + library.extension_callback)) {
        call_guest(c, extension, chan, library.device(chan) as u32);
    }
    eprintln!("[input] player {}'s Wii Remote has {}", chan + 1, if classic { "a Classic Controller" } else { "no Classic Controller any more" });
}

/// Whether `chan` has a virtual remote the game knows of.
fn connected(chan: u32) -> bool {
    CONNECTED.get(chan as usize).is_some_and(|c| c.load(Ordering::Acquire))
}

struct Reader {
    synth: Synth,
    /// Its remote is held sideways (`PadLibrary::sideways`).
    sideways: bool,
    last_read: Option<Instant>,
}

static READERS: Mutex<[Option<Reader>; REMOTES]> = Mutex::new([const { None }; REMOTES]);

fn readers() -> MutexGuard<'static, [Option<Reader>; REMOTES]> {
    READERS.lock().unwrap_or_else(|e| e.into_inner())
}

/// A pointer or function address read from the game's memory, if it is there and not null.
fn pointer(mem: Mem, addr: u32) -> Option<u32> {
    Mem::is_ram(addr, 4).then(|| mem.r32(addr)).filter(|&p| p != 0)
}

/// Calls a guest function with two arguments, leaving every register as it was.
fn call_guest(c: &mut Cpu, function: u32, a: u32, b: u32) {
    let saved = c.save_registers();
    c.r[3] = a;
    c.r[4] = b;
    c.lr = 0;
    c.call_indirect(function);
    c.restore_registers(&saved);
}

/// Tells the game a remote is on `chan`, through the callbacks it registered. Waits until it
/// has registered the first and says it is ready for it (`Port::pads_ready`).
fn announce(c: &mut Cpu, chan: u32) {
    let (mem, library) = (c.mem, library());
    let connect = library.connect(mem, chan);
    if (connect.is_none() && !matches!(library.connect_callback, Callback::None)) || !port().pads_ready(&mem) {
        return;
    }
    // Set first: the connect handler may ask for battery information, answered below.
    CONNECTED[chan as usize].store(true, Ordering::Release);
    // Remote connected (reason 0).
    if let Some(connect) = connect {
        call_guest(c, connect, chan, 0);
    }
    let device = library.device(chan);
    let extension = pointer(mem, library.wpad_blocks + 4 * chan).and_then(|block| pointer(mem, block + library.extension_callback));
    if let Some(extension) = extension {
        call_guest(c, extension, chan, device as u32);
    }
    let with = match device {
        kpad::DEV_NUNCHUK => " with Nunchuk",
        kpad::DEV_CLASSIC => " with Classic Controller",
        _ => "",
    };
    let told = if extension.is_some() { "" } else { " (the game set no extension callback)" };
    match chan {
        0 => eprintln!("[input] Wii Remote{with} connected on channel 0{told}"),
        _ => eprintln!("[input] player {}'s Wii Remote{with} connected on channel {chan}{told}", chan + 1),
    }
}

/// Tells the game of the remote on `chan` if there is one it does not know of yet: for a game
/// that reads a remote only once its connect callback has run (Rayman Origins), from a hook on
/// a function of its own that it calls every frame. Other games learn of it at their first read.
pub fn announce_if_present(c: &mut Cpu, chan: u32) {
    if !connected(chan) && sb4_input::player_there(chan as usize) {
        announce(c, chan);
    }
}

/// Tells the game the remote on `chan` is gone (a player left), as the library does
/// when a remote's link drops, and forgets what was kept for it.
fn withdraw(c: &mut Cpu, chan: u32) {
    CONNECTED[chan as usize].store(false, Ordering::Release);
    readers()[chan as usize] = None;
    *link(chan) = Link::new();
    // Its motor stops with it: the game's later word to stop it goes to the remote that is
    // not there, and the player's pad would shake when it comes back.
    sb4_input::rumble_player(chan as usize, false);
    if let Some(connect) = library().connect(c.mem, chan) {
        call_guest(c, connect, chan, WPAD_ERR_NO_CONTROLLER as i8 as i32 as u32);
    }
    eprintln!("[input] player {}'s Wii Remote on channel {chan} is gone", chan + 1);
}

/// `KPADReadEx(chan, KPADStatus* records, u32 length, s32* result) -> count`.
pub fn read_ex(c: &mut Cpu) {
    let result = c.r[6];
    read_into(c, result);
}

/// `KPADRead(chan, KPADStatus* records, u32 length) -> count`.
pub fn read(c: &mut Cpu) {
    read_into(c, 0);
}

/// The records last given to each channel's reads, newest first: what
/// `KPADGetUnifiedWpadStatus` answers with (see [`unified`]).
static LATEST: Mutex<[Vec<kpad::Status>; REMOTES]> = Mutex::new([const { Vec::new() }; REMOTES]);

/// Where a `KPADUnifiedWpadStatus` has its format, after the largest status of WPAD's: with the
/// library that knows the MotionPlus, and in the ones before. It is two bytes longer than that.
const UNIFIED_FORMAT: u32 = 0x40;
const UNIFIED_FORMAT_OLD: u32 = 0x36;

/// A Classic Controller's stick, as WPAD has it raw: past the deadzone each axis loses (60), 254 is
/// a full push (what `WPADClampStick` keeps, 801cb5d4 in Mario Kart Wii).
fn raw_stick(v: f32) -> u16 {
    if v == 0.0 { 0 } else { (v.signum() * (60.0 + v.abs() * 254.0)).round() as i16 as u16 }
}

/// Counts of the accelerometers' raw readings in one g: the remote's and the Nunchuk's (those of
/// the calibration Dolphin gives its remotes: 0x9A and 0xB3 against 0x80, in 10 bits).
const REMOTE_COUNTS: f32 = 104.0;
const NUNCHUK_COUNTS: f32 = 204.0;
/// A shake's swing in WPAD's raw reports: this many g up and back to rest, for this many
/// samples each. Donkey Kong Country Returns sorts swings by their direction (8038a350, 803853c0)
/// into motion "buttons"; the one its levels start on (its door, its slap) is a jerk up, bit
/// 0x100 of the flags it keeps from the raw reports.
const SWING: f32 = 4.0;
const REST: [f32; 3] = [0.0, -1.0, 0.0];
const SWING_SAMPLES: u32 = 8;

/// `KPADGetUnifiedWpadStatus(chan, KPADUnifiedWpadStatus* statuses, u32 count)`: WPAD's own
/// reports of the latest samples, newest first, which on a console KPAD's sampling callback
/// keeps. Here they are made from the records last read: buttons, the raw accelerations of the
/// remote and the Nunchuk, and the stick. Donkey Kong Country Returns reads its shakes from
/// them (the raw acceleration, not KPAD's), and waits at the start of a level for one.
pub fn unified(c: &mut Cpu) {
    let (chan, out, count) = (c.r[3], c.r[4], c.r[5]);
    let mem = c.mem;
    let latest = LATEST.lock().unwrap_or_else(|e| e.into_inner());
    let records = latest.get(chan as usize).map_or(&[][..], |r| r.as_slice());
    let format = if library().status_size == STATUS_SIZE { UNIFIED_FORMAT } else { UNIFIED_FORMAT_OLD };
    let size = format + 2;
    let raw = |g: f32, counts: f32| ((g * counts).round().clamp(-512.0, 511.0) as i16) as u16;
    for i in 0..count {
        let at = out + i * size;
        if !Mem::is_ram(at, size) {
            break;
        }
        mem.write_bytes(at, &[0u8; UNIFIED_FORMAT as usize + 2][..size as usize]);
        let Some(r) = records.get(i as usize).or(records.last()).filter(|_| connected(chan)) else {
            mem.w8(at + 0x29, WPAD_ERR_NO_CONTROLLER as u8);
            continue;
        };
        mem.w16(at, r.hold as u16);
        // WPAD's axes: x to the left as KPAD's is to the right, y along the remote (KPAD's z),
        // z out of its face (KPAD's y the other way); at rest face up, z reads one g.
        let axes = |a: [f32; 3], counts: f32| [raw(-a[0], counts), raw(a[2], counts), raw(-a[1], counts)];
        // A shake asked for by a key or a button jerks both up, against gravity, and back to rest,
        // as a hand does (KPAD's record holds only a pose: see `kpad::Status::shaking`).
        let swing = |a: [f32; 3]| match r.shaking {
            0 => a,
            n if (n - 1) / SWING_SAMPLES % 2 == 0 => [a[0], a[1] + SWING, a[2]],
            _ => REST,
        };
        for (k, v) in axes(swing(r.acc), REMOTE_COUNTS).into_iter().enumerate() {
            mem.w16(at + 2 + 2 * k as u32, v);
        }
        mem.w8(at + 0x28, r.dev_type);
        mem.w8(at + 0x29, r.wpad_err as u8);
        if r.dev_type == kpad::DEV_NUNCHUK {
            for (k, v) in axes(swing(r.nunchuk_acc), NUNCHUK_COUNTS).into_iter().enumerate() {
                mem.w16(at + 0x2A + 2 * k as u32, v);
            }
            mem.w8(at + 0x30, (r.stick[0] * 127.0).round() as i8 as u8);
            mem.w8(at + 0x31, (r.stick[1] * 127.0).round() as i8 as u8);
        }
        if let Some((held, _)) = r.classic {
            mem.w16(at + 0x2A, held.buttons as u16);
            for (k, v) in [held.left, held.right].concat().into_iter().enumerate() {
                mem.w16(at + 0x2C + 2 * k as u32, raw_stick(v));
            }
            mem.write_bytes(at + 0x34, &held.triggers.map(|pressed| (pressed * 255.0) as u8));
        }
        mem.w8(at + format, r.data_format);
    }
}

/// Fills the records newest first.
fn read_into(c: &mut Cpu, result: u32) {
    let (chan, records, length) = (c.r[3], c.r[4], c.r[5]);
    let (mem, library) = (c.mem, library());
    if chan == 0 {
        port().before_pad_read();
    }
    // The first player's remote is always there; another's while there is that player.
    let remote = sb4_input::sample_player(chan as usize);
    if let Some(remote) = &remote {
        plug(c, chan, remote.classic.is_some());
    }
    match remote {
        Some(_) if !connected(chan) => announce(c, chan),
        None if connected(chan) => withdraw(c, chan),
        _ => {}
    }
    // (The first player's records are made from the first read on, announced or not.)
    let Some(remote) = remote.filter(|_| chan == 0 || connected(chan)) else {
        // No remote: what KPAD writes when the probe finds nothing.
        if length > 0 && library.status_size == STATUS_2006 {
            mem.w32(records + 0x5C, u32::from(kpad::DEV_NONE));
            mem.w8(records + 0x85, WPAD_ERR_NO_CONTROLLER);
        } else if length > 0 {
            mem.w8(records + 0x5C, kpad::DEV_NONE);
            mem.w8(records + 0x5D, WPAD_ERR_NO_CONTROLLER);
            mem.w8(records + 0x5F, 0);
        }
        if result != 0 {
            mem.w32(result, ERR_NO_CONTROLLER);
        }
        c.r[3] = 0;
        return;
    };
    finish_speaker_commands(c, chan);
    // The library, which sees no remote here, never says that one is used. Nothing dims here,
    // so the remote always counts as used.
    if let Some(idle) = library.remote_idle {
        mem.w32(idle, 0);
    }
    port().pad_read(chan, &remote);

    let repeat_at = library.kpad_block(chan) + library.repeat;
    let mut repeat = Repeat {
        count: mem.r16(repeat_at),
        threshold: mem.r16(repeat_at + 2),
        delay: mem.r16(repeat_at + 4),
        pulse: mem.r16(repeat_at + 6),
    };
    let samples = {
        let mut readers = readers();
        // Made anew when the player takes the remote the other way round in the settings.
        let sideways = library.sideways();
        let slot = &mut readers[chan as usize];
        if slot.as_ref().is_some_and(|reader| reader.sideways != sideways) {
            *slot = None;
        }
        let reader = slot.get_or_insert_with(|| {
            let synth = if library.device(chan) != kpad::DEV_CORE { Synth::new() } else { Synth::core() };
            Reader { synth: synth.swinging(sb4_settings::profile().swing).tilting(port().pads_tilt()).held_sideways(sideways), sideways, last_read: None }
        });
        let now = Instant::now();
        let elapsed = reader.last_read.map_or(0.0, |t| (now - t).as_secs_f64());
        reader.last_read = Some(now);
        reader.synth.read(&remote, elapsed, length as usize, &mut repeat)
    };
    mem.w16(repeat_at, repeat.count);
    mem.w16(repeat_at + 2, repeat.threshold);
    if let Some(slot) = LATEST.lock().unwrap_or_else(|e| e.into_inner()).get_mut(chan as usize) {
        slot.clone_from(&samples);
    }
    let size = library.status_size.min(STATUS_SIZE);
    for (i, record) in samples.iter().enumerate() {
        let (at, record) = (records + (i * size) as u32, record.to_bytes());
        if size == STATUS_2006 {
            mem.write_bytes(at, &first_version(&record));
        } else {
            mem.write_bytes(at, &record[..size]);
        }
    }
    if result != 0 {
        mem.w32(result, ERR_NONE);
    }
    c.r[3] = samples.len() as u32;
}

/// `WPADProbe(chan, u32* type) -> s32`.
pub fn probe(c: &mut Cpu, original: Original) {
    // A game with no connect callback learns of a remote by asking here before it reads one.
    if matches!(library().connect_callback, Callback::None) && c.r[3] < REMOTES as u32 {
        announce_if_present(c, c.r[3]);
    }
    if !connected(c.r[3]) {
        return original(c);
    }
    if c.r[4] != 0 {
        c.mem.w32(c.r[4], library().device(c.r[3]) as u32);
    }
    c.r[3] = ERR_NONE;
}

/// `WPADGetDataFormat(chan) -> u32`: what a remote with a Classic Controller reports.
pub fn get_data_format(c: &mut Cpu, original: Original) {
    if connected(c.r[3]) && library().device(c.r[3]) == kpad::DEV_CLASSIC {
        c.r[3] = kpad::FORMAT_CLASSIC_ACC_POINTER as u32;
    } else {
        original(c);
    }
}

/// `WPADGetInfoAsync(chan, WPADInfo* info, callback) -> s32`: a virtual remote answers at once
/// with a full battery and its pointer on. A real Wii Remote that plays this player answers
/// with its own battery.
pub fn get_info_async(c: &mut Cpu, original: Original) {
    let (chan, info, callback) = (c.r[3], c.r[4], c.r[5]);
    if !connected(chan) {
        return original(c);
    }
    if info != 0 {
        let mem = c.mem;
        // dpd, speaker, attach, lowBat, nearempty (BOOL); battery 0-4, led, protocol, firmware.
        let speaker = link(chan).enabled as u32;
        let attached = (library().device(chan) != kpad::DEV_CORE) as u32;
        let (battery, low) = sb4_input::real_battery(chan as usize).unwrap_or((4, false));
        let (battery, low) = (battery.min(4), (low || battery == 0) as u32);
        for (offset, value) in [(0x00, 1), (0x04, speaker), (0x08, attached), (0x0C, low), (0x10, 0)] {
            mem.w32(info + offset, value);
        }
        mem.write_bytes(info + 0x14, &[battery, 0x1, 0, 0]);
    }
    if callback != 0 {
        call_guest(c, callback, chan, ERR_NONE);
    }
    c.r[3] = ERR_NONE;
}

/// `WPADControlMotor(chan, cmd)`: channel 0's motor is the first player's gamepad's or real
/// remote's, each other channel's its player's.
pub fn control_motor(c: &mut Cpu, original: Original) {
    if !connected(c.r[3]) {
        return original(c);
    }
    let on = c.r[4] == 1 && library().motor_enabled.is_none_or(|enabled| c.mem.r32(enabled) != 0);
    sb4_input::rumble_player(c.r[3] as usize, on);
}

// ---- The speaker -------------------------------------------------------------------------------

/// `WPADControlSpeaker(chan, command, callback) -> s32`: a virtual remote takes the command and
/// answers through the callback a little later.
pub fn control_speaker(c: &mut Cpu, original: Original) {
    let (chan, command, callback) = (c.r[3], c.r[4], c.r[5]);
    if !connected(chan) {
        return original(c);
    }
    let answered = link(chan).order(command, callback, Instant::now());
    if let Some(done) = answered.filter(|done| done.callback != 0) {
        call_guest(c, done.callback, chan, ERR_NONE);
    }
    c.r[3] = ERR_NONE;
}

/// `WPADIsSpeakerEnabled(chan) -> BOOL`.
pub fn is_speaker_enabled(c: &mut Cpu, original: Original) {
    if !connected(c.r[3]) {
        return original(c);
    }
    c.r[3] = link(c.r[3]).enabled as u32;
}

/// `WPADCanSendStreamData(chan) -> BOOL`: the speaker is on, and the host is not already
/// holding more than it should (the console's queue to the remote is short too).
pub fn can_send_stream_data(c: &mut Cpu, original: Original) {
    if !connected(c.r[3]) {
        return original(c);
    }
    let chan = c.r[3];
    let streaming = link(chan).streaming();
    c.r[3] = (streaming && crate::speaker_backlog(chan) < MAX_BACKLOG) as u32;
}

/// Packets just encoded: where their ADPCM was written, and the samples they were made from.
/// Every game has its own place for its encoders' state, so a packet is known by its bytes'.
static ENCODED: Mutex<VecDeque<(u32, [i16; PACKET_SAMPLES])>> = Mutex::new(VecDeque::new());
/// Kept until sent: a packet for each of the console's four remotes, twice over.
const ENCODED_KEPT: usize = 8;

fn encoded() -> MutexGuard<'static, VecDeque<(u32, [i16; PACKET_SAMPLES])>> {
    ENCODED.lock().unwrap_or_else(|e| e.into_inner())
}

/// `WENCGetEncodeData(info, first, pcm, samples, out)`: the game encodes each 40-sample
/// packet of its remote sound mix to 4-bit ADPCM just before sending it. The clean samples are
/// kept for the send that follows; the encoding runs as ever, so the game's own state stays
/// as it was.
pub fn encode(c: &mut Cpu, original: Original) {
    let (pcm, count, out) = (c.r[5], c.r[6], c.r[7]);
    let mut encoded = encoded();
    // What was there is written over, whatever is encoded now.
    encoded.retain(|(at, _)| *at != out);
    if count as usize == PACKET_SAMPLES && Mem::is_ram(pcm, 2 * count) {
        let mut samples = [0i16; PACKET_SAMPLES];
        for (i, sample) in samples.iter_mut().enumerate() {
            *sample = c.mem.r16(pcm + 2 * i as u32) as i16;
        }
        encoded.push_back((out, samples));
        if encoded.len() > ENCODED_KEPT {
            encoded.pop_front();
        }
    }
    drop(encoded);
    original(c);
}

/// `WPADSendStreamData(chan, data, length) -> s32`: a packet of up to 20 bytes of ADPCM. The
/// samples it was made from are played in its place where they are known; else it is decoded, as
/// the remote does (a game may keep its sounds encoded, or send a copy).
pub fn send_stream_data(c: &mut Cpu, original: Original) {
    let (chan, data, length) = (c.r[3], c.r[4], c.r[5]);
    if !connected(chan) {
        return original(c);
    }
    let clean = {
        let mut encoded = encoded();
        encoded.iter().position(|(at, _)| *at == data).and_then(|i| encoded.remove(i)).map(|(_, samples)| samples)
    };
    let fits = length as usize <= PACKET_SAMPLES / 2 && Mem::is_ram(data, length);
    let packet = {
        let mut link = link(chan);
        (link.streaming() && fits).then(|| {
            // Decoded in any case: each packet goes on from where the one before left off.
            let decoded: Vec<i16> = (0..length).flat_map(|i| link.decoder.byte(c.mem.r8(data + i))).collect();
            match clean {
                Some(samples) if length as usize == PACKET_SAMPLES / 2 => samples.to_vec(),
                _ => decoded,
            }
        })
    };
    c.r[3] = match packet {
        Some(samples) => {
            // The remote's volume register is set from the console's speaker volume.
            let gain = library().speaker.map_or(1.0, |speaker| c.mem.r8(speaker.volume) as f32 / 127.0);
            crate::speaker_push(chan, &samples, SPEAKER_RATE, gain);
            ERR_NONE
        }
        None => ERR_NOT_SENT,
    };
}

/// The remote's decoder of its speaker's sound: Yamaha's 4-bit ADPCM, two samples a byte, the
/// high half first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Adpcm {
    sample: i32,
    step: i32,
}

impl Adpcm {
    const START: Adpcm = Adpcm { sample: 0, step: 127 };

    fn byte(&mut self, byte: u8) -> [i16; 2] {
        [self.half(byte >> 4), self.half(byte & 15)]
    }

    fn half(&mut self, code: u8) -> i16 {
        const STEP_BY: [i32; 8] = [230, 230, 230, 230, 307, 409, 512, 614];
        let size = i32::from(code & 7);
        let change = self.step * (2 * size + 1) / 8;
        self.sample = (self.sample + if code & 8 != 0 { -change } else { change }).clamp(-0x8000, 0x7FFF);
        self.step = ((self.step * STEP_BY[size as usize]) >> 8).clamp(127, 24_576);
        self.sample as i16
    }
}

/// What a `WPADControlSpeaker` command asks of the remote's speaker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    Disable,
    Enable,
    Mute,
    Unmute,
    Play,
}

impl Order {
    fn from_command(command: u32) -> Option<Order> {
        match command {
            0 => Some(Order::Disable),
            1 | 5 => Some(Order::Enable),
            2 => Some(Order::Mute),
            3 => Some(Order::Unmute),
            4 => Some(Order::Play),
            _ => None,
        }
    }
}

/// A speaker command on its way over the Bluetooth link.
struct Command {
    order: Option<Order>,
    callback: u32,
    due: Instant,
}

/// A command that has taken effect: the callback to call, and whether the speaker went quiet.
#[derive(Debug, PartialEq, Eq)]
struct Done {
    callback: u32,
    silenced: bool,
}

/// The virtual remote's speaker: switched on and off by the game's commands, each answered a
/// little later and in order, as the real link would.
struct Link {
    enabled: bool,
    playing: bool,
    muted: bool,
    commands: VecDeque<Command>,
    /// Where the sound has got to, for the packet that comes next.
    decoder: Adpcm,
}

static LINKS: [Mutex<Link>; REMOTES] = [const { Mutex::new(Link::new()) }; REMOTES];

impl Link {
    const fn new() -> Link {
        Link { enabled: false, playing: false, muted: false, commands: VecDeque::new(), decoder: Adpcm::START }
    }

    /// Takes a command. Switching off a speaker that is off is answered at once (the returned
    /// `Done`), as the library does; the rest finish after the link's time.
    fn order(&mut self, command: u32, callback: u32, now: Instant) -> Option<Done> {
        let order = Order::from_command(command);
        if order == Some(Order::Disable) && !self.enabled && self.commands.is_empty() {
            return Some(Done { callback, silenced: false });
        }
        let time = if order == Some(Order::Enable) { ENABLE_TIME } else { COMMAND_TIME };
        let start = self.commands.back().map_or(now, |last| last.due.max(now));
        self.commands.push_back(Command { order, callback, due: start + time });
        None
    }

    /// Applies the commands whose time has come, oldest first.
    fn finish(&mut self, now: Instant) -> Vec<Done> {
        let mut done = Vec::new();
        while self.commands.front().is_some_and(|command| command.due <= now) {
            let command = self.commands.pop_front().unwrap();
            let mut silenced = false;
            match command.order {
                Some(Order::Enable) => (self.enabled, self.playing, self.muted) = (true, false, false),
                Some(Order::Play) => {
                    self.playing = self.enabled;
                    self.decoder = Adpcm::START;
                }
                Some(Order::Unmute) => self.muted = false,
                Some(Order::Mute) => (self.muted, silenced) = (true, true),
                Some(Order::Disable) => {
                    (self.enabled, self.playing, self.muted) = (false, false, false);
                    silenced = true;
                }
                None => {}
            }
            done.push(Done { callback: command.callback, silenced });
        }
        done
    }

    /// Whether sound sent now would be played.
    fn streaming(&self) -> bool {
        self.enabled && self.playing && !self.muted
    }
}

/// The speaker of the virtual remote on `chan` (one of the [`REMOTES`]).
fn link(chan: u32) -> std::sync::MutexGuard<'static, Link> {
    LINKS[chan as usize].lock().unwrap_or_else(|e| e.into_inner())
}

/// Calls the callbacks of the speaker commands that have finished, from the game's own
/// controller read (its frame loop, with interrupts as that thread has them).
///
/// Each remote's speaker is heard, the second player's too: each has its own queue on the PC,
/// mixed together, so that two remotes' sounds at once do not stretch and cut each other.
fn finish_speaker_commands(c: &mut Cpu, chan: u32) {
    let done = link(chan).finish(Instant::now());
    for done in done {
        if done.silenced {
            crate::speaker_clear(chan);
        }
        if done.callback != 0 {
            call_guest(c, done.callback, chan, ERR_NONE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn the_first_library_has_its_errors_at_the_end_of_the_record() {
        let mut record = [0u8; STATUS_SIZE];
        for (i, b) in record.iter_mut().enumerate() {
            *b = i as u8;
        }
        let old = first_version(&record);
        assert_eq!(old[..0x5C], record[..0x5C]);
        assert_eq!(old[0x5C..0x60], [0, 0, 0, 0x5C]);
        assert_eq!(old[0x60..0x7C], record[0x60..0x7C]);
        assert_eq!(old[0x7C..0x88], [0, 0, 0, 0, 0, 0, 0, 0, 0x5E, 0x5D, 0, 0]);
    }

    #[test]
    fn a_packet_is_decoded_as_the_remote_does() {
        // The first sample goes up by an eighth of the step for each odd part, the step follows.
        let mut decoder = Adpcm::START;
        assert_eq!(decoder.byte(0x70), [238, 276]);
        assert_eq!(decoder, Adpcm { sample: 276, step: 273 });
        // The high bit is the sign, and silence goes back and forth around nothing.
        let mut decoder = Adpcm::START;
        assert_eq!(decoder.byte(0x08), [15, 0]);
        // As far as it goes, no further.
        let mut decoder = Adpcm::START;
        let last = (0..40).flat_map(|_| decoder.byte(0x77)).last();
        assert_eq!((last, decoder.step), (Some(i16::MAX), 24_576));
    }

    #[test]
    fn no_channel_has_a_remote_before_the_game_reads_it() {
        assert!(!connected(0) && !connected(1) && !connected(2) && !connected(u32::MAX));
    }

    /// Runs the commands the game sends to bring the speaker up, returning when each ended.
    fn bring_up(link: &mut Link, start: Instant) -> Instant {
        assert_eq!(link.order(1, 0x1000, start), None);
        assert!(link.finish(after(start, 99)).is_empty(), "the link is not instant");
        let done = link.finish(after(start, 100));
        assert_eq!(done, [Done { callback: 0x1000, silenced: false }]);
        assert!(link.enabled && !link.playing);
        let later = after(start, 100);
        assert_eq!(link.order(4, 0x2000, later), None);
        assert_eq!(link.finish(after(start, 130)), [Done { callback: 0x2000, silenced: false }]);
        after(start, 130)
    }

    #[test]
    fn the_speaker_comes_up_through_enable_then_play() {
        let (mut link, start) = (Link::new(), Instant::now());
        assert!(!link.streaming());
        bring_up(&mut link, start);
        assert!(link.streaming());
    }

    #[test]
    fn commands_finish_in_the_order_they_were_given() {
        let (mut link, start) = (Link::new(), Instant::now());
        // A quick command after a slow one does not overtake it.
        assert_eq!(link.order(1, 1, start), None);
        assert_eq!(link.order(4, 2, start), None);
        assert!(link.finish(after(start, 110)).len() == 1);
        let done = link.finish(after(start, 200));
        assert_eq!(done.iter().map(|d| d.callback).collect::<Vec<_>>(), [2]);
        assert!(link.streaming());
    }

    #[test]
    fn switching_off_a_speaker_that_is_off_is_answered_at_once() {
        let (mut link, start) = (Link::new(), Instant::now());
        assert_eq!(link.order(0, 7, start), Some(Done { callback: 7, silenced: false }));
        assert!(link.commands.is_empty());
        bring_up(&mut link, start);
        assert_eq!(link.order(0, 8, after(start, 200)), None, "a speaker that is on takes its time");
        assert_eq!(link.finish(after(start, 230)), [Done { callback: 8, silenced: true }]);
        assert!(!link.enabled && !link.streaming());
    }

    #[test]
    fn muting_silences_and_unmuting_resumes() {
        let (mut link, start) = (Link::new(), Instant::now());
        let at = bring_up(&mut link, start);
        link.order(2, 0, at);
        assert_eq!(link.finish(after(at, 30)), [Done { callback: 0, silenced: true }]);
        assert!(link.enabled && link.muted && !link.streaming());
        link.order(3, 0, after(at, 30));
        link.finish(after(at, 60));
        assert!(link.streaming());
    }

    #[test]
    fn enabling_again_needs_a_new_play_and_clears_the_mute() {
        let (mut link, start) = (Link::new(), Instant::now());
        let at = bring_up(&mut link, start);
        link.order(2, 0, at);
        link.order(1, 0, at);
        link.finish(after(at, 500));
        assert!(link.enabled && !link.playing && !link.muted);
        assert!(!link.streaming());
    }

    #[test]
    fn unknown_commands_are_answered_and_change_nothing() {
        let (mut link, start) = (Link::new(), Instant::now());
        link.order(9, 5, start);
        assert_eq!(link.finish(after(start, 30)), [Done { callback: 5, silenced: false }]);
        assert!(!link.enabled);
    }

    #[test]
    fn play_without_enable_does_nothing() {
        let (mut link, start) = (Link::new(), Instant::now());
        link.order(4, 0, start);
        link.finish(after(start, 30));
        assert!(!link.streaming());
    }
}
