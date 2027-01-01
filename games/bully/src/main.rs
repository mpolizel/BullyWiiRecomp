//! Bully: Scholarship Edition (RB7E54) on the engine. Its addresses were found by comparing its
//! code with Super Mario Galaxy 2's (tools/find-like.py).

use sb4_host::{Code, Port};
use sb4_hw::GuestOs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

mod words;

// The two addresses of game.cfg: the hooks os_save_context and os_init_context.
sb4_host::os_hooks!(save_context: orig_fn_804c9c1c, init_context: orig_fn_804c9e00);

// The Wii Remotes: a real one, a gamepad with or without motion sensors, or the keyboard and
// mouse. The addresses are those of game.cfg's hooks, and of what the controller library keeps
// in memory, found by comparing with Super Mario Galaxy's (games/smg1): the same WPAD (the
// callbacks at 0x8A4 and 0x8A0 of its blocks) and a KPAD of eight records to a channel, whose
// fields come 0x16C0 sooner than in Galaxy's channels of 52.
sb4_host::pad_hooks!(probe: orig_fn_804dfecc, get_info_async: orig_fn_804e01dc, control_motor: orig_fn_804e03fc);
sb4_host::speaker_hooks!(
    control: orig_fn_804e0d68,
    is_enabled: orig_fn_804e0d24,
    can_send: orig_fn_804e2540,
    send: orig_fn_804e25c4,
    encode: orig_fn_804dca08,
);

// A gamepad's right stick turns the camera. The game asks how far to turn it here (the settings of
// its camera, r3, have how at +248: 1 by the remote; and what it does at +132: 1 follows Jimmy,
// where only the D-pad turned it, 13 aims): across (8014c398), up and down (8014c27c), and
// whether it is being turned at all (8014c4d8). They are answered with the stick in the place of
// where the remote points, which its pad (the object at 806eba30) keeps at +460 and +464, from
// -1 to 1, right and down; so the game's own speeds and its "Invert Camera Control" hold.
unsafe extern "Rust" {
    safe fn orig_fn_8014c27c(c: &mut sb4_host::Cpu);
    safe fn orig_fn_8014c398(c: &mut sb4_host::Cpu);
    safe fn orig_fn_8014c4d8(c: &mut sb4_host::Cpu);
}

const PAD: u32 = 0x806e_ba30;
const POINTS_AT: [u32; 2] = [460, 464];
const CAMERA_DOES: u32 = 132;
const FOLLOWS: u32 = 1;

/// Asks `original` with the stick in the pointer's place. While the camera follows Jimmy it goes
/// round him, so it turns the other way for the same number, except where `original` only asks
/// whether it `turns` (as the D-pad's own numbers say).
fn look(c: &mut sb4_host::Cpu, original: fn(&mut sb4_host::Cpu), turns: bool) {
    let (camera, mem) = (c.r[3], c.mem);
    let does = mem.r32(camera + CAMERA_DOES);
    let stick = sb4_host::input::look_stick().filter(|stick| does != FOLLOWS || *stick != [0.0, 0.0]);
    let (Some([x, y]), pad) = (stick, mem.r32(PAD)) else { return original(c) };
    if pad == 0 {
        return original(c);
    }
    let pointed = POINTS_AT.map(|at| mem.r32(pad + at));
    let [x, y] = if does == FOLLOWS && !turns { [-x, -y] } else { [x, y] };
    for (at, v) in POINTS_AT.into_iter().zip([x, -y]) {
        mem.w32(pad + at, v.to_bits());
    }
    if does == FOLLOWS {
        mem.w32(camera + CAMERA_DOES, 0);
    } else {
        sb4_host::input::center_pointer();
    }
    original(c);
    mem.w32(camera + CAMERA_DOES, does);
    for (at, v) in POINTS_AT.into_iter().zip(pointed) {
        mem.w32(pad + at, v);
    }
}

#[unsafe(no_mangle)]
pub fn hle_look_across(c: &mut sb4_host::Cpu) {
    look(c, orig_fn_8014c398, false);
}

#[unsafe(no_mangle)]
pub fn hle_look_up(c: &mut sb4_host::Cpu) {
    look(c, orig_fn_8014c27c, false);
}

#[unsafe(no_mangle)]
pub fn hle_looks(c: &mut sb4_host::Cpu) {
    look(c, orig_fn_8014c4d8, true);
}

// An area's music is read whole from the disc by a voice of the game's five (a kind of theirs, at
// +456 not 0): the voice is put at READS once the read was asked for (800dae18), and the read's
// end (800da1dc, from the disc's interrupt) moves it on to READ, or to LET_GO where the voice was
// closed meanwhile (CLOSES). A read that ends before the voice is put at READS has its end
// written over: the voice waits for good, and the next change of area, which waits for the
// voices to close, never ends (the black screen before the principal's scene). A console's drive
// seeks for longer than that takes; here the game's thread can be held up by the computer
// between the two. So each voice, before its turn (800db60c), is told of an end it missed.
unsafe extern "Rust" {
    safe fn orig_fn_800db60c(c: &mut sb4_host::Cpu);
}

const VOICE_READS_WHOLE: u32 = 456;
/// The voice's DVDFileInfo, whose state is 0 once its read is done.
const VOICE_FILE_STATE: u32 = 380 + 12;
const READS: u32 = 5;
const READ: u32 = 6;
const LET_GO: u32 = 9;
const CLOSES: u32 = 10;

/// Where a voice at `state` goes when its read has ended without its being told.
fn missed(state: u32) -> Option<u32> {
    match state {
        READS => Some(READ),
        CLOSES => Some(LET_GO),
        _ => None,
    }
}

#[unsafe(no_mangle)]
pub fn hle_voice_turn(c: &mut sb4_host::Cpu) {
    let (voice, mem) = (c.r[3], c.mem);
    if mem.r8(voice + VOICE_READS_WHOLE) != 0
        && mem.r32(voice + VOICE_FILE_STATE) == 0
        && let Some(next) = missed(mem.r32(voice))
    {
        eprintln!("[bully] a voice missed the end of its read: told now");
        mem.w32(voice, next);
    }
    orig_fn_800db60c(c);
}

// Gestures asked for: to hurt a bully who has given up, in class, in fights at arm's length. Each
// hand has an object that looks for one (`PAD` + 0x1D8 the Nunchuk's, + 0x4884 the remote's),
// which kind it is at +0x30 (0: none), shown each sample of that hand's (801f7b08); when it
// has seen it, it says so (801f7ac0). A gamepad or a keyboard cannot turn, twist or sweep, so
// there the button that throws that hand does whichever gesture is asked for.
unsafe extern "Rust" {
    safe fn orig_fn_801f7b08(c: &mut sb4_host::Cpu);
    safe fn fn_801f7ac0(c: &mut sb4_host::Cpu);
}

const GESTURES: [u32; 2] = [0x4884, 0x1D8];
const GESTURE_ASKED: u32 = 0x30;

/// The hands' buttons at the last reading, and their presses no sample has come by since: the
/// remote's, then the Nunchuk's.
static HANDS_HELD: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];
static HANDS_PRESSED: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];

#[unsafe(no_mangle)]
pub fn hle_gesture_sample(c: &mut sb4_host::Cpu) {
    let (looks, sample, back) = (c.r[3], c.r[4], c.lr);
    let hand = GESTURES.iter().position(|at| c.mem.r32(PAD).wrapping_add(*at) == looks);
    if hand.is_some_and(|hand| HANDS_PRESSED[hand].swap(false, Relaxed)) && c.mem.r32(looks + GESTURE_ASKED) != 0 {
        fn_801f7ac0(c);
        (c.r[3], c.r[4], c.lr) = (looks, sample, back);
    }
    orig_fn_801f7b08(c);
}

static PADS: sb4_host::pad::PadLibrary = sb4_host::pad::PadLibrary {
    kpad_channel0: 0x806b_a780,
    kpad_channel_size: 1316,
    // Its KPAD has no connect callback: WPAD's own (`WPADSetConnectCallback`, 804dffc0).
    connect_callback: sb4_host::pad::Callback::Wpad(0x8A4),
    repeat: 0x4CC,
    status_size: 0x84,
    wpad_blocks: 0x806d_d610,
    extension_callback: 0x8A0,
    motor_enabled: Some(0x806e_d344),
    remote_idle: Some(0x806e_d2e4),
    // It is played with the remote and Nunchuk.
    nunchuk: true,
    speaker: Some(sb4_host::pad::Speaker { volume: 0x806e_d342 }),
    wheel: false,
};

struct Game;

impl Port for Game {
    fn title(&self) -> &str {
        "Bully: Scholarship Edition"
    }

    fn code(&self) -> Code {
        Code {
            game_id: sb4_code::GAME_ID,
            entry_point: sb4_code::ENTRY_POINT,
            functions: &sb4_code::FUNCTIONS,
            code: &sb4_code::CODE,
            noreturn: &sb4_code::NORETURN,
            idle: &sb4_code::IDLE,
            modules: &sb4_code::MODULE_TEXT,
            pokes: &sb4_code::MODULE_POKES,
            intro: &sb4_code::INTRO,
        }
    }

    fn guest_os(&self) -> GuestOs {
        // __OSDispatchInterrupt and the decrementer's callback.
        GuestOs { dispatch_interrupt: 0x804c_d9c8, decrementer_callback: 0x804c_8844 }
    }

    fn commit(&self) -> Option<&'static str> {
        None
    }

    fn pads(&self) -> Option<&'static sb4_host::pad::PadLibrary> {
        Some(&PADS)
    }

    fn pad_read(&self, chan: u32, remote: &sb4_host::input::Remote) {
        if chan != 0 {
            return;
        }
        for (hand, down) in [remote.shake, remote.nunchuk_shake].into_iter().enumerate() {
            if !HANDS_HELD[hand].swap(down, Relaxed) && down {
                HANDS_PRESSED[hand].store(true, Relaxed);
            }
        }
    }

    fn dress(&self, files: &Path, _hd_pack: Option<&Path>) {
        let files = files.to_path_buf();
        sb4_hw::set_texture_replacements(Some(sb4_host::prompts::PromptTextures::start_own(move || words::pictures(&files))));
        sb4_hw::ios::di::edit_reads(words::reword_read);
    }
}

fn main() -> std::process::ExitCode {
    sb4_host::run(&Game)
}
