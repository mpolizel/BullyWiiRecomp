//! The hooks every game needs for its operating system (the console's, linked into each game):
//! thread switching goes to the engine's scheduler, and the game's own messages to the log.

use sb4_hw::report::{self, GuestArgs};
use sb4_runtime::{Cpu, eprintln};

/// Defines the `hle_os_*` functions a game's configuration names: `hook <address> os_save_context`
/// and its like. Given are the translated originals of the first and the last of the three that
/// switch threads (`orig_fn_<address>`, the address as in the configuration):
///
/// ```ignore
/// sb4_host::os_hooks!(save_context: orig_fn_805b5af0, init_context: orig_fn_805b5cf0);
/// ```
#[macro_export]
macro_rules! os_hooks {
    (save_context: $save:ident, init_context: $init:ident $(,)?) => {
        unsafe extern "Rust" {
            safe fn $save(c: &mut $crate::Cpu);
            safe fn $init(c: &mut $crate::Cpu);
        }

        /// Save context: run the original, then note which host thread can resume this context.
        #[unsafe(no_mangle)]
        pub fn hle_os_save_context(c: &mut $crate::Cpu) {
            let context = c.r[3];
            $save(c);
            $crate::sched::context_saved(context);
        }

        /// Load context: a thread switch (or the return from an interrupt handler).
        #[unsafe(no_mangle)]
        pub fn hle_os_load_context(c: &mut $crate::Cpu) {
            $crate::sched::load_context(c);
        }

        /// Init context: a new thread is being set up in this block.
        #[unsafe(no_mangle)]
        pub fn hle_os_init_context(c: &mut $crate::Cpu) {
            let context = c.r[3];
            $init(c);
            $crate::sched::context_initialized(context);
        }

        #[unsafe(no_mangle)]
        pub fn hle_os_report(c: &mut $crate::Cpu) {
            $crate::os_report(c);
        }

        #[unsafe(no_mangle)]
        pub fn hle_os_panic(c: &mut $crate::Cpu) {
            $crate::os_panic(c);
        }
    };
}

/// The game's debug print: `(format, ...)`.
pub fn os_report(c: &mut Cpu) {
    let text = report::format(c.mem, c.r[3], &mut GuestArgs::new(c, 4));
    let text = text.strip_suffix('\n').unwrap_or(&text);
    if sb4_hw::diag::verbosity() >= 2 {
        eprintln!("[game @{:08x}] {text}", c.lr);
    } else {
        eprintln!("[game] {text}");
    }
}

/// The game's fatal error: `(file, line, format, ...)`.
pub fn os_panic(c: &mut Cpu) {
    let file = c.mem.read_cstr(c.r[3], 256);
    let line = c.r[4];
    let text = report::format(c.mem, c.r[5], &mut GuestArgs::new(c, 6));
    panic!("the game reported a fatal error at {file}:{line}: {text}");
}
