//! Bully: Scholarship Edition (RB7E54) on the engine. Its addresses were found by comparing its
//! code with Super Mario Galaxy 2's (tools/find-like.py).

use sb4_host::{Code, Port};
use sb4_hw::GuestOs;

// The two addresses of game.cfg: the hooks os_save_context and os_init_context.
sb4_host::os_hooks!(save_context: orig_fn_804c9c1c, init_context: orig_fn_804c9e00);

// The Wii Remotes: a real one, a gamepad with or without motion sensors, or the keyboard and
// mouse. The addresses are those of game.cfg's hooks, and of what the controller library keeps
// in memory (game/app/src/remote.rs is Super Mario Galaxy 2's, to compare with).
//
// sb4_host::pad_hooks!(probe: orig_fn_........, get_info_async: orig_fn_........, control_motor: orig_fn_........);
//
// static PADS: sb4_host::pad::PadLibrary = sb4_host::pad::PadLibrary {
//     kpad_channel0: 0x........,
//     kpad_channel_size: 1672,
//     connect_callback: sb4_host::pad::Callback::Kpad(0x63C),
//     repeat: 0x5EC,
//     status_size: 0xF0,
//     wpad_blocks: 0x........,
//     extension_callback: 0x8E4,
//     motor_enabled: None,
//     remote_idle: None,
//     nunchuk: true,
//     speaker: None,
//     wheel: false,
// };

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

    // fn pads(&self) -> Option<&'static sb4_host::pad::PadLibrary> {
    //     Some(&PADS)
    // }
}

fn main() -> std::process::ExitCode {
    sb4_host::run(&Game)
}
