//! The games on the engine other than Galaxy 2, each released on its own: `<Name>-<version>-<system>`
//! with one program, `sb4` built with `SB4_PORT=<game>` and that game's source inside it
//! (`SB4_SETUP_SOURCE`). RecompLauncher's two steps are then this game's:
//!
//! - `prepare --game=<disc image or folder> [--common-key=<file>]`: checks the copy is this game,
//!   puts its files in `<data>/<Name>/extracted`, unpacks the source beside them, recompiles the
//!   game's program from the copy and builds it (installing Rust, and on Windows Microsoft's C++
//!   build tools, only with their licences accepted), printing `progress` lines as it goes. Run
//!   again for the same release and copy, it says `progress 1 Already built`; without `--game` it
//!   builds again from the files it kept. `--dlss`, `--fsr` and `--xess`, each with its maker's
//!   licence accepted, fetch that upscaler too.
//! - `play [options]`: starts the built game on those files, its saves in `<data>/nand`, its
//!   settings in `<data>` (as `RECOMPLAUNCHER_DATA`), and what it prints in `<data>/logs/game.log`.
//!
//! Galaxy 2 keeps FaceShip's own setup (`setup.rs`, `recomplauncher.rs`), with its launcher.

use crate::{Args, build, recomplauncher, setup};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};

/// A game released on its own.
#[derive(Debug)]
pub(crate) struct Port {
    /// Its folder under `games/`, and `SB4_PORT`'s value.
    pub id: &'static str,
    /// The release's name: its repository's, its archives' and its folder's.
    pub name: &'static str,
    /// The game, as players know it.
    pub title: &'static str,
    /// The discs it is made from (its game IDs): those `game.cfg` was written for.
    pub ids: &'static [&'static str],
    /// The program its cargo package builds.
    pub bin: &'static str,
}

/// Every game released on its own.
pub(crate) const PORTS: &[Port] = &[
    Port { id: "smg1", name: "SMGWiiRecomp", title: "Super Mario Galaxy", ids: &["RMGE01"], bin: "smg1" },
    Port { id: "nsmbw", name: "NSMBWWiiRecomp", title: "New Super Mario Bros. Wii", ids: &["SMNE01"], bin: "nsmbw" },
    Port { id: "mkwii", name: "MKWWiiRecomp", title: "Mario Kart Wii", ids: &["RMCE01"], bin: "mkwii" },
    Port { id: "rayman", name: "ROWiiRecomp", title: "Rayman Origins", ids: &["SOJE41"], bin: "rayman" },
    Port { id: "bully", name: "BullyWiiRecomp", title: "Bully: Scholarship Edition", ids: &["RB7E54"], bin: "bully" },
    Port { id: "dkcr", name: "DKCRWiiRecomp", title: "Donkey Kong Country Returns", ids: &["SF8E01"], bin: "dkcr" },
    Port { id: "epicmickey", name: "DEMWiiRecomp", title: "Disney Epic Mickey", ids: &["SEME4Q"], bin: "epicmickey" },
    Port { id: "kirby", name: "KRtDWiiRecomp", title: "Kirby's Return to Dreamland", ids: &["SUKE01"], bin: "kirby" },
];

/// The game this program was built for (`SB4_PORT` when it was compiled), if not Galaxy 2.
pub(crate) fn this() -> Option<&'static Port> {
    by_id(option_env!("SB4_PORT")?)
}

pub(crate) fn by_id(id: &str) -> Option<&'static Port> {
    PORTS.iter().find(|port| port.id == id)
}

/// The file in the data folder that says a build is whole, and what it was made from.
const STAMP: &str = "built.txt";

impl Port {
    /// Its folder in the data folder: the source, the game's files and the build.
    fn folder(&self, data: &Path) -> PathBuf {
        data.join(self.name)
    }

    fn game_dir(&self, root: &Path) -> PathBuf {
        root.join("games").join(self.id)
    }

    /// The game's program, as its build makes it.
    fn program(&self, root: &Path) -> PathBuf {
        self.game_dir(root).join("target").join("release").join(format!("{}{}", self.bin, std::env::consts::EXE_SUFFIX))
    }

    fn stamp(&self, source: &str, game: &str, kits: &[&sb4_kits::Kit]) -> String {
        let kits: String = kits.iter().map(|kit| format!("kit {}\n", kit.id)).collect();
        format!("{} {}\nsource {source}\nsystem {}-{}\ngame {game}\n{kits}", self.name, env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH)
    }
}

/// The game ID of a disc image, or of an extracted folder (its `sys/boot.bin`).
fn game_id(path: &Path) -> Result<String, String> {
    if path.is_dir() {
        let boot = ["sys/boot.bin", "DATA/sys/boot.bin"].iter().map(|rel| path.join(rel)).find(|p| p.is_file());
        let boot = boot.ok_or_else(|| format!("{} is not an extracted copy of a Wii disc: it has no sys/boot.bin", path.display()))?;
        let bytes = std::fs::read(&boot).map_err(|e| format!("{}: {e}", boot.display()))?;
        return bytes.get(..6).map(|id| String::from_utf8_lossy(id).into_owned()).ok_or_else(|| format!("{} is too short", boot.display()));
    }
    let mut image = sb4_disc::open_image(path).map_err(|e| format!("{} can't be read as a disc image: {e}", path.display()))?;
    let header = sb4_disc::DiscHeader::read(image.as_mut()).map_err(|e| format!("{} can't be read as a disc image: {e}", path.display()))?;
    Ok(header.game_id)
}

/// The folder an extracted copy keeps `sys` and `files` in.
fn disc_root(path: &Path) -> PathBuf {
    if path.join("DATA").join("sys").is_dir() { path.join("DATA") } else { path.to_path_buf() }
}

/// What a player who starts the program by itself is told: RecompLauncher sets the game up, or
/// these two commands do.
pub(crate) fn tell_how(port: &Port) {
    let exe = format!("{}{}", port.name, std::env::consts::EXE_SUFFIX);
    println!("{} {}: {} recompiled to run natively.", port.name, env!("CARGO_PKG_VERSION"), port.title);
    println!();
    println!("The easy way is RecompLauncher (recomplauncher.com): add {} there, pick your copy of the game, and press Play.", port.name);
    println!();
    println!("By hand, from a terminal in this folder: build the game once from your copy (needs Rust, and on Windows");
    println!("Microsoft's C++ build tools), then play:");
    println!("  {exe} prepare --game=<your disc image or extracted folder> --out=<folder> --accept-rust-license --accept-microsoft-license");
    println!("  {exe} play --out=<folder>");
}

/// `sb4 prepare` for this game.
pub(crate) fn prepare(port: &Port, args: &Args) -> ExitCode {
    match prepare_in(port, args) {
        Ok(code) => code,
        Err(e) => {
            println!("error: {}", recomplauncher::sentence(&e));
            ExitCode::FAILURE
        }
    }
}

fn prepare_in(port: &Port, args: &Args) -> Result<ExitCode, String> {
    if !setup::is_setup_program() {
        return Err(format!("`sb4 prepare` is {}'s setup program's: a checkout builds the game with `sb4 recompile` and cargo", port.name));
    }
    if !args.positional.is_empty() {
        return Err(format!("`sb4 prepare` takes the game as --game=<file>, not {}", args.positional.join(" ")));
    }
    let (data, root) = match (args.flags.get("out"), recomplauncher::data_dir()) {
        (Some(out), data) => {
            let root = setup::absolute(Path::new(out));
            (data.or_else(|| root.parent().map(Path::to_path_buf)).ok_or("--out needs a folder that is in another one")?, root)
        }
        (None, Some(data)) => (data.clone(), port.folder(&data)),
        (None, None) => return Err(format!("say where {} goes: --out=<folder> (RecompLauncher gives its game folder as RECOMPLAUNCHER_DATA)", port.name)),
    };
    let extracted = root.join("extracted");
    recomplauncher::progress(0.0, "Checking your copy of the game");

    // The copy, and its key, before anything is done.
    let game = args.flags.get("game").filter(|g| !g.is_empty()).map(|game| setup::absolute(Path::new(game)));
    let mut key = None;
    let id = match &game {
        Some(path) => {
            let id = match game_id(path) {
                Ok(id) => id,
                Err(e) => return Ok(recomplauncher::wrong_input("game", &e)),
            };
            if !port.ids.contains(&id.as_str()) {
                return Ok(recomplauncher::wrong_input(
                    "game",
                    &format!("that is the disc {id}, not {} ({}): this recompilation is made from that disc only", port.title, port.ids.join(" or ")),
                ));
            }
            if path.is_file() {
                match setup::needs_key(path) {
                    Err(e) => return Ok(recomplauncher::wrong_input("game", &format!("{} can't be read as a disc image: {e}", path.display()))),
                    Ok(false) => {}
                    Ok(true) => {
                        let file = args.flags.get("common-key").filter(|k| !k.is_empty()).map(|k| setup::absolute(Path::new(k))).or_else(|| setup::find_key_file(path));
                        match file {
                            Some(file) => {
                                if let Err(e) = setup::check_key_file(path, &file) {
                                    return Ok(recomplauncher::wrong_input("key", &e));
                                }
                                key = Some(file);
                            }
                            None => {
                                return Ok(recomplauncher::wrong_input(
                                    "key",
                                    "this disc image keeps the game encrypted, and reading it needs the Wii's common key: pick the key file \
                                     (16 bytes, or 32 hex digits in a text file). An RVZ or WIA image made with Dolphin needs none",
                                ));
                            }
                        }
                    }
                }
            }
            id
        }
        // Set up again without the copy: from the files kept.
        None => match game_id(&extracted) {
            Ok(id) if port.ids.contains(&id.as_str()) => id,
            _ => return Ok(recomplauncher::wrong_input("game", &format!("{}'s copy of the game's files is not in its folder any more: pick your copy of the game again", port.name))),
        },
    };

    let stamp_file = data.join(STAMP);
    let kits = recomplauncher::accepted_kits(args);
    let stamp = port.stamp(&setup::source_id().unwrap_or_default(), &id, &kits);
    let same_copy = game.is_none() || game_id(&extracted).is_ok_and(|have| have == id);
    if same_copy && std::fs::read_to_string(&stamp_file).is_ok_and(|text| text == stamp) && port.program(&root).is_file() {
        recomplauncher::progress(1.0, "Already built");
        return Ok(ExitCode::SUCCESS);
    }

    let installs = recomplauncher::allowed_installs(args, port.name)?;
    // A build cut short never looks whole: the stamp goes first, and comes back at the end.
    match std::fs::remove_file(&stamp_file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{} could not be removed: {e}", stamp_file.display())),
        _ => {}
    }
    std::fs::create_dir_all(&root).map_err(|e| format!("{} could not be made: {e}", root.display()))?;
    if !installs.is_empty() {
        recomplauncher::progress(0.02, "Installing what building needs");
        for install in &installs {
            install.run(&root).map_err(|e| e.to_string())?;
        }
    }
    setup::check_rust().map_err(|e| e.to_string())?;

    recomplauncher::progress(0.1, "Unpacking the source");
    setup::unpack_source(&root).map_err(|e| format!("the source could not be unpacked: {e}"))?;

    if let Some(path) = &game {
        recomplauncher::progress(0.15, "Putting the game's files in place");
        put_files(path, key.as_deref(), &extracted)?;
    }

    recomplauncher::progress(0.3, "Recompiling the game's program");
    let game_dir = port.game_dir(&root);
    crate::recompile_game(&extracted, &game_dir, &root).map_err(|e| format!("recompiling stopped: {e}"))?;

    recomplauncher::progress(0.4, "Building the game (this takes a while)");
    let jobs = build::game_jobs_env(build::cores());
    build::run_tagged("game", "building the game", &game_dir, "cargo", &["build".into(), "--release".into()], &jobs)?;
    if !port.program(&root).is_file() {
        return Err(format!("the build ended, but the game's program is not in {}: set up again", port.program(&root).display()));
    }
    // The game reads PlayStation and Switch pads' motion through SDL 3 beside it (on Linux its
    // window too, where the system has none). A download that fails leaves the game built.
    recomplauncher::progress(0.98, "Getting SDL 3, for gamepads with motion sensors");
    if let Some(dir) = port.program(&root).parent()
        && let Err(e) = crate::sdl::place(&root.join("sdl"), &[dir.to_path_buf()])
    {
        println!("note: {e}; without SDL 3 beside the game, PlayStation and Switch pads are read without their motion, touchpad and vibration");
    }
    // The upscalers chosen, from their makers' own pages. One that could not be had leaves the game
    // built, and is tried again the next time: the stamp says only those that are there.
    let mut have = kits.clone();
    if !kits.is_empty() {
        recomplauncher::progress(0.985, "Getting the upscalers you chose");
        // (Beside the game's program, where it looks for them: see `kits_dir` in the host.)
        let program = port.program(&root);
        let failed = build::fetch_kits(program.parent().unwrap_or(&root), &kits);
        for id in &failed {
            println!("note: {id} could not be downloaded: the game is built without it, and setting up again tries once more");
        }
        have.retain(|kit| !failed.iter().any(|id| id == kit.id));
    }
    let stamp = port.stamp(&setup::source_id().unwrap_or_default(), &id, &have);
    std::fs::write(&stamp_file, stamp).map_err(|e| format!("{} could not be written: {e}", stamp_file.display()))?;
    recomplauncher::progress(1.0, "Ready to play");
    Ok(ExitCode::SUCCESS)
}

/// The copy's files into `to`, in place of any there: unpacked from a disc image, or copied
/// from an extracted folder.
fn put_files(from: &Path, key: Option<&Path>, to: &Path) -> Result<(), String> {
    if to.exists() {
        std::fs::remove_dir_all(to).map_err(|e| format!("{} could not be emptied: {e}", to.display()))?;
    }
    if from.is_dir() {
        return copy_dir(&disc_root(from), to);
    }
    let key = key.map(sb4_disc::load_key_file).transpose().map_err(|e| format!("the key file can't be used: {e}"))?;
    let mut last = 0.0f32;
    sb4_disc::extract_image(from, key.as_ref(), to, |done, total, _| {
        let part = done as f32 / total.max(1) as f32;
        if part - last >= 0.1 {
            last = part;
            recomplauncher::progress(0.15 + 0.15 * part, "Putting the game's files in place");
        }
        Ok(())
    })
    .map_err(|e| format!("the game's files could not be read from {}: {e}", from.display()))?;
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{} could not be made: {e}", to.display()))?;
    for entry in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let entry = entry.map_err(|e| format!("{}: {e}", from.display()))?;
        let (path, dest) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy_dir(&path, &dest)?;
        } else {
            std::fs::copy(&path, &dest).map_err(|e| format!("{} could not be copied: {e}", path.display()))?;
        }
    }
    Ok(())
}

/// `sb4 play` for this game.
pub(crate) fn play(port: &Port, raw: &[String]) -> ExitCode {
    let (out, options) = recomplauncher::split_play_args(raw);
    let data = recomplauncher::data_dir();
    let Some(root) = out.map(|out| setup::absolute(&out)).or_else(|| data.as_deref().map(|data| port.folder(data))) else {
        eprintln!("error: say where {} is: --out=<folder> (RecompLauncher gives its game folder as RECOMPLAUNCHER_DATA)", port.name);
        return ExitCode::FAILURE;
    };
    let data = data.or_else(|| root.parent().map(Path::to_path_buf)).unwrap_or_else(|| root.clone());
    let logs = data.join("logs");
    let log = logs.join("game.log");
    let opened = std::fs::create_dir_all(&logs).and_then(|()| {
        if log.is_file() {
            std::fs::rename(&log, logs.join("game.previous.log"))?;
        }
        std::fs::File::create(&log)
    });
    let mut file = match opened {
        Ok(file) => file,
        Err(e) => {
            eprintln!("error: {} could not be written: {e}", log.display());
            return ExitCode::FAILURE;
        }
    };
    let fail = |file: &mut std::fs::File, why: String| {
        let why = recomplauncher::sentence(&why);
        let _ = writeln!(file, "error: {why}");
        eprintln!("error: {why}");
        ExitCode::FAILURE
    };
    let program = port.program(&root);
    if !program.is_file() {
        return fail(&mut file, format!("{} is not built in {}: set it up again (in RecompLauncher: Set Up Your Game Copy)", port.name, root.display()));
    }
    let (stdout, stderr) = match (file.try_clone(), file.try_clone()) {
        (Ok(stdout), Ok(stderr)) => (stdout, stderr),
        (Err(e), _) | (_, Err(e)) => return fail(&mut file, format!("{} could not be shared with the game: {e}", log.display())),
    };
    let mut command = build::command(&program);
    command.env(sb4_settings::LAUNCHER_DATA, &data).arg("--nand").arg(data.join("nand")).arg("--disc").arg(root.join("extracted"));
    command.args(options).stdin(Stdio::null()).stdout(stdout).stderr(stderr);
    if let Some(dir) = program.parent() {
        command.current_dir(dir);
    }
    match command.status() {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(status) => std::process::exit(recomplauncher::failure_code(status)),
        Err(e) => fail(&mut file, format!("the game could not start ({}): {e}", program.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_port_has_its_folder_and_a_name_of_its_own() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        for port in PORTS {
            let cargo = std::fs::read_to_string(root.join("games").join(port.id).join("Cargo.toml")).unwrap_or_default();
            assert!(cargo.contains(&format!("name = \"{}\"", port.bin)), "games/{}/Cargo.toml builds {}", port.id, port.bin);
            assert!(port.name.ends_with("WiiRecomp") && PORTS.iter().filter(|p| p.name == port.name).count() == 1, "{}", port.name);
            assert!(!port.ids.is_empty() && port.ids.iter().all(|id| id.len() == 6));
        }
        assert!(by_id("smg2").is_none(), "Galaxy 2 keeps FaceShip's setup");
    }

    #[test]
    fn a_stamp_changes_with_the_release_and_the_copy() {
        let port = by_id("kirby").unwrap();
        assert_eq!(port.stamp("a", "SUKE01", &[]), port.stamp("a", "SUKE01", &[]));
        assert_ne!(port.stamp("a", "SUKE01", &[]), port.stamp("b", "SUKE01", &[]));
        assert_ne!(port.stamp("a", "SUKE01", &[]), port.stamp("a", "SUKP01", &[]));
        let kit = sb4_kits::find("xess").unwrap();
        assert_ne!(port.stamp("a", "SUKE01", &[]), port.stamp("a", "SUKE01", &[kit]), "an upscaler chosen later is fetched");
    }

    #[test]
    fn an_extracted_folder_tells_its_game() {
        let dir = std::env::temp_dir().join(format!("sb4-port-id-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("DATA").join("sys")).unwrap();
        std::fs::write(dir.join("DATA").join("sys").join("boot.bin"), b"SUKE01rest").unwrap();
        assert_eq!(game_id(&dir).unwrap(), "SUKE01");
        assert_eq!(disc_root(&dir), dir.join("DATA"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
