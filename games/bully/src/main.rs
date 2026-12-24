//! Bully: Scholarship Edition (RB7E54) on the engine. Its addresses were found by comparing its
//! code with Super Mario Galaxy 2's (tools/find-like.py).

use sb4_host::{Code, Port};
use sb4_hw::GuestOs;

// The two addresses of game.cfg: the hooks os_save_context and os_init_context.
sb4_host::os_hooks!(save_context: orig_fn_804c9c1c, init_context: orig_fn_804c9e00);

// The Wii Remotes: a real one, a gamepad with or without motion sensors, or the keyboard and
// mouse. The addresses are those of game.cfg's hooks, and of what the controller library keeps
// in memory, found by comparing with Super Mario Galaxy's (games/smg1): the same WPAD (the
// callbacks at 0x8A4 and 0x8A0 of its blocks) and a KPAD of eight records to a channel, whose
// fields come 0x16C0 sooner than in Galaxy's channels of 52.
sb4_host::pad_hooks!(probe: orig_fn_804dfecc, get_info_async: orig_fn_804e01dc, control_motor: orig_fn_804e03fc);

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
    speaker: None,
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
}

fn main() -> std::process::ExitCode {
    sb4_host::run(&Game)
}
