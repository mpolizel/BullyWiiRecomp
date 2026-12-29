"""The test battery: every game the engine runs, checked against pictures recorded before.

Each game is run, muted and in the background, with its own route of buttons, and two things are
checked:

- **It still gets there.** At each of its points (numbers of frames shown) a picture was kept
  when the references were recorded. The new run's pictures near that frame are compared with it,
  and the closest must be close: a game that stops early, or draws a black or wrong screen, fails.
  Timing moves from run to run, so a few seconds either way are looked at.
- **It is still drawn the same.** At those points the frame's commands were recorded too (`.dff`,
  see crates/gx/src/record.rs). Played again they draw the same picture every time, so any
  change in the drawing shows, to the pixel.

The references are the game's own pictures, so they stay on this computer, in `battery/`
(git-ignored), never in the repository.

    python tools/battery.py survey <game> [frames]   pictures every 300 frames, to choose points
    python tools/battery.py record [game...]          record the references (all games if none)
    python tools/battery.py check [game...]           check against them; exit 1 if any fails

All eight games take about three and a half minutes, three at a time (--jobs).

It needs Pillow (pip install pillow) and the games built (cargo build --release in their folders).
"""

import argparse
import concurrent.futures
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageStat

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "battery"

# A game's points must be multiples of STEP: pictures are dumped every STEP frames.
STEP = 30
# How far either way from a point the new run's pictures are looked at (frames).
SLACK = 600
# The closest picture must differ from the reference by less than this (mean, 0-255, in grey).
NEAR = 8.0
# A replayed frame must differ from its reference by less than this (mean of the worst channel).
SAME = 0.5
# Replays draw each frame this many times; the last is the one kept (see `replay` in the host).
REPLAYS = 6

DK_ROUTE = "--hold A:12@f2700 --hold B:12@f2700 --press A@f3200 --press A@f3500 --press A@f3800 --press A@f4100 " + " ".join(f"--press SPIN@f{f}" for f in range(4900, 6200, 90))
KIRBY_ROUTE = (
    " ".join(f"--press A@f{f} --press 2@f{f + 100}" for f in range(1300, 3001, 250))
    + " --press PLUS@f3400 --press PLUS@f3500 --hold DOWN:80@f5000 --press RIGHT@f5150 --press RIGHT@f5250 --press 2@f5400 "
    + " ".join(f"--hold DOWN:100@f{f} --press 2@f{f + 30}" for f in range(6200, 8201, 120))
)

# New game, one player, through the story's start to World 1's map, and into 1-1.
NSMBW_ROUTE = "--press 2@f2700 --press 2@f3400 --press 2@f4300 --press 2@f4600 --press 2@f8000 --hold RIGHT:40@f9300 --hold A:6@f9700 --hold RIGHT:600@f10300"

# Past the title and the controls, a new game, the story's start skipped, into the first level.
RAYMAN_ROUTE = "--hold 2:6@f3300 --hold A:6@f4800 --hold A:6@f5200 --hold A:6@f5500 --hold PLUS:6@f6500 --hold A:6@f6800"

# Past the title, a new file on the first planet with Mario's icon, through the story's pages to
# the castle's grounds, and a walk up the path.
SMG1_ROUTE = (
    "--hold A:8@f3500 --hold B:8@f3500 --point -0.26,0.33@f5300 --hold A:6@f5400 --point 0.28,0.59@f6550 --hold A:6@f6600 "
    "--point -0.56,-0.41@f8250 --hold A:6@f8300 --point 0.28,0.59@f10550 --hold A:6@f10600 --point 0.5,0.77@f12990 --hold A:6@f13030 "
    + " ".join(f"--hold A:6@f{f}" for f in range(15900, 19600, 120))
    + " --stick 0,1@f20400 --stick 0,0@f21300"
)

# Past the title, a new license with a guest Mii, Grand Prix 50cc, Mario, the Mushroom Cup: Luigi
# Circuit, driven (A, with the Nunchuk) along its first straight.
MKWII_ROUTE = "--hold A:6@f1740 --hold A:6@f2180 --hold A:6@f3110 --hold A:6@f3460 --hold A:6@f3800 --hold A:6@f4610 --hold A:6@f5050 --hold A:6@f5400 --hold A:6@f5730 --hold A:6@f6080 --hold A:6@f6420 --hold A:6@f7240 --hold A:6@f7580 --hold A:6@f7920 --hold A:6@f8260 --hold A:6@f8600 --hold A:6@f9040 --hold A:1500@f10200"

# From the title into the story's start, and a walk across the school's yard.
BULLY_ROUTE = "--hold A:6@f4650 --hold A:6@f5250 --stick 0,1@f6200 --stick 0,0@f6800"

# From the title (A, then the pointer on Start Game), a new game in the second slot, through the
# opening's story into the Mad Doctor's castle, and a walk.
EPICMICKEY_ROUTE = (
    # (Its title comes up later or sooner from run to run: A is pressed again and again, the
    # pointer where Start Game is, and where a slot is on the next screen.)
    "--point 0.27,0.26@f3600 " + " ".join(f"--hold A:6@f{f}" for f in range(3900, 6601, 150))
    + " --stick 0,1@f17400 --stick 0,0@f17700"
)

# Past the title, a new file on the first planet with Mario's icon, into the story book.
SMG2_ROUTE = (
    "--hold A:8@f3980 --hold B:8@f3980 --point -0.47,0.19@f5400 --hold A:6@f5490 --point 0.28,0.59@f6690 --hold A:6@f6730 "
    "--point -0.56,-0.41@f9040 --hold A:6@f9080 --point 0.28,0.59@f9540 --hold A:6@f9580 --point 0.5,0.77@f11290 --hold A:6@f11330 "
    + " ".join(f"--hold A:6@f{f}" for f in range(11960, 16000, 120))
    # The story book is played: Mario walks it to the right, jumping.
    + " --stick 1,0@f13500 " + " ".join(f"--hold A:20@f{f}" for f in range(16200, 18000, 90))
    # The Luma's crystal is broken with a spin, then on to the right.
    + " " + " ".join(f"--press SPIN@f{f}" for f in range(18000, 26000, 150))
    + " " + " ".join(f"--hold A:20@f{f}" for f in range(18060, 26000, 150))
)

# name: (program, disc folder, route, points)
GAMES = {
    "smg2": ("game/target/release/sb4-game.exe", "extracted", SMG2_ROUTE, [900, 2700, 6000, 9600, 12600, 15000, 19800, 24000, 27000]),
    "smg1": ("games/smg1/target/release/smg1.exe", "extracted-RMGE01", SMG1_ROUTE, [600, 4200, 8400, 12000, 18600, 21300]),
    "rayman": ("games/rayman/target/release/rayman.exe", "extracted-SOJE41", RAYMAN_ROUTE, [1500, 3900, 5100, 7200, 8700]),
    "nsmbw": ("games/nsmbw/target/release/nsmbw.exe", "extracted-SMNE01", NSMBW_ROUTE, [600, 3600, 8700, 10200, 10500]),
    "mkwii": ("games/mkwii/target/release/mkwii.exe", "extracted-RMCE01", MKWII_ROUTE, [2400, 4800, 7200, 9000, 10200, 11400]),
    "bully": ("games/bully/target/release/bully.exe", "extracted-RB7E54", BULLY_ROUTE, [900, 2100, 4200, 5400, 6600, 9000]),
    "dkcr": ("games/dkcr/target/release/dkcr.exe", "extracted-SF8E01", DK_ROUTE, [600, 2400, 3000, 4800, 6600]),
    "epicmickey": ("games/epicmickey/target/release/epicmickey.exe", "extracted-SEME4Q", EPICMICKEY_ROUTE, [1200, 2400, 16200, 17700]),
    "kirby": ("games/kirby/target/release/kirby.exe", "extracted-SUKE01", KIRBY_ROUTE, [600, 1800, 3000, 5400, 7200]),
}


def run(game, out, *, until=None, dump_from=None, dump_every=None, dump_to=None, env=None, replay=None, timeout=300):
    """Runs a game into `out` (log.txt, frames/); returns its exit code."""
    exe, disc, route, _ = GAMES[game]
    if out.exists():
        shutil.rmtree(out)
    (out / "frames").mkdir(parents=True)
    (out / "settings.toml").write_text("")
    cmd = [str(ROOT / exe), "--settings", str(out / "settings.toml"), "--nand", str(out / "nand"),
           "--disc", str(ROOT / disc), "--mute", "--background", "--window", "1280x720", "--overlay", "off",
           "--dump-frames", str(out / "frames")]
    if replay:
        cmd += ["--replay", str(replay), "--dump-every", "1"]
    else:
        cmd += ["--dump-from", str(dump_from), "--dump-every", str(dump_every), "--dump-to", str(dump_to),
                "--until", str(until), "--timeout", str(timeout)] + route.split()
    with open(out / "log.txt", "w") as log:
        try:
            return subprocess.run(cmd, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT, env={**os.environ, **(env or {})},
                                  timeout=timeout + 30).returncode
        except subprocess.TimeoutExpired:
            return -1


def frame(folder, n):
    return folder / f"frame-{n:06d}.png"


def grey(path):
    return Image.open(path).convert("L").resize((320, 180))


def distance(a, b):
    return ImageStat.Stat(ImageChops.difference(a, b)).mean[0]


def points_of(game):
    points = GAMES[game][3]
    if not points:
        raise SystemExit(f"{game}: no points chosen yet (run `survey {game}` and add them to GAMES)")
    if any(p % STEP for p in points):
        raise SystemExit(f"{game}: points must be multiples of {STEP}")
    return sorted(points)


def survey(game, frames):
    out = DATA / game / "survey"
    t = time.time()
    code = run(game, out, until=frames, dump_from=300, dump_every=300, dump_to=frames, timeout=frames // 20 + 30)
    shots = sorted((out / "frames").glob("frame-*.png"))
    sheet = Image.new("RGB", (5 * 320, -(-len(shots) // 5) * 180))
    for i, shot in enumerate(shots):
        x, y = i % 5 * 320, i // 5 * 180
        sheet.paste(Image.open(shot).convert("RGB").resize((320, 180)), (x, y))
        ImageDraw.Draw(sheet).text((x + 4, y + 4), shot.stem[6:], fill=(255, 255, 0))
    sheet.save(DATA / game / "survey.png")
    print(f"{game}: exit {code}, {len(shots)} pictures in {time.time() - t:.0f} s -> {DATA / game / 'survey.png'}")


def replay(game, folder, out):
    """Plays the recorded frames again; returns {point: picture}."""
    run(game, out, replay=folder, timeout=120)
    recorded = sorted(folder.glob("*.dff"))
    return {int(f.stem): frame(out / "frames", REPLAYS * (i + 1)) for i, f in enumerate(recorded)}


def record(game):
    points = points_of(game)
    base = DATA / game
    rec, live, ref = base / "rec", base / "live", base / "ref"
    for d in (rec, live, ref):
        shutil.rmtree(d, ignore_errors=True)
    rec.mkdir(parents=True)
    tmp = base / "tmp"
    run(game, tmp, until=points[-1] + STEP, dump_from=points[0], dump_every=STEP, dump_to=points[-1],
        env={"SB4_RECORD": str(rec), "SB4_RECORD_FRAMES": ",".join(map(str, points))}, timeout=points[-1] // 20 + 60)
    live.mkdir()
    missing = []
    for p in points:
        if frame(tmp / "frames", p).exists():
            shutil.copy(frame(tmp / "frames", p), live / f"{p}.png")
        else:
            missing.append(p)
    ref.mkdir()
    for p, picture in replay(game, rec, base / "tmp-replay").items():
        if picture.exists():
            shutil.copy(picture, ref / f"{p}.png")
    shutil.rmtree(tmp, ignore_errors=True)
    shutil.rmtree(base / "tmp-replay", ignore_errors=True)
    recorded = len(list(rec.glob("*.dff")))
    return f"{game}: {len(points) - len(missing)}/{len(points)} pictures, {recorded} frames recorded" + (
        f"; never reached {missing}" if missing else "")


def check(game):
    points = points_of(game)
    base = DATA / game
    live, ref = base / "live", base / "ref"
    if not live.exists():
        return False, [f"{game}: no references (run `record {game}`)"]
    out = base / "last"
    t = time.time()
    first = max(STEP, points[0] - SLACK)
    code = run(game, out, until=points[-1] + SLACK, dump_from=first, dump_every=STEP // 2, dump_to=points[-1] + SLACK,
               timeout=(points[-1] + SLACK) // 15 + 60)
    lines, ok = [], True
    shots = {int(f.stem[6:]): f for f in (out / "frames").glob("frame-*.png")}
    for p in points:
        want = live / f"{p}.png"
        if not want.exists():
            lines.append(f"  reach  {p:6}: NOT CHECKED, no reference (run `record {game}`)")
            continue
        target = grey(want)
        near = [(distance(target, grey(f)), n) for n, f in shots.items() if abs(n - p) <= SLACK]
        if not near:
            ok = False
            lines.append(f"  reach  {p:6}: FAIL, no picture near it (the run stopped at {max(shots, default=0)})")
            continue
        d, n = min(near)
        good = d < NEAR
        ok &= good
        lines.append(f"  reach  {p:6}: {'ok  ' if good else 'FAIL'} closest at {n} ({d:.1f})")
    played = replay(game, base / "rec", base / "last-replay")
    for p, picture in sorted(played.items()):
        want = ref / f"{p}.png"
        if not want.exists():
            continue
        if not picture.exists():
            ok = False
            lines.append(f"  drawn  {p:6}: FAIL, not drawn")
            continue
        a, b = Image.open(want).convert("RGB"), Image.open(picture).convert("RGB")
        diff = ImageChops.difference(a, b)
        mean, worst = max(ImageStat.Stat(diff).mean), max(e[1] for e in diff.getextrema())
        good = mean < SAME
        ok &= good
        lines.append(f"  drawn  {p:6}: {'ok  ' if good else 'FAIL'} mean {mean:.3f}, worst pixel {worst}")
    unchecked = sum("NOT CHECKED" in line for line in lines)
    lines.insert(0, f"{game}: {'FAILED' if not ok else f'ok, but {unchecked} points not checked' if unchecked else 'ok'} (exit {code}, {time.time() - t:.0f} s)")
    if ok:
        # Hundreds of megabytes of pictures: kept only to look at what failed.
        shutil.rmtree(out, ignore_errors=True)
        shutil.rmtree(base / "last-replay", ignore_errors=True)
    else:
        lines.append(f"  its pictures: {out / 'frames'} and {base / 'last-replay' / 'frames'}")
    return ok, lines


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("command", choices=["survey", "record", "check"])
    ap.add_argument("games", nargs="*")
    ap.add_argument("--frames", type=int, default=3600, help="survey: how many frames")
    ap.add_argument("--jobs", type=int, default=3, help="games run at once (more makes each slower)")
    args = ap.parse_args()
    games = args.games or [g for g in GAMES if GAMES[g][3]]
    for g in games:
        if g not in GAMES:
            raise SystemExit(f"unknown game {g}; known: {', '.join(GAMES)}")
    if args.command == "survey":
        with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
            list(pool.map(lambda g: survey(g, args.frames), games))
        return 0
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        if args.command == "record":
            for line in pool.map(record, games):
                print(line)
            return 0
        failed = 0
        for ok, lines in pool.map(check, games):
            failed += not ok
            print("\n".join(lines))
    print(f"{len(games) - failed}/{len(games)} games ok")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
