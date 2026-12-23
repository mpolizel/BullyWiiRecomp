//! The disc as the mods turned on make it: their files in place of the disc's, and theirs it
//! does not have.
//!
//! The game finds a file through the file table (FST) the disc's loader puts in memory: its
//! place on the disc and its size. A replacing file may be larger, so each one is given a new
//! place past the end of the disc's own files, and the table the game gets says that place
//! and its size ([`sb4_disc::with_files_added`]); a new file gets an entry of its own there.
//! The disc drive then reads it from the mod's folder. The disc's files themselves are never
//! changed. What the mods replace and add is [`crate::riivolution`]'s to say, and the memory
//! they write and the save they keep, which the game takes from here ([`memory`], [`save`]).

use crate::riivolution;
pub use crate::riivolution::{Memory, SaveFolder};
use sb4_disc::Fst;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

static MODS: OnceLock<Vec<PathBuf>> = OnceLock::new();
static LAYOUT: OnceLock<Result<Layout, String>> = OnceLock::new();

/// The folders of the mods turned on, the first winning where two replace the same file; set
/// before the game starts.
pub fn set(mods: Vec<PathBuf>) {
    if LAYOUT.get().is_some() || MODS.set(mods).is_err() {
        eprintln!("[mods] the mods were given after the disc was laid out: not applied");
    }
}

/// Where the replacing files go: past every file of the disc, on a boundary of this.
const ALIGN: u64 = 0x8000;

pub(crate) struct Layout {
    /// The file table the game gets.
    pub fst: Arc<Vec<u8>>,
    /// For a disc path, the mod's file read in its place.
    pub hosts: HashMap<String, PathBuf>,
    pub memory: Vec<Memory>,
    pub save: Option<SaveFolder>,
}

/// The writes into the game's memory the mods make before it starts, in order (none until
/// the disc is laid out).
pub fn memory() -> &'static [Memory] {
    LAYOUT.get().and_then(|l| l.as_ref().ok()).map_or(&[], |l| l.memory.as_slice())
}

/// The folder a mod keeps its own save in, while it is on.
pub fn save() -> Option<&'static SaveFolder> {
    LAYOUT.get().and_then(|l| l.as_ref().ok()).and_then(|l| l.save.as_ref())
}

/// The disc's layout with the mods, made once.
pub(crate) fn layout(disc: &Path) -> Result<&'static Layout, String> {
    LAYOUT.get_or_init(|| make(disc, MODS.get().map_or(&[][..], Vec::as_slice))).as_ref().map_err(Clone::clone)
}

fn make(disc: &Path, mods: &[PathBuf]) -> Result<Layout, String> {
    let sys = disc.join("sys");
    let fst_bytes = std::fs::read(sys.join("fst.bin")).map_err(|e| format!("{}: {e}", sys.join("fst.bin").display()))?;
    if mods.is_empty() {
        return Ok(Layout { fst: Arc::new(fst_bytes), hosts: HashMap::new(), memory: Vec::new(), save: None });
    }
    let fst = Fst::parse(&fst_bytes).map_err(|e| e.to_string())?;
    let boot = std::fs::read(sys.join("boot.bin")).unwrap_or_default();
    let game_id = String::from_utf8_lossy(boot.get(..6).unwrap_or(b"SB4E01")).into_owned();
    let paths: Vec<String> = fst.files.iter().map(|f| f.path.clone()).collect();
    let applied = riivolution::apply(mods, &game_id, &paths);
    for skipped in &applied.skipped {
        eprintln!("[mods] not applied: {skipped}");
    }
    // What is left out that changes what a mod is, said in plain words once.
    if applied.skipped.iter().any(|skipped| skipped.contains("main.dol") || skipped.contains("Ocarina")) {
        eprintln!("[mods] a mod here replaces the game's whole program or hooks it as a cheat code does, which cannot be done to this build: the rest of it is used, and it may not play as it was made to.");
    }
    if let Some(save) = &applied.save {
        eprintln!("[mods] {} keeps its own save, in {}: your own save is not touched while it is on.", save.from, save.dir.display());
    }
    // A path may name more than one file: the table's names are made safe for the host's
    // folders, and two names can become one.
    let mut number: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, p) in paths.iter().enumerate() {
        number.entry(p.as_str()).or_default().push(i);
    }
    // Past the disc's last file, and past its system files (the program and the table).
    let be32 = |at: usize| boot.get(at..at + 4).map_or(0, |b| u64::from(u32::from_be_bytes(b.try_into().unwrap())) << 2);
    let system_end = [(be32(0x420), sys.join("main.dol")), (be32(0x424), sys.join("fst.bin"))]
        .into_iter()
        .map(|(at, path)| at + std::fs::metadata(path).map_or(0, |m| m.len()))
        .max()
        .unwrap_or(0);
    let mut next = fst.files.iter().map(|f| f.offset + u64::from(f.size)).max().unwrap_or(0).max(system_end).next_multiple_of(ALIGN);
    // The farthest an FST can place a file: offsets are written in 4-byte units in 32 bits.
    const DISC_END: u64 = 1 << 34;
    let mut moved = HashMap::new();
    let mut hosts = HashMap::new();
    let mut added = Vec::new();
    for (new, replacement) in applied.replacements.into_iter().map(|r| (false, r)).chain(applied.additions.into_iter().map(|r| (true, r))) {
        let size = match std::fs::metadata(&replacement.host).map(|m| m.len()) {
            Ok(size) if u32::try_from(size).is_ok() => size,
            Ok(_) => {
                eprintln!("[mods] not applied: {} is 4 GiB or more", replacement.host.display());
                continue;
            }
            Err(e) => {
                eprintln!("[mods] not applied: {}: {e}", replacement.host.display());
                continue;
            }
        };
        let files = if new { None } else { Some(number.get(replacement.disc.as_str())) };
        if files.is_some_and(|f| f.is_none()) {
            continue;
        }
        if next + size > DISC_END {
            eprintln!("[mods] not applied: {} does not fit in the disc's 16 GiB with the mods' other files", replacement.host.display());
            continue;
        }
        match files.flatten() {
            Some(files) => {
                for &file in files {
                    moved.insert(file, (next, size as u32));
                }
            }
            None => added.push((replacement.disc.clone(), next, size as u32)),
        }
        next = (next + size.max(1)).next_multiple_of(ALIGN);
        hosts.insert(replacement.disc, replacement.host);
    }
    eprintln!(
        "[mods] {} of the disc's files replaced and {} added by {} mod{}",
        hosts.len() - added.len(),
        added.len(),
        mods.len(),
        if mods.len() == 1 { "" } else { "s" }
    );
    let fst = match sb4_disc::with_files_added(&fst_bytes, &moved, &added) {
        Ok(fst) => fst,
        Err(_) => {
            // One the table cannot hold is left out, and only it: each is tried with the ones
            // kept before it.
            let mut kept: Vec<(String, u64, u32)> = Vec::new();
            for one in added {
                kept.push(one);
                if let Err(e) = sb4_disc::with_files_added(&fst_bytes, &moved, &kept) {
                    let (disc, _, _) = kept.pop().unwrap();
                    eprintln!("[mods] not applied: the new file {disc} ({e})");
                    hosts.remove(&disc);
                }
            }
            match sb4_disc::with_files_added(&fst_bytes, &moved, &kept) {
                Ok(fst) => fst,
                Err(e) => {
                    eprintln!("[mods] not applied: the files the mods add ({e})");
                    for (disc, _, _) in &kept {
                        hosts.remove(disc);
                    }
                    sb4_disc::with_files_moved(&fst_bytes, &moved).map_err(|e| e.to_string())?
                }
            }
        }
    };
    // A new file is found by its path as the table holds it: in a folder the disc has, that
    // folder's own spelling, which a mod may write in other letter cases.
    let new: HashMap<String, String> = hosts.keys().filter(|disc| !number.contains_key(disc.as_str())).map(|disc| (disc.to_ascii_lowercase(), disc.clone())).collect();
    if !new.is_empty() {
        let table = Fst::parse(&fst).map_err(|e| e.to_string())?;
        for file in &table.files {
            if let Some(written) = new.get(&file.path.to_ascii_lowercase()).filter(|written| **written != file.path) {
                if let Some(host) = hosts.remove(written) {
                    hosts.insert(file.path.clone(), host);
                }
            }
        }
    }
    if !sb4_disc::set_replaced(disc.join("files"), hosts.clone()) {
        eprintln!("[mods] the disc's replaced files were said already");
    }
    Ok(Layout { fst: Arc::new(fst), hosts, memory: applied.memory, save: applied.save })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    /// A file table with `ObjectData/Old.arc` and `top.bin`.
    fn table() -> Vec<u8> {
        let names = b"ObjectData\0Old.arc\0top.bin\0";
        let entry = |words: [u32; 3]| words.iter().flat_map(|w| w.to_be_bytes()).collect::<Vec<u8>>();
        let mut fst = Vec::new();
        fst.extend(entry([1 << 24, 0, 4]));
        fst.extend(entry([(1 << 24) | 0, 0, 3]));
        fst.extend(entry([11, 0x1000 >> 2, 16]));
        fst.extend(entry([19, 0x2000 >> 2, 16]));
        fst.extend_from_slice(names);
        fst
    }

    #[test]
    fn a_new_file_is_found_by_the_tables_spelling_and_one_it_cannot_hold_leaves_the_rest() {
        let dir = std::env::temp_dir().join(format!("sb4-mods-layout-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let disc = dir.join("disc");
        write(&disc.join("sys/fst.bin"), &table());
        let one = dir.join("one");
        write(
            &one.join("riivolution/mod.xml"),
            br#"<wiidisc version="1" root="/M">
  <id game="SB4" />
  <options><section name="M"><option name="On" id="on"><choice name="Yes"><patch id="p" /></choice></option></section></options>
  <patch id="p">
    <file external="new.arc" disc="/objectdata/New.arc" create="true" />
    <file external="new.arc" disc="/top.bin/Bad.arc" create="true" />
  </patch>
</wiidisc>"#,
        );
        write(&one.join("M/new.arc"), b"new");

        let layout = make(&disc, std::slice::from_ref(&one)).unwrap();
        // In the disc's own folder, by the disc's spelling of it.
        let files: Vec<String> = Fst::parse(&layout.fst).unwrap().files.into_iter().map(|f| f.path).collect();
        assert!(files.contains(&"ObjectData/New.arc".to_string()) && files.contains(&"ObjectData/Old.arc".to_string()), "{files:?}");
        assert_eq!(layout.hosts.keys().collect::<Vec<_>>(), vec!["ObjectData/New.arc"]);
        assert!(layout.hosts["ObjectData/New.arc"].ends_with("M/new.arc"));
        // The one under a file of the disc, which the table cannot hold, is all that is left out.
        assert!(!files.iter().any(|f| f.contains("Bad.arc")), "{files:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
