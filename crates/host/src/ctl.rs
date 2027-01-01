//! Development aid, `SB4_CTL=<path>`: commands to a running game, one per line, so that a run
//! is looked at and steered where it is, by a person or an agent, instead of a new run with
//! other options. On Linux and macOS the path is a named pipe (made if missing:
//! `echo "shot /tmp/a.png" > <path>`); on Windows a file the game takes the lines from and
//! removes (`echo shot C:\a.png >> <path>`). Each command answers with a `ctl:` line in the log.
//! The commands go by the window's frames: there are none with `--headless`.
//!
//! - `frame`: the number of the last frame handed to the screen (as `--press` counts them).
//! - `shot PATH`: the next game frame drawn, written as a PNG as `--dump-frames` writes one.
//! - `press FRAMES BUTTONS [HELD]`: FRAMES frames from now, BUTTONS (`A`, `A+B`, names as
//!   `--press` takes them, `SPIN` and `NSPIN` only pressed once) pressed once, or held for HELD frames; a
//!   hold ends without letting go of what a `--hold` still holds.
//! - `stick X Y` and `point X Y` (from the first of them on, the player's own stick and pointer
//!   are not read any more, as with `--stick` and `--point`):
//! - `stick X Y`: the Nunchuk stick at X, Y (each from -1 to 1, y up) from the next frame on,
//!   as `--stick` puts it; `stick 0 0` lets it go.
//! - `point X Y`: the remote points at X, Y (each from -1 to 1, x right, y down), as `--point`.
//! - `look X Y`: a gamepad's right stick at X, Y (y up), in games whose camera it turns.
//! - `player N press BUTTONS [HELD]` and `player N stick X Y`: the same by player N (2 to 4), who is
//!   there from the first of them on; held for HELD frames, 6 if not said.
//! - `state`: the game's thread prints its registers, call stack and threads at its next poll
//!   point (`[diag] guest state on request` in the log), as at `--timeout`; the game goes on.
//! - `peek ADDRESS [WORDS]`: the game's memory there, in words of 4 bytes (8 if not said).
//! - `dump ADDRESS BYTES PATH`: that much of the game's memory from there, written to a file.
//! - `poke ADDRESS WORD`: writes the word there (data: code the game runs as recompiled is not
//!   changed by it).
//! - `exit`: the game ends, as closing its window ends it.
//!
//! A game may know more of them (`Port::command`).
//!
//! The idea comes from mkw-recomp's `runtime/core/base/ctl.c` (MIT).

#[cfg(unix)]
use std::io::BufRead;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// The game's memory, for `peek`.
pub(crate) static MEM: std::sync::OnceLock<sb4_runtime::Mem> = std::sync::OnceLock::new();

/// A command, as read from its line.
#[derive(Debug, PartialEq)]
enum Command {
    Frame,
    Shot(PathBuf),
    Press { after: u64, bits: u32, held: Option<u64> },
    Stick([f32; 2]),
    Look([f32; 2]),
    PlayerPress { player: usize, bits: u32, held: u64 },
    PlayerStick(usize, [f32; 2]),
    Point([f32; 2]),
    /// The next frame written to a file (`SB4_RECORD`).
    Record,
    State,
    Peek { at: u32, words: u32 },
    Dump { at: u32, bytes: u32, path: PathBuf },
    Poke { at: u32, word: u32 },
    Exit,
}

const USAGE: &str = "frame | shot PATH | press FRAMES BUTTONS [HELD] | stick X Y | point X Y | look X Y | player N press BUTTONS [HELD] | player N stick X Y | state | peek ADDRESS [WORDS] | dump ADDRESS BYTES PATH | poke ADDRESS WORD | exit";

fn number(text: &str) -> Option<u64> {
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

fn parse(line: &str) -> Result<Command, String> {
    let line = line.trim();
    let (word, rest) = line.split_once(char::is_whitespace).map_or((line, ""), |(w, r)| (w, r.trim()));
    let args: Vec<&str> = rest.split_whitespace().collect();
    let bad = || format!("`{line}` is not one of: {USAGE}");
    Ok(match (word, args.as_slice()) {
        ("frame", []) => Command::Frame,
        // A path may hold spaces: all of the rest is it.
        ("shot", [_, ..]) => Command::Shot(PathBuf::from(rest)),
        ("press", [after, buttons, held @ ..]) if held.len() <= 1 => {
            let after = number(after).ok_or_else(bad)?;
            let bits = buttons.split('+').try_fold(0u32, |bits, name| crate::parse_button(name).map(|b| bits | b)).ok_or_else(bad)?;
            let held = match held {
                [] => None,
                [frames] => Some(number(frames).filter(|&f| f > 0 && bits & (crate::SPIN | crate::NUNCHUK_SPIN) == 0).ok_or_else(bad)?),
                _ => return Err(bad()),
            };
            Command::Press { after, bits, held }
        }
        ("stick" | "point" | "look", [x, y]) => {
            let unit = |v: &str| v.parse::<f32>().ok().filter(|v| (-1.0..=1.0).contains(v)).ok_or_else(bad);
            let at = [unit(x)?, unit(y)?];
            match word {
                "stick" => Command::Stick(at),
                "look" => Command::Look(at),
                _ => Command::Point(at),
            }
        }
        ("player", [player, what, rest @ ..]) => {
            let player = number(player).filter(|n| (2..=4).contains(n)).ok_or_else(bad)? as usize - 1;
            match (parse(&format!("{} {}", if *what == "press" { "press 0" } else { what }, rest.join(" ")))?, *what) {
                (Command::Press { bits, held, .. }, "press") => Command::PlayerPress { player, bits, held: held.unwrap_or(6) },
                (Command::Stick(at), "stick") => Command::PlayerStick(player, at),
                _ => return Err(bad()),
            }
        }
        ("state", []) => Command::State,
        ("record", []) => Command::Record,
        ("peek", [at, words @ ..]) if words.len() <= 1 => {
            let at = number(at).filter(|&a| a <= u64::from(u32::MAX)).ok_or_else(bad)? as u32;
            let words = words.first().map_or(Some(8), |w| number(w).filter(|&w| (1..=256).contains(&w))).ok_or_else(bad)? as u32;
            Command::Peek { at, words }
        }
        ("dump", [at, bytes, _, ..]) => {
            let at = number(at).filter(|&a| a <= u64::from(u32::MAX)).ok_or_else(bad)? as u32;
            let bytes = number(bytes).filter(|&b| (1..=0x0400_0000).contains(&b)).ok_or_else(bad)? as u32;
            let path = rest.splitn(3, char::is_whitespace).nth(2).map(str::trim).filter(|p| !p.is_empty()).ok_or_else(bad)?;
            Command::Dump { at, bytes, path: PathBuf::from(path) }
        }
        ("poke", [at, word]) => {
            let at = number(at).filter(|&a| a <= u64::from(u32::MAX)).ok_or_else(bad)? as u32;
            let word = number(word).filter(|&w| w <= u64::from(u32::MAX)).ok_or_else(bad)? as u32;
            Command::Poke { at, word }
        }
        ("exit", []) => Command::Exit,
        _ => return Err(bad()),
    })
}

/// Waits until frame `frame` has been handed to the screen.
fn wait_for(shown: &AtomicU64, frame: u64) {
    while shown.load(Ordering::Relaxed) < frame {
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn run(line: &str, shown: &Arc<AtomicU64>) {
    if line.trim().is_empty() {
        return;
    }
    let now = shown.load(Ordering::Relaxed);
    // The game's own commands come first: the engine's are not among them.
    let mut words = line.split_whitespace();
    if let Some(word) = words.next()
        && let Some(answer) = crate::port().command(word, &words.collect::<Vec<_>>(), now)
    {
        eprintln!("ctl: {}", answer.unwrap_or_else(|e| e));
        return;
    }
    match parse(line) {
        Err(e) => eprintln!("ctl: {e}{}", crate::port().commands()),
        // (Paused: the settings menu is open, or the window is in the background with "pause".)
        Ok(Command::Frame) => eprintln!("ctl: frame {now}{}", if sb4_hw::is_held() { " (paused)" } else { "" }),
        Ok(Command::Shot(path)) => {
            sb4_render::shoot(path.clone());
            eprintln!("ctl: shot {} asked for at frame {now}", path.display());
        }
        Ok(Command::Press { after, bits, held }) => {
            let shown = shown.clone();
            std::thread::spawn(move || {
                let at = now.saturating_add(after);
                wait_for(&shown, at);
                match held {
                    None => {
                        crate::tap(bits);
                        eprintln!("ctl: pressed {bits:#x} at frame {at}");
                    }
                    Some(frames) => {
                        let held = crate::hold_first(bits, true);
                        eprintln!("ctl: holding {bits:#x} from frame {at} (held: {held:#x})");
                        wait_for(&shown, at.saturating_add(frames));
                        let held = crate::hold_first(bits, false);
                        eprintln!("ctl: let go of {bits:#x} at frame {} (held: {held:#x})", at.saturating_add(frames));
                    }
                }
            });
        }
        // (From the first of these on, the stick and the pointer are the commands' alone, as
        // with `--stick` and `--point`: with the window in front, the player's own devices
        // were read in their place, and the commands did nothing but say they had.)
        Ok(Command::Stick(at)) => {
            sb4_input::scripted_only();
            sb4_input::stick(at);
            eprintln!("ctl: stick at {},{} from frame {now} (the stick and the pointer are the commands' from now on)", at[0], at[1]);
        }
        Ok(Command::PlayerPress { player, bits, held }) => {
            let shown = shown.clone();
            std::thread::spawn(move || {
                crate::HOLDERS[player - 1](bits, true);
                eprintln!("ctl: player {} holds {bits:#x} from frame {now}", player + 1);
                wait_for(&shown, now + held);
                crate::HOLDERS[player - 1](bits, false);
            });
        }
        Ok(Command::PlayerStick(player, at)) => {
            sb4_input::stick_player(player, at);
            eprintln!("ctl: player {}'s stick at {},{} from frame {now}", player + 1, at[0], at[1]);
        }
        Ok(Command::Look(at)) => {
            sb4_input::hold_look(at);
            eprintln!("ctl: looking at {},{} from frame {now}", at[0], at[1]);
        }
        Ok(Command::Point(at)) => {
            sb4_input::scripted_only();
            sb4_input::point(Some(at));
            eprintln!("ctl: pointing at {},{} from frame {now} (the stick and the pointer are the commands' from now on)", at[0], at[1]);
        }
        Ok(Command::Record) => {
            eprintln!("ctl: the next frame recorded (where SB4_RECORD names a folder), asked for at frame {now}");
            sb4_hw::record_next_frame();
        }
        Ok(Command::State) => {
            eprintln!("ctl: the game's state asked for at frame {now}");
            sb4_hw::request_state_dump();
        }
        Ok(Command::Peek { at, words }) => match MEM.get() {
            Some(mem) if sb4_runtime::Mem::is_ram(at & !3, 4 * words) => {
                let shown: Vec<String> = (0..words).map(|i| format!("{:08x}", mem.r32((at & !3) + 4 * i))).collect();
                eprintln!("ctl: at {:08x}: {}", at & !3, shown.join(" "));
            }
            _ => eprintln!("ctl: {at:08x} and the {words} words from it are not all in the console's memory"),
        },
        Ok(Command::Dump { at, bytes, path }) => match MEM.get() {
            Some(mem) if sb4_runtime::Mem::is_ram(at, bytes) => {
                let data = mem.read_bytes(at, bytes);
                match std::fs::write(&path, &data) {
                    Ok(()) => eprintln!("ctl: {bytes:#x} bytes from {at:08x} written to {}", path.display()),
                    Err(e) => eprintln!("ctl: {} could not be written: {e}", path.display()),
                }
            }
            _ => eprintln!("ctl: {at:08x} and the {bytes:#x} bytes from it are not all in the console's memory"),
        },
        Ok(Command::Poke { at, word }) => match MEM.get() {
            Some(mem) if sb4_runtime::Mem::is_ram(at & !3, 4) => {
                let was = mem.r32(at & !3);
                mem.w32(at & !3, word);
                eprintln!("ctl: at {:08x}: {was:08x} -> {word:08x}", at & !3);
            }
            _ => eprintln!("ctl: {at:08x} is not in the console's memory"),
        },
        Ok(Command::Exit) => {
            eprintln!("ctl: exit at frame {now}");
            sb4_render::exit(0);
        }
    }
}

/// The lines of a command file: UTF-8, or UTF-16 as Windows PowerShell 5 writes with `>>`.
#[cfg_attr(unix, allow(dead_code))]
fn text_of(bytes: &[u8]) -> String {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => {
            let units: Vec<u16> = rest.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect();
            String::from_utf16_lossy(&units)
        }
        _ => String::from_utf8_lossy(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes)).into_owned(),
    }
}

/// Reads commands from `path` on a thread of its own for as long as the game runs.
pub fn start(path: PathBuf, shown: Arc<AtomicU64>) {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::fs::FileTypeExt;
        let is_pipe = std::fs::metadata(&path).is_ok_and(|m| m.file_type().is_fifo());
        if !is_pipe {
            let made = match std::ffi::CString::new(path.as_os_str().as_bytes()) {
                Ok(c) if unsafe { libc::mkfifo(c.as_ptr(), 0o600) } == 0 => Ok(()),
                Ok(_) => Err(std::io::Error::last_os_error().to_string()),
                Err(_) => Err("the path holds a NUL".to_string()),
            };
            if let Err(e) = made {
                eprintln!("ctl: {} is not a named pipe and none could be made there: {e}", path.display());
                return;
            }
        }
    }
    // Linux with Yama's `ptrace_scope` 1 lets only a process's parents look into it: a watcher
    // that runs the game through another program (gamescope) names itself in `SB4_PTRACER` so
    // that the debugger it starts may read the game's stacks.
    #[cfg(target_os = "linux")]
    if let Some(pid) = std::env::var("SB4_PTRACER").ok().and_then(|p| p.parse::<libc::c_ulong>().ok()) {
        if unsafe { libc::prctl(libc::PR_SET_PTRACER, pid, 0, 0, 0) } != 0 {
            eprintln!("ctl: process {pid} could not be let in to read the stacks: {}", std::io::Error::last_os_error());
        }
    }
    // The process is said so that a watcher finds the game behind a program that runs it.
    eprintln!("ctl: reading commands from {} (process {})", path.display(), std::process::id());
    let spawned = std::thread::Builder::new().name("ctl".into()).spawn(move || {
        loop {
            #[cfg(unix)]
            {
                // Opening waits for a writer; its end (EOF) waits for the next one.
                match std::fs::File::open(&path) {
                    Ok(file) => {
                        // A line that is not UTF-8 is read as well as it can be, and the next ones still are.
                        let mut reader = std::io::BufReader::new(file);
                        let mut line = Vec::new();
                        while reader.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
                            run(&String::from_utf8_lossy(&line), &shown);
                            line.clear();
                        }
                    }
                    Err(e) => {
                        eprintln!("ctl: {} cannot be read: {e}", path.display());
                        return;
                    }
                }
            }
            #[cfg(not(unix))]
            {
                // The lines written so far are taken by moving the file away, so that a line
                // written meanwhile goes into a new file instead of being lost.
                let mut taken = path.clone().into_os_string();
                taken.push(".taking");
                let taken = PathBuf::from(taken);
                if std::fs::rename(&path, &taken).is_ok() {
                    let text = match std::fs::read(&taken) {
                        Ok(bytes) => text_of(&bytes),
                        Err(e) => {
                            eprintln!("ctl: {} could not be read: {e}", taken.display());
                            String::new()
                        }
                    };
                    let _ = std::fs::remove_file(&taken);
                    for line in text.lines() {
                        run(line, &shown);
                    }
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    });
    if let Err(e) = spawned {
        eprintln!("ctl: no thread for the commands: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_read_from_their_lines() {
        assert_eq!(parse("frame"), Ok(Command::Frame));
        assert_eq!(parse(" shot /tmp/a b.png "), Ok(Command::Shot("/tmp/a b.png".into())));
        assert_eq!(parse("press 10 A"), Ok(Command::Press { after: 10, bits: sb4_input::button::A, held: None }));
        assert_eq!(
            parse("press 0 a+b 30"),
            Ok(Command::Press { after: 0, bits: sb4_input::button::A | sb4_input::button::B, held: Some(30) })
        );
        assert_eq!(parse("stick 0 1"), Ok(Command::Stick([0.0, 1.0])));
        assert_eq!(parse("point -0.5 0.25"), Ok(Command::Point([-0.5, 0.25])));
        assert!(parse("stick 2 0").is_err());
        assert_eq!(parse("player 3 press A 20"), Ok(Command::PlayerPress { player: 2, bits: sb4_input::button::A, held: 20 }));
        assert_eq!(parse("player 2 stick 1 0"), Ok(Command::PlayerStick(1, [1.0, 0.0])));
        assert!(parse("player 1 press A").is_err() && parse("player 2 exit").is_err());
        assert_eq!(parse("exit"), Ok(Command::Exit));
        assert_eq!(parse("state"), Ok(Command::State));
        assert_eq!(parse("peek 0x80001000 2"), Ok(Command::Peek { at: 0x8000_1000, words: 2 }));
        assert_eq!(parse("dump 0x80004000 0x100 C:\\a b.bin"), Ok(Command::Dump { at: 0x8000_4000, bytes: 0x100, path: PathBuf::from("C:\\a b.bin") }));
        assert!(parse("peek x").is_err() && parse("peek 0 0").is_err());
    }

    #[test]
    fn a_command_file_is_read_as_powershell_writes_it() {
        let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("frame\r\n".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        assert_eq!(text_of(&utf16).lines().next(), Some("frame"));
        assert_eq!(text_of(b"\xEF\xBB\xBFframe\n").lines().next(), Some("frame"));
    }

    #[test]
    fn a_wrong_line_says_what_is_taken() {
        for line in ["", "shot", "press 1 Q", "press 1 A 0", "press 1 SPIN 30", "press 1 A 2 3", "frame 2", "pause", "jump"] {
            let e = parse(line).unwrap_err();
            assert!(e.contains(USAGE), "{line}: {e}");
        }
    }
}
