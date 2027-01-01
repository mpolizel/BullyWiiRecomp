# BullyWiiRecomp

<a href="https://recomplauncher.com"><picture><source media="(prefers-color-scheme: dark)" srcset="https://recomplauncher.com/assets/press/launcher/badge-light.svg"><img alt="Get it on RecompLauncher" src="https://recomplauncher.com/assets/press/launcher/badge-dark.svg" height="48"></picture></a>

<p align="center">
  <a href="https://buymeacoffee.com/mpolizel"><img src="https://img.shields.io/badge/Buy%20me%20a%20coffee-support%20more%20ports-FFDD00?style=for-the-badge&logo=buymeacoffee&logoColor=black" alt="Buy me a coffee"></a>
</p>

**This project is free and always will be.** Every port in this series, Bully: Scholarship Edition included,
is built with many hours of AI-assisted reverse engineering, and that AI time is paid. If you
enjoy playing it, a coffee at **[buymeacoffee.com/mpolizel](https://buymeacoffee.com/mpolizel)**
keeps the AI running so **more games can be ported to PC**. Any amount helps, and thank you!

**Bully: Scholarship Edition** (Wii) recompiled to run natively on PC: Windows, and Linux (untested so far).

Nothing of the game comes with it. It is built on your PC from your own copy of the game
(RB7E54), with the Wii recomp engine in this
repository (see ENGINE.md): the game's program is turned into Rust and compiled, and plays on your graphics card
with Vulkan, at any resolution and aspect ratio, with the fps unlocked.

## Release candidate

This is still a **release candidate (RC)**, not a finished release: you may run into bugs, and your
reports are what gets them fixed. If anything goes wrong, please
[open an issue](https://github.com/mpolizel/BullyWiiRecomp/issues) and tell us:

- what happened and where in the game, with a screenshot (F12) if it can be seen;
- your graphics card, your system and the version you played;
- the log, `game.log`: the **Logs** button in RecompLauncher, or the `logs` folder beside the
  game's folder.

## Playing

**With RecompLauncher** (the easy way): add BullyWiiRecomp in [RecompLauncher](https://recomplauncher.com),
pick your copy of the game, and press Play. It builds the game the first time (about 15 minutes;
it installs Rust, and on Windows Microsoft's C++ build tools, if you allow it).

**By hand**: download the release for your system, and from a terminal in its folder:

```
BullyWiiRecomp prepare --game=<your disc image or extracted folder> --out=<folder> --accept-rust-license --accept-microsoft-license
BullyWiiRecomp play --out=<folder>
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
backup over the save of that name in `nand/title/00010000/52423745/data`, and give it the save's name.

## Licence

GPL-3.0-or-later (see LICENSE). The engine is based on FaceShip (GPL-3) and parts of wiikit (MIT).
This project is not affiliated with Nintendo or the game's makers.

<p align="center">
  Enjoying Bully: Scholarship Edition Recomp? <a href="https://buymeacoffee.com/mpolizel"><b>☕ Buy me a coffee</b></a> to help
  bring the next game to PC.
</p>
