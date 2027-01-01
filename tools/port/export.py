"""Puts one game's release repository together from this checkout.

    python tools/port/export.py <game> <the game repository's folder>

The repository gets the engine (everything git tracks here) with only that game's folder under
games/, and of its own: README.md, recomplauncher.json and .github/workflows/release.yml (made
from tools/port/release.yml). Files the last export wrote that the engine no longer has are
removed (listed in .export-files); nothing else in the folder is touched, .git included.
The games' names and disc IDs are those of tools/sb4/src/ports.rs.
"""
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
OWNER = "mpolizel"

# id: (repository and program name, title, disc IDs, known issues, if any)
PORTS = {
    "smg1": ("SMGWiiRecomp", "Super Mario Galaxy", ["RMGE01"], "Brief picture glitches were seen with HDR and an ultrawide picture on."),
    "nsmbw": ("NSMBWWiiRecomp", "New Super Mario Bros. Wii", ["SMNE01"], ""),
    "mkwii": ("MKWWiiRecomp", "Mario Kart Wii", ["RMCE01"], "The GameCube controller does not work yet."),
    "rayman": ("ROWiiRecomp", "Rayman Origins", ["SOJE41"], ""),
    "bully": ("BullyWiiRecomp", "Bully: Scholarship Edition", ["RB7E54"], ""),
    "dkcr": ("DKCRWiiRecomp", "Donkey Kong Country Returns", ["SF8E01"], ""),
    "epicmickey": ("DEMWiiRecomp", "Disney Epic Mickey", ["SEME4Q"], ""),
    "kirby": ("KRtDWiiRecomp", "Kirby's Return to Dreamland", ["SUKE01"], ""),
}

# What the coming release brings to those who have the last one (none: its first release).
ICON = "The Wii recomps' own icon."
MENU = "The settings (F2) show only what this game has, and all of it works: the game's language"
SPEAKER = "The sounds the game plays from the Wii Remote's speaker are heard."
BACKUPS = "Your save is backed up before the game writes over it (see the README)."
PLAYERS = "Up to {} can play, each with a gamepad or a Wii Remote of their own (Controls, in the settings)."
CLASSIC = "A gamepad can be a Classic Controller (Controls, in the settings)."
VOLUMES = MENU + ", and the volumes of the music and of the effects."
COUNTERS = "Clocks and counters no longer lose digits for a moment on screens faster than 60 Hz."
NEWS = {
    "smg1": [MENU + ", the volumes of the music and of the effects, and how fast text appears.", COUNTERS, BACKUPS, ICON],
    "nsmbw": [PLAYERS.format("four"), VOLUMES, SPEAKER, COUNTERS, BACKUPS, ICON],
    "mkwii": [PLAYERS.format("four"), CLASSIC, "The square in the sky is gone, and what is far away is blurred as on the console.", "With DLSS, FSR or XeSS the clock and the texts stay sharp in a race.", VOLUMES, SPEAKER, COUNTERS, BACKUPS, ICON],
    "kirby": ["A gamepad's stick moves Kirby, and the lower buttons jump and inhale.", "Shadows are see-through, as on the console: they were solid black.", PLAYERS.format("four"), VOLUMES, SPEAKER, COUNTERS, BACKUPS, ICON],
    "rayman": [PLAYERS.format("four"), CLASSIC, MENU + ".", SPEAKER, COUNTERS, BACKUPS, ICON],
    "dkcr": [PLAYERS.format("two"), MENU + ".", SPEAKER, COUNTERS, BACKUPS, ICON],
    "bully": ["Two can play the multiplayer games, each with a gamepad or a Wii Remote of their own.", MENU + ".", SPEAKER, COUNTERS, BACKUPS, ICON],
    "epicmickey": [MENU + ".", SPEAKER, COUNTERS, BACKUPS, ICON],
}

# Engine files that are another release's, not a game's.
LEFT_OUT = ("game/", "games/", ".github/", "recomplauncher.json", "README.md", "PLAN.md", "CONTRIBUTING.md")

BADGE = (
    '<a href="https://recomplauncher.com"><picture><source media="(prefers-color-scheme: dark)" '
    'srcset="https://recomplauncher.com/assets/press/launcher/badge-light.svg"><img alt="Get it on RecompLauncher" '
    'src="https://recomplauncher.com/assets/press/launcher/badge-dark.svg" height="48"></picture></a>'
)

COFFEE = "https://buymeacoffee.com/mpolizel"


def manifest(gid):
    name, title, ids, _ = PORTS[gid]
    exe = [f"{name}.exe", f"{name}-x86_64.AppImage"]
    return {
        "$schema": "https://recomplauncher.com/schema/recomplauncher.json",
        "format": 1,
        "name": name,
        "repo": f"{OWNER}/{name}",
        "inputs": [
            {
                "id": "game",
                "label": f"Your copy of {title} ({', '.join(ids)}): an RVZ or WIA image made with Dolphin, an ISO, WBFS or CISO image (with the Wii's common key), or a folder Dolphin extracted it to.",
                "role": "game",
                "formats": [
                    {"type": "file", "extensions": ["rvz", "wia"]},
                    {"type": "file", "extensions": ["iso", "wbfs", "ciso"], "requires": ["key"]},
                    {"type": "folder"},
                ],
                "check": {"ids": ids},
            },
            {
                "id": "key",
                "label": "The Wii's common key, which an ISO, WBFS or CISO image needs: a 16-byte file, or 32 hex digits in a text file.",
                "role": "key",
                "formats": [{"type": "file"}],
            },
        ],
        "prepare": {
            "program": exe,
            "args": ["prepare", "--game={input:game}", "--common-key={input:key}", f"--out={{data}}/{name}"],
            "label": f"Building {name} from your copy (about 15 minutes the first time)",
            "done": ["{data}/built.txt"],
            "keeps_copy": True,
            "options": [
                {
                    "id": "rust",
                    "label": "Rust",
                    "note": f"{name} is built on this PC with Rust. Where Rust is missing or too old, setup installs or updates it with Rust's own installer, rustup (about 1.5 GB from rust-lang.org, for your user).",
                    "required": True,
                    "args": ["--accept-rust-license"],
                    "license": {"name": "Rust's licences (MIT and Apache 2.0)", "url": "https://www.rust-lang.org/policies/licenses"},
                },
                {
                    "id": "msvc",
                    "label": "Microsoft's C++ build tools",
                    "note": "On Windows the build needs Microsoft's C++ build tools. Where they are missing, setup installs them with Microsoft's own installer (about 5 GB from Microsoft; Windows asks you to allow it).",
                    "os": ["windows"],
                    "required": True,
                    "args": ["--accept-microsoft-license"],
                    "license": {"name": "Microsoft Software License Terms", "url": "https://visualstudio.microsoft.com/license-terms/"},
                },
                {
                    "id": "dlss",
                    "label": "NVIDIA DLSS",
                    "note": "DLSS upscaling, Ray Reconstruction and frame generation, from NVIDIA's GitHub (276 MB). While DLSS is on in the game, NVIDIA's driver updater runs at each start and contacts NVIDIA.",
                    "os": ["windows"],
                    "gpu": "nvidia",
                    "args": ["--dlss", "--accept-nvidia-license"],
                    "license": {"name": "NVIDIA RTX SDKs license", "url": "https://github.com/NVIDIA/DLSS/blob/v310.9.16/LICENSE.txt"},
                },
                {
                    "id": "fsr",
                    "label": "AMD FSR (AMD's own library)",
                    "note": "AMD's own FSR 3.1 upscaler and FSR 3 frame generation, from AMD's GitHub (73 MB). They work on any graphics card. Without it, FSR upscaling is still there: the game carries its own.",
                    "os": ["windows"],
                    "args": ["--fsr", "--accept-amd-license"],
                    "license": {"name": "AMD FidelityFX SDK license", "url": "https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/blob/v2.4.0/Kits/FidelityFX/docs/license.md"},
                },
                {
                    "id": "xess",
                    "label": "Intel XeSS",
                    "note": "XeSS upscaling, from Intel's GitHub (77 MB): best on Intel Arc, slower on other cards.",
                    "os": ["windows"],
                    "args": ["--xess", "--accept-intel-license"],
                    "license": {"name": "Intel Simplified Software License", "url": "https://github.com/intel/xess/blob/v3.0.2/LICENSE.txt"},
                },
            ],
        },
        "start": {"program": exe, "args": ["play", f"--out={{data}}/{name}"]},
        "saves": ["{data}/nand", "{data}/settings.toml"],
        "folders": {"game": [{"path": f"{{data}}/{name}/extracted"}], "logs": [{"path": "{data}/logs"}]},
        "actions": [{"id": "logs", "label": "Logs", "help": "The game's log from its last two starts, for a bug report.", "open": "logs"}],
        "system": {
            "windows": {"version": "10", "graphics": {"vulkan": "1.3"}},
            "linux": {"glibc": "2.35", "graphics": {"vulkan": "1.3"}},
        },
    }


def readme(gid):
    name, title, ids, known = PORTS[gid]
    known = f"\n\nKnown issues: {known}" if known else ""
    # (Mario Kart Wii came with a channel, and its titles' folder says so.)
    title_dir = f"{'00010004' if gid == 'mkwii' else '00010000'}/{ids[0][:4].encode().hex()}"
    return f"""# {name}

{BADGE}

<p align="center">
  <a href="{COFFEE}"><img src="https://img.shields.io/badge/Buy%20me%20a%20coffee-support%20more%20ports-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black" alt="Buy me a coffee"></a>
</p>

**This project is free and always will be.** Every port in this series, {title} included,
is built with many hours of AI-assisted reverse engineering, and that AI time is paid. If you
enjoy playing it, a coffee at **[buymeacoffee.com/mpolizel]({COFFEE})**
keeps the AI running so **more games can be ported to PC**. Any amount helps, and thank you!

**{title}** (Wii) recompiled to run natively on PC: Windows, and Linux (untested so far).

Nothing of the game comes with it. It is built on your PC from your own copy of the game
({', '.join(ids)}), with the Wii recomp engine in this
repository (see ENGINE.md): the game's program is turned into Rust and compiled, and plays on your graphics card
with Vulkan, at any resolution and aspect ratio, with the fps unlocked.

## Release candidate

This is still a **release candidate (RC)**, not a finished release: you may run into bugs, and your
reports are what gets them fixed. If anything goes wrong, please
[open an issue](https://github.com/{OWNER}/{name}/issues) and tell us:

- what happened and where in the game, with a screenshot (F12) if it can be seen;
- your graphics card, your system and the version you played;
- the log, `game.log`: the **Logs** button in RecompLauncher, or the `logs` folder beside the
  game's folder.{known}

## Playing

**With RecompLauncher** (the easy way): add {name} in [RecompLauncher](https://recomplauncher.com),
pick your copy of the game, and press Play. It builds the game the first time (about 15 minutes;
it installs Rust, and on Windows Microsoft's C++ build tools, if you allow it).

**By hand**: download the release for your system, and from a terminal in its folder:

```
{name} prepare --game=<your disc image or extracted folder> --out=<folder> --accept-rust-license --accept-microsoft-license
{name} play --out=<folder>
```

Your copy can be an RVZ or WIA image made with Dolphin, an ISO, WBFS or CISO image (these need the
Wii's common key: `--common-key=<file>`), or a folder Dolphin extracted it to.

On Windows, `prepare` also fetches the upscalers you ask for, from their makers, when you accept
their licences: `--dlss --accept-nvidia-license`, `--fsr --accept-amd-license`,
`--xess --accept-intel-license`. Turn one on in the settings (F2).

## Controls

Keyboard and mouse, any gamepad (as a Wii Remote and Nunchuk; one with motion sensors tilts and
points), or a real Wii Remote. F2 opens the settings, F3 the fps counter, F12 takes a screenshot.

## Your saves

They are in the `nand` folder, beside `settings.toml`. Before the game writes over a save, the save
as it was is copied into the `saves` folder there, in a folder named as the save: once each time you
play (and each hour of a long session), the newest ten. To go back to one, close the game, copy the
backup over the save of that name in `nand/title/{title_dir}/data`, and give it the save's name.

## Licence

GPL-3.0-or-later (see LICENSE). The engine is based on FaceShip (GPL-3) and parts of wiikit (MIT).
This project is not affiliated with Nintendo or the game's makers.

<p align="center">
  Enjoying {title} Recomp? <a href="{COFFEE}"><b>☕ Buy me a coffee</b></a> to help
  bring the next game to PC.
</p>
"""


def notes(gid):
    """What the draft release says, a line of text to a list entry."""
    name, title, ids, known = PORTS[gid]
    return [
        f"**{title}** (Wii) for PC. This is still a **release candidate (RC)**: you may run into bugs. Please report any problem in [Issues](https://github.com/{OWNER}/{name}/issues), with what happened, where in the game, your graphics card and the log (how to find it is in the README).",
        "",
        *(["New in this version:", "", *(f"- {line}" for line in NEWS[gid]), ""] if gid in NEWS else []),
        *([f"Known issues: {known}", ""] if known else []),
        f"Nothing of the game comes with it: it is built on your PC from your own copy ({', '.join(ids)}), about 15 minutes the first time. How to play it is in the README.",
        "",
        "- Windows 10 or newer, 64-bit, with a graphics card that has Vulkan 1.3.",
        "- The Linux AppImage has not been tested yet.",
        "- F2 opens the settings, the controls among them.",
    ]


def tracked():
    out = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, check=True).stdout
    return [p for p in out.decode().split("\0") if p]


def main():
    if len(sys.argv) != 3 or sys.argv[1] not in PORTS:
        sys.exit(f"usage: export.py <{'|'.join(PORTS)}> <folder>")
    gid, dest = sys.argv[1], pathlib.Path(sys.argv[2]).resolve()
    if dest == ROOT or ROOT in dest.parents:
        sys.exit("the folder has to be outside this checkout")
    name = PORTS[gid][0]
    files = [p for p in tracked() if not p.startswith(LEFT_OUT) or p.startswith(f"games/{gid}/")]
    written = {}
    for rel in files:
        src = ROOT / rel
        if src.is_file():
            written[rel] = src.read_bytes()
    written["README.md"] = readme(gid).encode()
    written["recomplauncher.json"] = (json.dumps(manifest(gid), indent=2, ensure_ascii=False) + "\n").encode()
    workflow = (ROOT / "tools/port/release.yml").read_text(encoding="utf-8").replace("@ID@", gid).replace("@NAME@", name)
    workflow = workflow.replace("@NOTES@", "\n".join(f"            {line}".rstrip() for line in notes(gid)).lstrip())
    written[".github/workflows/release.yml"] = workflow.encode()

    listing = dest / ".export-files"
    old = set(listing.read_text(encoding="utf-8").split("\n")) - {""} if listing.is_file() else set()
    for rel in sorted(old - set(written)):
        (dest / rel).unlink(missing_ok=True)
    changed = 0
    for rel, data in written.items():
        path = dest / rel
        if path.is_file() and path.read_bytes() == data:
            continue
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        changed += 1
    listing.write_text("\n".join(sorted(written)) + "\n", encoding="utf-8")
    print(f"{name}: {len(written)} files, {changed} written, {len(old - set(written))} removed, in {dest}")


if __name__ == "__main__":
    main()
