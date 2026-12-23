//! Installing a mod from its archive: unpacked, and each folder in it laid out as an SD card
//! for Riivolution (one with `riivolution/*.xml`) put in the mods folder as a mod of its own.
//! After twoxy's `tools/mod/import.py` (github.com/adriadam10/twoxy, GPL-3.0).
//!
//! A zip is unpacked here. A 7z or rar archive is unpacked by a program of the system's that
//! reads them: on Windows its own `tar` (libarchive's bsdtar, there since Windows 10's 2018
//! update), else 7-Zip; on macOS its `tar` (bsdtar too), 7-Zip or unar from Homebrew; on Linux
//! bsdtar, 7-Zip, unrar or unar, whichever is there. Such a program is watched as it goes (it is
//! stopped past [`MAX_BYTES`], [`MAX_FILES`] or [`MAX_TIME`]) and what it unpacked is checked
//! after: bsdtar and 7-Zip refuse names that leave the folder themselves, and a link is refused
//! here, so that nothing of a mod points outside it.

use std::ffi::OsString;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

/// An archive that unpacks to more is refused (a zip bomb, or not a mod): the game's largest
/// level packs on GameBanana are a few hundred MB.
const MAX_BYTES: u64 = 4 << 30;
const MAX_FILES: usize = 50_000;
/// The longest a program of the system's is given to unpack an archive.
const MAX_TIME: Duration = Duration::from_secs(20 * 60);

/// What an archive is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Zip,
    SevenZip,
    Rar,
}

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Format::Zip => "zip",
            Format::SevenZip => "7z",
            Format::Rar => "rar",
        }
    }

    /// The format a file's name says, by its extension.
    pub fn named(name: &str) -> Option<Format> {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".zip") {
            Some(Format::Zip)
        } else if lower.ends_with(".7z") {
            Some(Format::SevenZip)
        } else if lower.ends_with(".rar") {
            Some(Format::Rar)
        } else {
            None
        }
    }

    /// The format of the file at `path`, from its first bytes (whatever its name says).
    pub fn of(path: &Path) -> Option<Format> {
        let mut head = Vec::with_capacity(8);
        std::fs::File::open(path).ok()?.take(8).read_to_end(&mut head).ok()?;
        if head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06") {
            Some(Format::Zip)
        } else if head.starts_with(b"7z\xBC\xAF\x27\x1C") {
            Some(Format::SevenZip)
        } else if head.starts_with(b"Rar!\x1A\x07") {
            Some(Format::Rar)
        } else {
            None
        }
    }
}

/// The last part of `path`, for messages.
fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string())
}

/// The folders under `top` that hold `riivolution/*.xml` (in any letter case), shallowest first;
/// what is under one of them is its files, not another mod.
pub fn riivolution_roots(top: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut stack = vec![top.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.') || n == "__MACOSX"))
            .collect();
        dirs.sort();
        let xml_dir = dirs.iter().find(|d| d.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("riivolution")));
        let has_xml = xml_dir.is_some_and(|d| {
            std::fs::read_dir(d).into_iter().flatten().flatten().any(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("xml")))
        });
        if has_xml {
            roots.push(dir);
        } else {
            stack.extend(dirs.into_iter().rev());
        }
    }
    roots.sort_by_key(|r| r.components().count());
    roots
}

/// What an install stopped by the player (`stop`) says.
pub const STOPPED: &str = "the install was cancelled";

/// Unpacks `archive` (a zip, 7z or rar archive, by its first bytes) into the empty folder `to`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn unpack(archive: &Path, to: &Path) -> Result<(), String> {
    unpack_or_stop(archive, to, &|| false)
}

/// [`unpack`], stopped as soon as `stop` says so.
fn unpack_or_stop(archive: &Path, to: &Path, stop: &dyn Fn() -> bool) -> Result<(), String> {
    match Format::of(archive) {
        Some(Format::Zip) => unpack_zip(archive, to, stop),
        Some(format) => unpack_by_system(archive, format, to, stop),
        None => Err(format!("{} is not a zip, 7z or rar archive", file_name(archive))),
    }
}

/// Unpacks the zip `archive` into the empty folder `to`, refusing names that leave it, links,
/// and more than [`MAX_BYTES`] or [`MAX_FILES`].
fn unpack_zip(archive: &Path, to: &Path, stop: &dyn Fn() -> bool) -> Result<(), String> {
    let name = file_name(archive);
    let file = std::fs::File::open(archive).map_err(|e| format!("{name}: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("{name} could not be read as a zip archive: {e}"))?;
    if zip.len() > MAX_FILES {
        return Err(format!("{name} holds {} files, more than a mod has", zip.len()));
    }
    let mut total = 0u64;
    for i in 0..zip.len() {
        if stop() {
            return Err(STOPPED.into());
        }
        let mut entry = zip.by_index(i).map_err(|e| format!("{name}: {e}"))?;
        let Some(inside) = entry.enclosed_name() else {
            return Err(format!("{name} holds a name that leaves its folder ({})", String::from_utf8_lossy(entry.name_raw())));
        };
        if inside.components().any(|c| !matches!(c, Component::Normal(_))) {
            return Err(format!("{name} holds a name that leaves its folder ({})", String::from_utf8_lossy(entry.name_raw())));
        }
        if entry.is_symlink() {
            return Err(format!("{name} holds a link ({}): not a mod", String::from_utf8_lossy(entry.name_raw())));
        }
        let out = to.join(&inside);
        if entry.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
            continue;
        }
        total += entry.size();
        if total > MAX_BYTES {
            return Err(format!("{name} unpacks to more than {} GiB: not a mod", MAX_BYTES >> 30));
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let mut writer = std::fs::File::create(&out).map_err(|e| format!("{}: {e}", out.display()))?;
        // The size each entry says is checked as it unpacks, not trusted.
        let said = entry.size();
        let copied = std::io::copy(&mut (&mut entry).take(MAX_BYTES - total + said + 1), &mut writer).map_err(|e| format!("{}: {e}", out.display()))?;
        if copied > said {
            return Err(format!("{name} says less than it holds ({}): not a mod", String::from_utf8_lossy(entry.name_raw())));
        }
    }
    Ok(())
}

/// A program of the system's that unpacks 7z and rar archives.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Tool {
    /// libarchive's bsdtar: Windows' own `tar`, and macOS's.
    Bsdtar(PathBuf),
    SevenZip(PathBuf),
    /// Rar archives only. (Looked for on Linux.)
    #[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
    Unrar(PathBuf),
    /// (Looked for on macOS and Linux.)
    #[cfg_attr(windows, allow(dead_code))]
    Unar(PathBuf),
}

impl Tool {
    fn path(&self) -> &Path {
        match self {
            Tool::Bsdtar(p) | Tool::SevenZip(p) | Tool::Unrar(p) | Tool::Unar(p) => p,
        }
    }

    fn label(&self) -> &'static str {
        match self {
            Tool::Bsdtar(_) => "tar",
            Tool::SevenZip(_) => "7-Zip",
            Tool::Unrar(_) => "unrar",
            Tool::Unar(_) => "unar",
        }
    }

    fn reads(&self, format: Format) -> bool {
        !matches!(self, Tool::Unrar(_)) || format == Format::Rar
    }

    /// The command that unpacks `archive` into `to`, as each program keeps the archive's
    /// folders and asks nothing.
    fn command(&self, archive: &Path, to: &Path) -> Command {
        let mut command = Command::new(self.path());
        match self {
            Tool::Bsdtar(_) => {
                command.arg("-x").arg("-f").arg(archive).arg("-C").arg(to);
            }
            Tool::SevenZip(_) => {
                let mut out = OsString::from("-o");
                out.push(to.as_os_str());
                command.arg("x").arg("-y").arg("-bd").arg(out).arg(archive);
            }
            Tool::Unrar(_) => {
                let mut out = to.as_os_str().to_os_string();
                out.push(std::path::MAIN_SEPARATOR_STR);
                command.arg("x").arg("-y").arg("-idq").arg(archive).arg(out);
            }
            Tool::Unar(_) => {
                command.arg("-q").arg("-f").arg("-D").arg("-o").arg(to).arg(archive);
            }
        }
        command
    }
}

/// The programs on this computer that may unpack a 7z or rar archive, those to try first first.
fn tools() -> Vec<Tool> {
    let mut tools = Vec::new();
    #[cfg(windows)]
    {
        // By its full path: another `tar` on the PATH (Git's, which is GNU tar) reads neither.
        let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        tools.push(Tool::Bsdtar(root.join("System32").join("tar.exe")));
        for var in ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(dir) = std::env::var_os(var) {
                tools.push(Tool::SevenZip(PathBuf::from(dir).join("7-Zip").join("7z.exe")));
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        tools.push(Tool::Bsdtar(PathBuf::from("/usr/bin/tar")));
        // A program started from the Finder has none of Homebrew's folders on its PATH.
        for dir in ["/opt/homebrew/bin", "/usr/local/bin"] {
            tools.push(Tool::SevenZip(Path::new(dir).join("7zz")));
            tools.push(Tool::SevenZip(Path::new(dir).join("7z")));
            tools.push(Tool::Unar(Path::new(dir).join("unar")));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // Not `tar`: on Linux that is GNU tar, which reads neither.
        let found = |name: &str| std::env::var_os("PATH").and_then(|path| std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_file()));
        let names: [(&str, fn(PathBuf) -> Tool); 6] =
            [("bsdtar", Tool::Bsdtar), ("7zz", Tool::SevenZip), ("7z", Tool::SevenZip), ("7za", Tool::SevenZip), ("unrar", Tool::Unrar), ("unar", Tool::Unar)];
        for (name, tool) in names {
            if let Some(path) = found(name) {
                tools.push(tool(path));
            }
        }
    }
    let mut seen = Vec::new();
    tools.retain(|t| t.path().is_file() && !seen.contains(t) && {
        seen.push(t.clone());
        true
    });
    tools
}

/// Why an unpacking stopped: something another program may do better, or the archive itself.
enum Failure {
    /// The program failed or could not start: the next one is tried.
    Program(String),
    /// What it unpacked is not a mod's (too much, too long, a link): no other is tried.
    Archive(String),
    /// The player cancelled the install.
    Stopped,
}

/// The bytes and files under `dir`, and whether any of them is a link (not followed).
fn tally(dir: &Path) -> (u64, usize, bool) {
    let (mut bytes, mut files, mut link) = (0u64, 0usize, false);
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            files += 1;
            if kind.is_symlink() {
                link = true;
            } else if kind.is_dir() {
                stack.push(entry.path());
            } else if let Ok(meta) = entry.metadata() {
                bytes += meta.len();
            }
        }
    }
    (bytes, files, link)
}

/// What is wrong with what was unpacked into `dir` so far, if anything.
fn too_much(dir: &Path) -> Option<String> {
    let (bytes, files, link) = tally(dir);
    if link {
        Some("it holds a link: not a mod".into())
    } else if bytes > MAX_BYTES {
        Some(format!("it unpacks to more than {} GiB: not a mod", MAX_BYTES >> 30))
    } else if files > MAX_FILES {
        Some(format!("it holds more than {MAX_FILES} files: not a mod"))
    } else {
        None
    }
}

/// Runs `command`, which unpacks into `to`, and watches it: it is stopped past [`MAX_TIME`], or
/// once what it unpacked is [`too_much`].
fn run_watched(mut command: Command, to: &Path, stop: &dyn Fn() -> bool) -> Result<(), Failure> {
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console window over the launcher's.
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().map_err(|e| Failure::Program(e.to_string()))?;
    // What it says when it fails: read as it comes, so that it never waits on a full pipe.
    let mut stderr = child.stderr.take();
    let said = std::thread::spawn(move || {
        let (mut kept, mut buffer) = (Vec::new(), [0u8; 4096]);
        while let Some(Ok(n @ 1..)) = stderr.as_mut().map(|e| e.read(&mut buffer)) {
            if kept.len() < 4096 {
                kept.extend_from_slice(&buffer[..n]);
            }
        }
        String::from_utf8_lossy(&kept).into_owned()
    });
    let started = Instant::now();
    let mut looked = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failure::Program(e.to_string()));
            }
        }
        std::thread::sleep(Duration::from_millis(100));
        if stop() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Failure::Stopped);
        }
        if looked.elapsed() >= Duration::from_secs(1) {
            looked = Instant::now();
            let wrong = if started.elapsed() > MAX_TIME { Some(format!("it took more than {} minutes", MAX_TIME.as_secs() / 60)) } else { too_much(to) };
            if let Some(why) = wrong {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Failure::Archive(why));
            }
        }
    };
    let said = said.join().unwrap_or_default();
    if status.success() {
        return Ok(());
    }
    let line = said.lines().map(str::trim).find(|l| !l.is_empty()).map(|l| l.chars().take(200).collect::<String>());
    Err(Failure::Program(line.unwrap_or_else(|| format!("it stopped ({status})"))))
}

/// Unpacks the 7z or rar `archive` into the empty folder `to` with the first program of
/// [`tools`] that can, and checks what it unpacked.
fn unpack_by_system(archive: &Path, format: Format, to: &Path, stop: &dyn Fn() -> bool) -> Result<(), String> {
    let name = file_name(archive);
    let tools: Vec<Tool> = tools().into_iter().filter(|t| t.reads(format)).collect();
    if tools.is_empty() {
        return Err(format!(
            "{name} is a {} archive, and nothing on this computer unpacks one: install 7-Zip, or unpack it yourself into the mods folder",
            format.name()
        ));
    }
    let empty = || {
        let _ = std::fs::remove_dir_all(to);
        std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))
    };
    let mut failed = Vec::new();
    for tool in &tools {
        // Each program starts from an empty folder.
        empty()?;
        let done = run_watched(tool.command(archive, to), to, stop).and_then(|()| too_much(to).map_or(Ok(()), |why| Err(Failure::Archive(why))));
        match done {
            Ok(()) => return Ok(()),
            Err(Failure::Program(why)) => failed.push(format!("{}: {why}", tool.label())),
            Err(Failure::Archive(why)) => {
                empty()?;
                return Err(format!("{name} is refused: {why}"));
            }
            Err(Failure::Stopped) => {
                empty()?;
                return Err(STOPPED.into());
            }
        }
    }
    empty()?;
    Err(format!("{name} could not be unpacked ({})", failed.join("; ")))
}

/// Makes every file and folder in `dir` (and `dir`) writable by its owner; links are left as
/// they are, and not followed.
fn make_writable_within(dir: &Path) {
    let Ok(meta) = std::fs::symlink_metadata(dir) else { return };
    if meta.file_type().is_symlink() {
        return;
    }
    if meta.permissions().readonly() {
        let mut permissions = meta.permissions();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            permissions.set_mode(permissions.mode() | if meta.is_dir() { 0o700 } else { 0o200 });
        }
        #[cfg(not(unix))]
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        let _ = std::fs::set_permissions(dir, permissions);
    }
    if meta.is_dir() {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            make_writable_within(&entry.path());
        }
    }
}

/// A folder name for a mod: letters, digits, spaces, `-`, `_` and `.`, not starting with `.`.
pub fn folder_name(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if c.is_alphanumeric() || " -_.".contains(c) { c } else { '_' }).collect();
    // (Windows drops dots and spaces at a name's end: the folder would not be the name saved.)
    let cleaned = cleaned.trim().trim_start_matches('.').trim_end_matches(['.', ' ']).trim().to_string();
    if cleaned.is_empty() { "mod".into() } else { cleaned }
}

/// Installs the archive `archive` (zip, 7z or rar) as mods named after `name` in `mods_dir`:
/// one folder for each Riivolution root in it. The names of the folders made.
#[cfg_attr(not(test), allow(dead_code))]
pub fn install(archive: &Path, name: &str, mods_dir: &Path) -> Result<Vec<String>, String> {
    install_or_stop(archive, name, mods_dir, &|| false)
}

/// [`install`], stopped as soon as `stop` says so, up to the moment the mod's folders are put
/// in the mods folder (which is all at once): a stopped install leaves nothing there.
pub fn install_or_stop(archive: &Path, name: &str, mods_dir: &Path, stop: &dyn Fn() -> bool) -> Result<Vec<String>, String> {
    let staging = mods_dir.join(format!(".unpacking-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staging);
    // What a launcher closed in the middle of an install left.
    remove_stale(mods_dir, |name| name.starts_with(".unpacking-"), SystemTime::now());
    std::fs::create_dir_all(&staging).map_err(|e| format!("{}: {e}", staging.display()))?;
    let result = (|| {
        unpack_or_stop(archive, &staging, stop)?;
        if stop() {
            return Err(STOPPED.into());
        }
        // What an archive made on Windows marked read-only (a Linux unpacker keeps it so): the
        // mod's files are the player's to change, and a mod's own save is written among them.
        make_writable_within(&staging);
        let roots = riivolution_roots(&staging);
        if roots.is_empty() {
            return Err(
                "it has no riivolution folder with an XML file in it, so it is not a Riivolution mod: see its page on GameBanana for how it is used".to_string()
            );
        }
        let base = folder_name(name);
        let mut made = Vec::new();
        for (i, root) in roots.iter().enumerate() {
            let first = if roots.len() == 1 { base.clone() } else { format!("{base} {}", i + 1) };
            let mut folder = first.clone();
            let mut n = 2;
            while mods_dir.join(&folder).exists() {
                folder = format!("{first} ({n})");
                n += 1;
            }
            if let Err(e) = rename_soon(root, &mods_dir.join(&folder)) {
                // All of the archive or none of it: what was moved already goes again.
                for moved in &made {
                    let _ = std::fs::remove_dir_all(mods_dir.join(moved));
                }
                return Err(format!("{}: {e}", mods_dir.join(&folder).display()));
            }
            made.push(folder);
        }
        Ok(made)
    })();
    let _ = std::fs::remove_dir_all(&staging);
    result
}

/// How old a folder of an install's (`.unpacking-<process>`) or a file of a download
/// (`.downloads`) is when nothing can be using it: no install takes an hour (an unpacking program
/// is stopped after [`MAX_TIME`]), and a download writes at least once a minute or stops.
const STALE: Duration = Duration::from_secs(60 * 60);

/// Removes what `dir` holds that `wanted` names and that was last changed [`STALE`] or longer
/// before `now`: what a launcher closed in the middle of an install or a download left.
pub fn remove_stale(dir: &Path, wanted: impl Fn(&str) -> bool, now: SystemTime) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let changed = entry.metadata().and_then(|m| m.modified()).ok();
        let old = changed.is_some_and(|changed| now.duration_since(changed).is_ok_and(|age| age >= STALE));
        if !wanted(&name) || !old {
            continue;
        }
        let path = entry.path();
        let gone = if entry.file_type().is_ok_and(|t| t.is_dir()) { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        match gone {
            Ok(()) => eprintln!("[mods] removed {}, left by an install that did not finish", path.display()),
            Err(e) => eprintln!("[mods] {} could not be removed: {e}", path.display()),
        }
    }
}

/// Renames `from` to `to`, trying again for a moment when it fails: on Windows a virus scanner
/// or the search indexer reads what was just unpacked, and a folder cannot be moved while they do.
fn rename_soon(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        match std::fs::rename(from, to) {
            Err(e) if tries < 6 && e.kind() != std::io::ErrorKind::NotFound && !to.exists() => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(250 * tries));
            }
            done => return done,
        }
    }
}

/// A rar archive (RAR 4, stored) made by hand for the tests: `Mod/riivolution/mod.xml`
/// (`<wiidisc/>`) and `Mod/files/a.arc` (`a`). Nothing here writes rar archives.
#[cfg(test)]
pub(crate) const TEST_RAR: [u8; 140] = [
    0x52, 0x61, 0x72, 0x21, 0x1a, 0x07, 0x00, 0xcf, 0x90, 0x73, 0x00, 0x00, 0x0d, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x7f, 0x18, 0x74, 0x00,
    0x80, 0x37, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x03, 0xc7, 0x11, 0x2c, 0x33, 0x00, 0x00, 0x21, 0x5a, 0x14, 0x30, 0x17, 0x00,
    0xa4, 0x81, 0x00, 0x00, 0x4d, 0x6f, 0x64, 0x2f, 0x72, 0x69, 0x69, 0x76, 0x6f, 0x6c, 0x75, 0x74, 0x69, 0x6f, 0x6e, 0x2f, 0x6d, 0x6f, 0x64, 0x2e,
    0x78, 0x6d, 0x6c, 0x3c, 0x77, 0x69, 0x69, 0x64, 0x69, 0x73, 0x63, 0x2f, 0x3e, 0x3e, 0x06, 0x74, 0x00, 0x80, 0x2f, 0x00, 0x01, 0x00, 0x00, 0x00,
    0x01, 0x00, 0x00, 0x00, 0x03, 0x43, 0xbe, 0xb7, 0xe8, 0x00, 0x00, 0x21, 0x5a, 0x14, 0x30, 0x0f, 0x00, 0xa4, 0x81, 0x00, 0x00, 0x4d, 0x6f, 0x64,
    0x2f, 0x66, 0x69, 0x6c, 0x65, 0x73, 0x2f, 0x61, 0x2e, 0x61, 0x72, 0x63, 0x61, 0xc4, 0x3d, 0x7b, 0x00, 0x40, 0x07, 0x00,
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_with(path: &Path, files: &[(&str, &[u8])]) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, bytes) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sb4-mod-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("mods")).unwrap();
        dir
    }


    #[test]
    fn a_mod_is_installed_from_its_riivolution_root() {
        let dir = scratch("zip");
        let archive = dir.join("luigi.zip");
        zip_with(&archive, &[("Luigi v2/Riivolution/luigi.xml", b"<wiidisc/>"), ("Luigi v2/Luigi/files/a.arc", b"a"), ("__MACOSX/x", b"")]);
        assert_eq!(install(&archive, "Luigi: the mod", &dir.join("mods")).unwrap(), vec!["Luigi_ the mod"]);
        assert!(dir.join("mods/Luigi_ the mod/Riivolution/luigi.xml").is_file());
        assert!(dir.join("mods/Luigi_ the mod/Luigi/files/a.arc").is_file());
        // Again: another folder, and nothing left of the unpacking.
        assert_eq!(install(&archive, "Luigi: the mod", &dir.join("mods")).unwrap(), vec!["Luigi_ the mod (2)"]);
        assert_eq!(std::fs::read_dir(dir.join("mods")).unwrap().count(), 2);

        let not_a_mod = dir.join("textures.zip");
        zip_with(&not_a_mod, &[("tex1_64x64_abc.png", b"x")]);
        assert!(install(&not_a_mod, "t", &dir.join("mods")).is_err());
        let unsafe_zip = dir.join("bad.zip");
        zip_with(&unsafe_zip, &[("../evil.txt", b"x")]);
        assert!(unpack(&unsafe_zip, &dir.join("out")).is_err());
        assert!(!dir.join("evil.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stopped_install_leaves_nothing_in_the_mods_folder() {
        let dir = scratch("stop");
        let archive = dir.join("luigi.zip");
        zip_with(&archive, &[("Luigi/riivolution/luigi.xml", b"<wiidisc/>"), ("Luigi/files/a.arc", b"a"), ("Luigi/files/b.arc", b"b")]);
        let mods = dir.join("mods");
        // Stopped part way through the unpacking, and once it is unpacked but not yet put in
        // the mods folder.
        for stop_at in [2, 4] {
            let asked = std::cell::Cell::new(0);
            let stop = || {
                asked.set(asked.get() + 1);
                asked.get() >= stop_at
            };
            assert_eq!(install_or_stop(&archive, "Luigi", &mods, &stop).unwrap_err(), STOPPED);
            assert_eq!(std::fs::read_dir(&mods).unwrap().count(), 0, "nothing is left (stopped at {stop_at})");
        }
        // Not stopped, it installs.
        assert_eq!(install_or_stop(&archive, "Luigi", &mods, &|| false).unwrap(), vec!["Luigi"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_format_is_read_from_the_first_bytes_not_the_name() {
        let dir = scratch("format");
        let rar = dir.join("named.zip");
        std::fs::write(&rar, TEST_RAR).unwrap();
        assert_eq!(Format::of(&rar), Some(Format::Rar));
        let zip = dir.join("named.rar");
        zip_with(&zip, &[("a", b"a")]);
        assert_eq!(Format::of(&zip), Some(Format::Zip));
        let text = dir.join("readme.7z");
        std::fs::write(&text, "not an archive").unwrap();
        assert_eq!(Format::of(&text), None);
        assert!(unpack(&text, &dir.join("out")).unwrap_err().contains("not a zip, 7z or rar archive"));
        assert_eq!(Format::named("Mod_V1.7Z"), Some(Format::SevenZip));
        assert_eq!(Format::named("mod.tar.gz"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Where this computer has a program that reads rar archives (every Windows 10 since its
    /// 2018 update, and macOS, have one), a rar mod installs as a zip one does.
    #[test]
    fn a_rar_mod_is_installed_where_the_system_reads_rar() {
        if !tools().iter().any(|t| t.reads(Format::Rar)) {
            eprintln!("nothing here reads rar archives: not tried");
            return;
        }
        let dir = scratch("rar");
        let archive = dir.join("starshine.rar");
        std::fs::write(&archive, TEST_RAR).unwrap();
        assert_eq!(install(&archive, "Super Mario Starshine", &dir.join("mods")).unwrap(), vec!["Super Mario Starshine"]);
        assert_eq!(std::fs::read(dir.join("mods/Super Mario Starshine/riivolution/mod.xml")).unwrap(), b"<wiidisc/>");
        assert_eq!(std::fs::read(dir.join("mods/Super Mario Starshine/files/a.arc")).unwrap(), b"a");
        // Nothing left of the unpacking.
        assert_eq!(std::fs::read_dir(dir.join("mods")).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A 7z mod, made by the system's bsdtar (which writes them too), where there is one.
    #[test]
    fn a_7z_mod_is_installed_where_the_system_reads_7z() {
        let Some(Tool::Bsdtar(tar)) = tools().into_iter().find(|t| matches!(t, Tool::Bsdtar(_))) else {
            eprintln!("no bsdtar here to make a 7z archive with: not tried");
            return;
        };
        let dir = scratch("7z");
        let source = dir.join("source");
        std::fs::create_dir_all(source.join("Galaxy 63/Riivolution")).unwrap();
        std::fs::create_dir_all(source.join("Galaxy 63/files/StageData")).unwrap();
        std::fs::write(source.join("Galaxy 63/Riivolution/g63.xml"), "<wiidisc/>").unwrap();
        std::fs::write(source.join("Galaxy 63/files/StageData/a.arc"), vec![7u8; 100_000]).unwrap();
        let archive = dir.join("galaxy63.7z");
        let made = Command::new(&tar).arg("--format").arg("7zip").arg("-c").arg("-f").arg(&archive).arg("-C").arg(&source).arg("Galaxy 63").status().unwrap();
        assert!(made.success());
        assert_eq!(Format::of(&archive), Some(Format::SevenZip));
        assert_eq!(install(&archive, "Super Mario Galaxy 63", &dir.join("mods")).unwrap(), vec!["Super Mario Galaxy 63"]);
        assert_eq!(std::fs::read(dir.join("mods/Super Mario Galaxy 63/files/StageData/a.arc")).unwrap().len(), 100_000);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_was_unpacked_is_tallied_and_too_much_said() {
        let dir = scratch("tally");
        std::fs::create_dir_all(dir.join("out/a/b")).unwrap();
        std::fs::write(dir.join("out/a/b/c"), [0u8; 10]).unwrap();
        std::fs::write(dir.join("out/d"), [0u8; 5]).unwrap();
        assert_eq!(tally(&dir.join("out")), (15, 4, false));
        assert_eq!(too_much(&dir.join("out")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_an_unfinished_install_left_is_removed_once_it_is_old() {
        let dir = std::env::temp_dir().join(format!("sb4-mods-stale-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for folder in [".unpacking-1", ".unpacking-2/riivolution", "Luigi"] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        let unpacking = |name: &str| name.starts_with(".unpacking-");
        // Just made: another launcher may be unpacking there.
        remove_stale(&dir, unpacking, SystemTime::now());
        assert!(dir.join(".unpacking-1").is_dir() && dir.join(".unpacking-2").is_dir());
        // An hour on, nothing can be.
        remove_stale(&dir, unpacking, SystemTime::now() + STALE + Duration::from_secs(1));
        assert!(!dir.join(".unpacking-1").exists() && !dir.join(".unpacking-2").exists());
        assert!(dir.join("Luigi").is_dir(), "a mod is never touched");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_an_archive_left_read_only_is_made_writable() {
        let dir = scratch("read-only");
        let save = dir.join("Mod").join("SaveGame");
        std::fs::create_dir_all(&save).unwrap();
        let file = save.join("GameData.bin");
        std::fs::write(&file, b"start").unwrap();
        for path in [&file, &save] {
            let mut p = std::fs::metadata(path).unwrap().permissions();
            p.set_readonly(true);
            std::fs::set_permissions(path, p).unwrap();
        }
        make_writable_within(&dir);
        assert!(!std::fs::metadata(&file).unwrap().permissions().readonly());
        assert!(!std::fs::metadata(&save).unwrap().permissions().readonly());
        std::fs::write(save.join("new.bin"), b"made").unwrap();
        std::fs::write(&file, b"changed").unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_are_made_safe() {
        assert_eq!(folder_name("../a/b"), "_a_b");
        assert_eq!(folder_name(""), "mod");
        assert_eq!(folder_name("Galaxy Remix v1. "), "Galaxy Remix v1");
    }
}
