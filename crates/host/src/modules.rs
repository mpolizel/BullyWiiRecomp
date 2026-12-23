//! Development aid: the game's modules (REL files) written out as they lie in memory, linked, so
//! that they can be recompiled with the rest of its code (`text` and `data` in game.cfg).
//!
//! `SB4_DUMP_MODULES=<folder>` looks at the OS's list of linked modules every few seconds and
//! writes each one's sections once it has been seen the same twice running (linked and
//! relocated): `<folder>/<module id>-<section>-<text|data>-<address>.bin`, with a line for
//! game.cfg printed for each. The files are the game's own code: they stay on this computer.

use sb4_runtime::Mem;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

/// The OS's list of linked modules: its first and last (`__OSModuleInfoList`).
const MODULE_LIST: u32 = 0x8000_30C8;

/// One section of a linked module: where it is, how big, whether it is code.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Section {
    address: u32,
    size: u32,
    code: bool,
}

/// The linked modules now: id → its sections, by their number.
fn linked(mem: Mem) -> Vec<(u32, Vec<(usize, Section)>)> {
    let mut out = Vec::new();
    let mut module = mem.r32(MODULE_LIST);
    while module != 0 && Mem::is_ram(module, 0x20) && out.len() < 64 {
        let (id, count, info) = (mem.r32(module), mem.r32(module + 0x0C), mem.r32(module + 0x10));
        let mut sections = Vec::new();
        for n in 0..count.min(32) as usize {
            let at = info + 8 * n as u32;
            if !Mem::is_ram(at, 8) {
                break;
            }
            let (offset, size) = (mem.r32(at), mem.r32(at + 4));
            let address = offset & !3;
            // Bss is not in the file, and an empty section is nothing.
            if address == 0 || size == 0 || !Mem::is_ram(address, size) {
                continue;
            }
            sections.push((n, Section { address, size, code: offset & 1 != 0 }));
        }
        out.push((id, sections));
        module = mem.r32(module + 4);
    }
    out
}

pub fn start(folder: PathBuf, mem: Mem) {
    if let Err(e) = std::fs::create_dir_all(&folder) {
        eprintln!("[modules] cannot make {}: {e}", folder.display());
        return;
    }
    std::thread::spawn(move || {
        // What each module's sections held when last looked at, and which were written.
        let mut seen: HashMap<(u32, usize), (Section, Vec<u8>)> = HashMap::new();
        let mut written: HashMap<(u32, usize), Vec<u8>> = HashMap::new();
        loop {
            std::thread::sleep(Duration::from_secs(4));
            for (id, sections) in linked(mem) {
                for (n, section) in sections {
                    let Some(bytes) = mem.bytes(section.address, section.size) else { continue };
                    let key = (id, n);
                    let steady = seen.get(&key).is_some_and(|(s, b)| *s == section && b == bytes);
                    if steady && written.get(&key).is_none_or(|b| b != bytes) {
                        let kind = if section.code { "text" } else { "data" };
                        let name = format!("{id}-{n}-{kind}-{:08x}.bin", section.address);
                        match std::fs::write(folder.join(&name), bytes) {
                            Ok(()) => eprintln!("[modules] {kind} {:08x} modules/{name}   ({} bytes, module {id})", section.address, section.size),
                            Err(e) => eprintln!("[modules] cannot write {name}: {e}"),
                        }
                        written.insert(key, bytes.to_vec());
                    }
                    seen.insert(key, (section, bytes.to_vec()));
                }
            }
        }
    });
}
