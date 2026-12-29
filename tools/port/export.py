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

# id: (repository and program name, title, disc IDs, what is known to work)
PORTS = {
    "smg1": ("SMGWiiRecomp", "Super Mario Galaxy", ["RMGE01"], "Goes from the title screen and the file select through the prologue movie; the galaxies are still being tested."),
    "nsmbw": ("NSMBWWiiRecomp", "New Super Mario Bros. Wii", ["SMNE01"], "Plays from the title screen into World 1-1."),
    "mkwii": ("MKWWiiRecomp", "Mario Kart Wii", ["RMCE01"], "Reaches the menus and drives (2 drives, the stick steers); the GameCube controller is not done yet."),
    "rayman": ("ROWiiRecomp", "Rayman Origins", ["SOJE41"], "Goes from the title screen through the file menu and the opening movie into the first level."),
    "bully": ("BullyWiiRecomp", "Bully: Scholarship Edition", ["RB7E54"], "Plays through the opening, the tutorial and the first fight, with a gamepad's buttons laid out for it and shown in the game's English instructions; the rest is still being tested."),
    "dkcr": ("DKCRWiiRecomp", "Donkey Kong Country Returns", ["SF8E01"], "Plays from the title screen into World 1, with a crash now and then that is being looked into."),
    "epicmickey": ("DEMWiiRecomp", "Disney Epic Mickey", ["SEME4Q"], "Plays from the title screen into its first level, the Mad Doctor's lab."),
    "kirby": ("KRtDWiiRecomp", "Kirby's Return to Dreamland", ["SUKE01"], "Plays from the title screen into the first stage of Cookie Country."),
}

# Engine files that are another release's, not a game's.
LEFT_OUT = ("game/", "games/", ".github/", "recomplauncher.json", "README.md", "PLAN.md", "CONTRIBUTING.md")

BADGE = (
    '<a href="https://recomplauncher.com"><picture><source media="(prefers-color-scheme: dark)" '
    'srcset="https://recomplauncher.com/assets/press/launcher/badge-light.svg"><img alt="Get it on RecompLauncher" '
    'src="https://recomplauncher.com/assets/press/launcher/badge-dark.svg" height="48"></picture></a>'
)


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
    name, title, ids, state = PORTS[gid]
    return f"""# {name}

{BADGE}

**{title}** (Wii) recompiled to run natively on PC: Windows, and Linux (untested so far).

Nothing of the game comes with it. It is built on your PC from your own copy of the game
({', '.join(ids)}), with the Wii recomp engine in this
repository (see ENGINE.md): the game's program is turned into Rust and compiled, and plays on your graphics card
with Vulkan, at any resolution and aspect ratio, with the fps unlocked.

## State

{state} It is a work in progress: expect bugs.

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

## Controls

Keyboard and mouse, any gamepad (as a Wii Remote and Nunchuk; one with motion sensors tilts and
points), or a real Wii Remote. F2 opens the settings, F3 the fps counter, F12 takes a screenshot.

## Licence

GPL-3.0-or-later (see LICENSE). The engine is based on FaceShip (GPL-3) and parts of wiikit (MIT).
This project is not affiliated with Nintendo or the game's makers.
"""


def notes(gid):
    """What the draft release says, a line of text to a list entry."""
    name, title, ids, state = PORTS[gid]
    return [
        f"A test version of **{title}** (Wii) for PC. {state} Expect bugs.",
        "",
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
