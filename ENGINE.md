# The engine: running any Wii game's recompiled code

Working name; the final one is still to be chosen. The goal: a new Wii (later GameCube) game
starts with Vulkan, upscalers, HDR, any aspect ratio and frames between the game's own, and only
what is particular to it is left to write.

## Where it comes from

This is a modified version of **FaceShip** (https://github.com/tangerineturtle1/Faceship),
taken at commit `d23a46cfbbb4d3ef914ea7a10db58640c68ae667` with its whole history, and changed
since 21 December 2026. FaceShip is GPL-3.0-or-later, and so is all of this. A program made with
it is given out with its source under the same licence, with the authors' notices kept.

| Part | From | Licence |
|---|---|---|
| Everything not named below | FaceShip and its contributors | GPL-3.0-or-later |
| `crates/host/src/port.rs`, `os.rs`, `games/template` | new here (the rest of `crates/host` is FaceShip's `game/app/src/main.rs`, `ctl.rs` and `remote.rs`, moved and made general) | GPL-3.0-or-later |
| `crates/input/src/wiimote/pair.rs` | ported from `runtime/wiipair.cpp` of SMG2WiiRecomp (https://github.com/mpolizel/SMG2WiiRecomp), Copyright (c) 2026 mpolizel | MIT |

Each part taken from another project later gets a row here in the same change. Planned: from
wiikit (https://github.com/vs-sr-dev/wiikit, MIT, Copyright (c) 2026 Samuele Voltan) the AX
sound, modules loaded at run time, and the GameCube's differences.

The crates keep FaceShip's `sb4-` names for now, so that its fixes can still be merged
(`git fetch faceship`). They are renamed once the engine has its name.

## How it is laid out

- `crates/`: the engine. `crates/host` runs a game: command line, window, sound, saves, console.
- `crates/host/src/port.rs`: the `Port` trait, all that the engine asks of a game. A game must give
  five things (title, code, two OS addresses, commit); the rest has defaults that do nothing.
- `game/`: Super Mario Galaxy 2, now a `Port` with its own hooks. It stays at this path because
  the launcher and `sb4 build` look for it there.
- `games/smg1/`: Super Mario Galaxy (RMGE01), the second game.
- `games/template/`: a game with nothing of its own. Copy it to `games/<name>`, then:

```
sb4 extract <disc image> --any-game --out <extracted folder>
sb4 recompile <extracted folder> --game games/<name>
cd games/<name> && cargo build --release && cd ../..
sb4 sdl --game games/<name>
```

The addresses a game's `game.cfg` and `src/main.rs` need are found by comparing its code with a
game whose addresses are known (Galaxy 2's are in `game/sb4.cfg` and `game/app/src`):

```
python tools/find-like.py <known main.dol> <its code/> <new main.dol> <its code/> <function>... =<data>...
```

For each function it lists the new game's most alike ones; for `=<address>` of data (one reached
from r2, r13 or `lis`), what the alike functions use in its place and how many of them agree.

`code/` and `target/` are git-ignored: the code made from a disc is never published.

## State

Stage 1, 21 December 2026, on an RTX 5070 with Windows 11 and the North American disc:

- Super Mario Galaxy 2 on the split engine against the unchanged FaceShip: 7 recorded frames of the
  title drawn 6 times each, all 42 pictures the same to the pixel. Live, both go from the title to the file select
  and the question about a new file. No level was played.
- The same disc through the template, with only the OS addresses: it boots, then stops where
  the game loads its HOME menu module. With that skipped it runs and draws; with the controllers'
  addresses too it can be played into its menus.

Stage 2, the same day: **Super Mario Galaxy** (RMGE01, revision 0; an NKit image is read as it
is). Its 41,587 functions translate with nothing unknown. With the addresses found by
`find-like.py` it starts at the first try, sound and pictures included, and goes through the strap
screen, the title, making a file, the story book and Peach's letter into play: Mario runs and
picks up star bits. Driven by scripted presses only, muted, for a few minutes; no level, no
galaxy, no real controller. What it needed from the engine:

- The **locked cache**: 16 KiB at 0xE000_0000 that the game makes of its data cache when a file
  starts, with the processor's DMA between it and RAM (SPRs 922/923). Galaxy 2 never used it.
- Its **controller library is older**: `KPADRead` with 132-byte records, and the connect callback
  set in WPAD's block, not KPAD's (`Callback::Wpad`).
- **One set of the processor's configuration registers** (HID0, HID1, HID2, HID4, WPAR) for all
  the game's threads, as on the console: each thread had its own, and the movies (THP, decoded
  with the locked cache) never started, as the thread decoding them saw the locked cache off.
  Played by hand after that: the prologue movie with Bowser plays.

Two development commands (`SB4_CTL`, `crates/host/src/ctl.rs`) found that: `state` prints every
thread and the interrupts while the game goes on, and `peek ADDRESS [WORDS]` reads its memory.
(Galaxy 1's spin is the game's own to give: Mario has none until a Luma gives it after the
prologue, `803f223c` with 1. A shake reaches the game before that, and is turned down.)

Stage 3, 22 December 2026: **Rayman Origins** (SOJE41, UbiArt engine), in `games/rayman`. Its
console libraries are Galaxy 2's versions, so `find-like.py` gave its addresses. It goes through
the strap screen, the Ubisoft logo movie (Bink, with sound) and reaches its title, *Press any
button*, and on through its file menu and opening movie into the first level, where the
Nunchuk's stick walks Rayman (seen in scripted runs; jumping and the sound in play not yet
checked). What it needed from the engine:

- **The GPU's FIFO breakpoint** (`GXEnableBreakPt`, `crates/hw/src/bus.rs`): UbiArt waits for it
  to know the GPU is done with a frame.
- **Depth clamped as the console does** (`clip_position` in `crates/render/shaders/uber.wgsl`): its
  2D is drawn with a viewport from -1 to 1 in depth, which the console clamps and Vulkan clipped,
  so the strap screen was black.
- **AX sound** (`crates/audio/src/ax.rs`, after Dolphin's AXWii): the DSP program most Wii games
  load.
- **Its remote announced before it reads one**: its controller manager (800eb3f8, every frame)
  reads a remote only once the connect callback has told it of one, which a Wii's system does
  when a remote comes. A hook there calls `sb4_host::pad::announce_if_present` first; the KPAD
  layout itself is Galaxy 2's (checked: channels of 1672 bytes, records of 0xF0).
- **System replies that take time** (`crates/hw/src/ipc.rs`, 0.1 ms): with instant replies a
  thread reading the disc never yielded, its scene loader finished before the main thread had
  noted it as started, and the game waited after the logos for ever.

- **The write-gather pipe's bursts** (`Graphics::gather`, `crates/hw/src/bus.rs`): while a display
  list is built the pipe reaches memory 32 bytes at a time, and the 32 empty bytes
  `GXEndDisplayList` ends a list with only flush its last burst; the rest stay in the pipe. Each
  byte went to memory, so up to 31 zeros landed after the list, on the vertices Rayman Origins
  keeps there: his shadow had two vertices at 0, a line from his feet off the screen, and the
  HUD's portrait of him was a smudge. Found with `SB4_SKIP_DRAWS=<first>-<last>`
  (`crates/gx/src/stream.rs`): the draws so numbered in every picture are not drawn, and the
  number of draws of each picture is printed.

The same day, two more, from the template with the addresses `find-like.py` gave:

- **New Super Mario Bros. Wii** (SMNE01, revision 2), in `games/nsmbw`. It reads the disc's
  burst cutting area and shows the disc error unless it is a pressed disc's (`crates/hw/src/ios/di.rs`
  now answers as one, as Dolphin does). Most of its code is in four modules (`files/rels`), which
  are not recompiled: the game says so (`Port::loads_modules`) and the interpreter runs them from
  memory, where the game loaded and relocated them. Its KPAD is between Galaxy 1's and 2's
  (channels of 1400 bytes, records of 0xB0). It is played with the remote and Nunchuk (the game
  takes them as well as the remote held sideways: the stick moves, A jumps). With scripted presses
  it makes its save, plays the opening, and on World 1's map goes into 1-1, where Mario runs,
  jumps, stomps a Goomba and takes coins; the run kept about 60 frames a second, the interpreted
  modules and all.
- **Bully: Scholarship Edition** (RB7E54), in `games/bully`: one executable of 6.4 MB, no modules.
  It goes through its warning screens into the Rockstar opening movie, with AX sound (some gaps of
  a few buffers were logged). Its controller library (found by `find-like.py` against Galaxy 1's:
  the same generation, `KPADRead` with eight records of 132 bytes to a channel) is wired: the
  game takes the Remote and Nunchuk, passes its *Communications with the Wii Remote interrupted*
  screen, and in the story Jimmy walks and runs at school (scripted runs, 23 December 2026).
- **Mario Kart Wii** (RMCE01), in `games/mkwii`: its game is one module of 4.9 MB
  (`files/rel/StaticR.rel`), run by the interpreter. It made its save and then said *Could not
  write to/read from Wii system memory*: `NWC24OpenLib` gave -20, as WiiConnect24's friend,
  download and mail lists were not there. A console's system menu makes them, and Dolphin copies
  them in; `nand::prepare` now makes empty ones (the same bytes as Dolphin's, for all but the
  settings and the download list, which are made with nothing in them). With them it reaches
  *Press the A Button* from an empty storage. A missing Mii database (`RFL_DB.dat`) is no
  trouble to it. `ReadDir` on a file now answers EINVAL, as IOS does. Its KPAD is Galaxy 1's
  generation (`KPADRead`, records of 132 bytes, channels of 1336), but it sets no connect
  callback (only its HOME Button menu does, while open): it asks `WPADProbe` and reads only a
  remote that answers. `Callback::None` says so, and the probe tells of the remote. Played as a
  Wii Remote with Nunchuk (A drives, the stick steers): from an empty storage, A presses make a
  license and start a 50cc Grand Prix on Luigi Circuit, and the kart drives and turns.
  It is also played as the wheel: `PadLibrary::wheel` says a game can be, and the setting
  `input.held_sideways` (*Hold the Wii Remote sideways (wheel)* on the Controls page, shown only
  for such a game) has `kpad::Synth::held_sideways` give a remote alone, held upright as a
  wheel: the stick turns it (50 degrees at the rim, a leant gamepad adds its roll), A is 2,
  B is 1, Z and C are the B trigger, the D-pad turns with the remote. The game takes it for
  the wheel (its menus show 1 and 2), and 2 drives and the stick steers both ways. The
  GameCube pad is not given yet.
- **Donkey Kong Country Returns** (SF8E01, revision 1), in `games/dkcr`: Retro Studios' engine,
  its game code in RSO modules run by the interpreter. Its OS, KPAD and WPAD are Galaxy 2's to the
  instruction. Its controller manager reads a remote only once told of one, which on a console
  KPAD's sampling callback does: `hle_pad_update` tells of it every frame. 804a8550 is `KPADRead`
  (it falls into `KPADReadEx`), hooked as that. Two engine fixes came from it. Its font is one C8
  texture whose layers of letters are picked by loading another palette into the same place
  within a frame, so a palette's colours are now in the texture's key (`TextureKey::tlut`, which
  also stops TMEM offsets past 0x10000 spoiling the palette's format). And it clears the colour
  alone before its scene (for its shadows' copies), drawn with a pipeline of fixed state, after
  which the front face was left Vulkan's default and every face was culled the wrong way: no
  sky, sea or island. The front face is now set again with the rest of the state. With A and B
  held it reaches its title, the file select, the opening and level 1-1. There DK waits in his hut
  for the remote and Nunchuk to be shaken. It reads its shakes from WPAD's raw reports
  (`KPADGetUnifiedWpadStatus`, 804aa030, answered with the raw acceleration of both), filters
  them and sorts each swing by its direction into motion "buttons" (8038a350, 803853c0, the
  masks at 805741e0); the door and the slap take a jerk up (bit 0x100). So a shake asked for by a
  key or a button (`kpad::Status::shaking`) jerks both up by 4 g and back to rest, 8 samples each,
  in the raw reports alone: KPAD's own record keeps the pose Galaxy's spin is tuned to. With it
  DK breaks out of his hut onto the beach and slaps the ground. Its crash now and then (a read at
  01eb0b88 from 80363b80, on the way into 1-1) came of disc reads answered at once: its music asks
  for the next piece from the callback of the last (8046b840) and keeps the request only after
  asking, so an answer before that frees one request twice (8046ba34) and its memory goes to two
  owners. Gone since reads take the console's time (`DISC_SPEED`); `SB4_DISC_SPEED=0` brings it
  back in one run of ten. `SB4_CRASH_MEMORY=<file>` keeps the console's memory at such a crash
  (Windows).
- **Disney Epic Mickey** (SEME4Q), in `games/epicmickey`: the same SDK as Donkey Kong Country
  Returns (December 2009), its addresses found against that game's. It marks the graphics
  breakpoint where its frame ended, a little behind the write pointer, and waits for it before
  the next frame: a console's GPU reads behind the CPU and gets there later. Here the GPU has
  read everything at once, so a mark up to 64 KB behind the write pointer counts as reached.
  It reads the remote with `KPADReadEx` (805f21d0), its `KPADRead` beside it. Every third frame
  it draws Mickey's silhouette in the top-left corner, copies it to a texture and then copies the
  picture to the display at a framebuffer the video interface is never pointed at, only to clear
  it: the console never shows that copy. A copy to the display is now shown only if the video
  interface has been pointed at its framebuffer (`CommandStream::shows_framebuffer`, from VI's
  TFBL). With A held where the game asks, it reaches its first level, the Mad Doctor's lab, at
  30 frames a second, as on the console, or at 60: its main loop waits for two retraces a
  frame and then spins until a frame's time, 1/30 s kept in its data, has gone by. game.cfg's
  `patch` recompiles the wait for one retrace and `poke` puts 1/60 s in the module's data once
  it is linked; the game times its play by that, so at 60 it runs at its own speed (getting to
  the lab takes twice the frames). Its game code is a module, recompiled with the rest (see
  Modules below).
- **Kirby's Return to Dreamland** (SUKE01), in `games/kirby`: its link map is on the disc
  (`files/iuk.MAP`), so every address is found by name. Its code checks itself against
  tampering, written by an obfuscator in about 5,300 places. Each check takes the address of words
  of data beside its code with a `bl` over them onto `mflr rN` (N from 14): not a call, and the
  data is no function (`Code::pc_load`). Some then hide a jump: an address worked out from those
  words, put in LR and taken with `blr`. The recompiler follows the straight code from the
  `mflr`, keeping what it can know of the registers, the stack frame and the code's words, and
  makes such a `blr` a jump within the function (`Code::worked_out_jump`, 1,155 in Kirby, none
  in the other games). Three `bl`s jump over longer junk to the middle of their function and are
  `patch`ed to `b`. The code it sums is the disc's, unchanged, so the sums agree. The movie scene
  also opens `/dev/sdio/slot1`, there on every console, and won't go on without it; it is
  answered now. With A, 2 and + it gets through the file select, the opening movie and onto
  level 1's map.

Galaxy 1 and 2 still reach their titles after these changes; the replay of Galaxy 2's title is
the same to the pixel.

**The window's mode changes at once on Windows** (framed, borderless, fullscreen), from the
settings menu: the window takes the new style and the swapchain is made again; the title bar is
put away while it covers a monitor (elsewhere it waits for the next start).

**HDR, its format and the colour depth change at once too**: the renderer is made again while
the game runs (`App::remake_renderer`, a few hundred milliseconds). The game's side is told
(`sb4_gx::frame::renderer_remade`) and sends every texture and run of geometry anew from its next
frame, forgetting its framebuffer copies; frames made for the old renderer are dropped. Not in a
headset. Anti-aliasing, the upscaler and frame generation are made again the same way.

**The aspect ratio**: a port that widens what it draws says so (`Port::widens`); one that does not
is shown at its own `native_aspect` with bars at the sides, never stretched, and the menu says so.

**The engine widens the others** where *Widen the picture* (`display.engine_widening`, the
Display page; off by default) is on: a game that draws at its own aspect ratio is drawn into the
wider picture, each draw over the whole framebuffer made narrower about the middle by as much as
the picture is wider (`widened` in uber.wgsl, `Blocks::wide`, `sb4_render::widen_from`). The
world in perspective so sees further to the sides and the interface keeps its shape in the
middle; a flat draw's corners at or past a side stay there, so a fade or a full-screen picture
covers the whole width and a bar from a side stays on it. Draws into a part of the framebuffer
(to be copied) are left alone, and so are VR's eyes. Peeks are read where the game's pixel is
drawn now. It follows a new ratio while the game runs. What the game itself leaves out past its
own sides (culling) stays out: NSMBW's title shows that at its far left. Seen at 21:9 in NSMBW
(title, file select, opening), Donkey Kong (title, beach, Kong's house), Mario Kart (menus),
Rayman (file select) and Epic Mickey (logos, the book).

**Galaxy 1 widens too** (`games/smg1/src/widescreen.rs`, ten hooks found by comparing with Galaxy 2):
its layout width is 832 at 16:9 (Galaxy 2's 812), its HUD narrowing 0.75 (608/812 there), and its
camera's aspect ratio a 16:9 written into the code (`80097288`), which culling asks too, so the
camera is given the picture's. Its nw4r panes have the fields from the alpha on 4 bytes earlier.
Not done yet: 16:9-framed models (Galaxy 2 widens its wipes, scenario sky, heat shimmer) and the
effects' and pointer's centre constants; none showed in the file select, the Gateway or its
cutscene at 21:9 and 32:9. A port that can follow a new ratio while it runs (`Port::reshapes`,
`Port::reshape`) has it change at once: Galaxy 2 sets its layout width and the floats its code
reads it by again, and the renderer draws that much wider (`App::reshape_picture`). Models widened
as they were set up (the prologue's sky, the wipes) keep their width until they are set up again.

**F12 saves a screenshot** (`crates/render/src/screenshot.rs`): the next game frame drawn, as
`shot` on the control channel writes it (no menu or overlay; HDR as a PQ PNG), in the player's
Pictures folder as Windows has it (OneDrive's, say), in a folder of the port's title. F2, F3, F4
and F12 cannot be bound to the game's buttons.

**Button prompts** are the engine's by default (`Port::dress`): the picture font and button
layouts are looked for where Galaxy 2 keeps them (per language) and where Galaxy 1 does
(`LayoutData/Font.arc`, the `*GuidanceReplace.arc` cards). Galaxy 1's font has no D-pad with one
arm lit (the whole D-pad stands in) and uses the glyphs Galaxy 2 leaves for the second player's
pictures for its own, so those are left alone there.

**The disc drive takes its time** (`crates/hw/src/ios/di.rs`, `DISC_SPEED`): a read's reply comes as
long after it as the console's drive would take, 6 MB a second of guest time. Bully's loader asked
for the principal's office scene's animations again and again when answered at once, and never
showed the scene; its sounds that were never heard came with it. `SB4_DISC_SPEED=<MB/s>` sets
another speed, 0 answers at once. `SB4_DISC_LOG=1` says every file read, and the game's threads
when the same place is read twice in a row.

**Z freeze** (GEN_MODE bit 19, `XF_FROZEN` in `crates/gx/src/stream.rs`): a draw with it takes its
depth from the plane of the last triangle drawn without it. Bully draws a mirror's reflection over
all of the picture, then a quad over all of it with its depth frozen to that of a speck far off, and
the room after it: without the freeze the quad was a wall a metre ahead, and the reflection filled
the screen. Only triangles of the frame's own vertices set the plane (not kept geometry).

**One frame recorded while playing**: with `SB4_RECORD=<folder>`, the `record` command of `SB4_CTL`
writes the next frame, which `--replay` draws again (`SB4_SKIP_DRAWS` leaves draws out of it, and
says which it left out).

## The test battery

`tools/battery.py` runs every game above, muted and in the background, three at a time, and
checks two things at a few points of each (title screens, menus, DK's level 1-1): that the game
still gets there (its pictures near that frame are compared with ones kept before, a few seconds
either way, as timing moves from run to run), and that those frames are still drawn the same to
the pixel (their commands were recorded and are played again). `record` keeps the references in
`battery/`, git-ignored, as they are the games' own pictures; `check` takes about three and a half
minutes for all eight and fails if any point does. A change to the engine is checked with it
before it is committed, and a game that gets further gets its points moved on with `record`.

## Opening warnings

game.cfg's `intro` lines are patches that start a game past its opening warnings (the remote
strap's reminder). They are recompiled in; where the player turns *Skip opening warnings*
(`play.skip_intro`, the Game page, shown only for a game with such lines) off, the functions
holding them run from memory through the interpreter instead, as the game's own code
(`sb4_interp::run_from_memory`, which finds them by the code table's ranges: a function's code
may lie away from its entry). It changes from the next start.

- Galaxy 1 and 2: LogoScene starts at its "wait for the system" state, past the three that show
  the strap screen, wait for A and fade it out (Galaxy 2's was a fixed hook before).
- NSMBW: dScBoot_c goes from FadeOutWait to WiiStrapFadeOut (no waiting) and from it to
  NandCommandEndWait, past the controller information ("hold the remote sideways").
- Mario Kart: the DOL's strap screen goes on as soon as StaticR is in.
- Rayman: every state of the strap screen is the end of its fade-out.
- Donkey Kong: the strap screen (an IOWin, 8030fd30) starts its 21-second count at 0, as it
  does for a second showing, so it goes as soon as it is ready.
- Bully: the strap screen's loop (80115f68) starts at its last state, so it is over at once.
- Epic Mickey: nothing to do: the disc's Config.ini has `WiiWristStrapShow=false`.
- Kirby: the strap screen's 19-second timer starts at 0, so it fades out as soon as it has
  faded in; "hold the Wii Remote sideways" after it stays.

## Controllers

Every game gets the same ones, from `crates/host/src/pad.rs` and `crates/input`, by giving the
addresses of its controller library (`PadLibrary`) and four hooks:

- **A real Wii Remote**, with its Nunchuk, pointer, motion, vibration and battery. Looked for from
  the start (macOS: once switched on). On Windows it is paired from the menu (Controls, *Pair a Wii
  Remote*, then its red SYNC button). A remote paired before is forgotten only when the player asks
  to pair it again.
- **The pointer of a real remote is its MotionPlus** (inside a Wii Remote Plus, or the add-on),
  never a sensor bar: a computer has none. It is started in the mode that passes a Nunchuk's
  reports through when one is plugged into it, and started again when one is plugged in or pulled
  out. It learns where it rests while it lies still, then points by how it turns
  (`crates/input/src/wiimote/gyro.rs`). The menu says whether it has one; the sensor bar's
  setting is kept in the file but no longer shown. Not tried yet with a real remote.
- **Gamepads with motion sensors** (PlayStation, Switch), on by default: turning points, a shake is
  the remote's shake, and leaning tilts the remote in what the game reads. A game that steers by
  tilting in its own way can take the last one over (`Port::pads_tilt`), as Galaxy 2 does. On
  Windows the sensors need `SDL3.dll` beside the program, which `sb4 sdl` puts there.
- **Any other gamepad, keyboard and mouse**, as in FaceShip.

Tried on 21 December 2026: the bare template with these hooks goes through Galaxy 2's title and
file select with scripted presses, and the menu's pairing search starts. Not tried by hand: a real Wii
Remote on this engine, a gamepad's sensors.

### Each game's profile

`crates/settings/src/profile.rs` says what the menus know of a game, found by the start of its disc
code: what each action does there, where a gamepad and the keyboard have it from the start, which
rows apply (second player, tilting, the hero's drop shadow), and how a shake is made. A game with none gets
`PLAIN`: the remote's button names, nothing of Galaxy's. So far: the Galaxies, Bully, New Super
Mario Bros. Wii and Kirby; the others have only their number of players and the Classic Controller.

- `players`: up to four, each with a gamepad or a real Wii Remote of their own and everything the first
  player has (Nunchuk, pointer, motion, rumble, speaker): `Host::seat` gives each the first free
  place, kept for 1.5 s when a pad goes. A game hears of each remote when it comes (`pad.rs`).
  Played: two and four in Mario Kart, New Super Mario Bros. Wii, Rayman, Kirby; two in Donkey Kong.
  `--hold2|3|4`, `--stick2|3|4`, and `player N press|stick` of `SB4_CTL`, play them in a script.
- `classic`: a gamepad can be a Classic Controller (`as_classic`), in Mario Kart and Rayman. KPAD's
  record has it in the Nunchuk's place (0x60). Mario Kart reads WPAD's raw one instead
  (`KPADGetUnifiedWpadStatus`, 8019808c; its library's is smaller, the format at 0x36) and asks
  for the data's format (801c0ab4).
- `sideways`: Kirby is played with the remote alone, held sideways, so the stick is its D-pad, turned
  (right is the remote's Down). Without it a gamepad's stick did nothing there.

- `Swing::Together` holds one pose with both hands (Galaxy's spin). `Swing::EachHand` throws the
  remote (`shake`) or the Nunchuk (`nunchuk_shake`) forward and back by itself: Bully averages the
  change of acceleration over 15 samples and wants more than 1.8 g (801f7f10), which a held pose
  never gives. Its punches are pad buttons 12 (remote, right) and 13 (Nunchuk, left).
- `Swing::UpAndDown` turns both hands up and down, the other way at each read: New Super Mario Bros.
  Wii counts four frames whose pull along y changed by 0.28 g (800b6250), so Galaxy's pose, which
  only goes sideways, was no shake there (no spin, no propeller) until 29 December 2026.
- `stick_tilts`: the right stick rolls the remote where a game points at nothing and tilts lifts
  (New Super Mario Bros. Wii), with or without a gamepad's sensors. `look X Y` does it in a script.
- PlayStation and Switch pads need `SDL3.dll` beside the game for their sensors: a port's `prepare`
  puts it there (`ports.rs`). Bully's and Super Mario Galaxy's v0.0.1rc did not.
- **Sound a game is a little late with** (`Dsp::wait_for_game`): AX mixes 3 ms at a time, and the
  game's thread can be busy for 1 to 2 ms with one graphics command (New Super Mario Bros. Wii
  changes a large texture every frame). A buffer not said in time was silence at once, 60 times a
  second; now it is waited for up to 12 ms, out of the 30 ms the output keeps, and caught up with.
- To write one: the game's own controls page is the best source (`SB4_CTL` with `press` and `shot`).
  `SPIN` and `NSPIN` shake the remote and the Nunchuk there. `SB4_MENU=controls:24` opens our menu on
  a row, to look at it in the background.
- Both hands' buttons within 7 samples of each other are one move of both (`kpad.rs`, `Hands`), held
  down and then up before each hand is thrown; a hand alone waits that long for the other. Bully
  throws whom it holds by where the Nunchuk was pushed (80021f6c: more than 1.8 g to a side, 2 g
  down or 1.5 g up, straight ahead does nothing), so its push ends up, or where the stick points.
  The take-down of both hands (kind 6) has not been seen in the game: it is learnt in a later class.
- Bully looks for gestures with an object for each hand (its pad + 0x1D8 the Nunchuk's, + 0x4884 the
  remote's; the kind asked for at +0x30). `hle_gesture_sample` has that hand's button do whichever
  is asked for, so classes and humiliations are played with two buttons.
- A game with button pictures of its own gives them to `PromptTextures::start_own` (`OwnPicture`);
  they are drawn with the engine's own art (`Art::engine`). Bully's are in TXD/HUDElems.txd, two
  CMPR pictures each, colour and shape (`games/bully/src/words.rs`). `ios::di::edit_reads` changes
  what is read of a file: its English lines about the remote and the Nunchuk name the buttons.
- Bully's camera takes a gamepad's right stick (`games/bully/src/main.rs`, `sb4_input::look_stick`):
  its three questions about the camera are hooked and answered with the stick in the pointer's
  place, on foot up and down too. `SB4_CTL`'s `look X Y` holds that stick.
- An area's music in Bully could miss the end of its own disc read, and the next change of area
  then never ended (the black screen before the principal's scene): `hle_voice_turn` tells it.
- Each press is a blow of its own (`Shaker::throw`), however fast; Galaxy's spin keeps its period.
- *Texture filtering: Linear* leaves alone what an indirect lookup places texel by texel
  (`data_units`): Bully's movies had lines all over them with it.
- What a game copies out of the picture into a texture lasts until memory is written over it, and
  goes from the old renderer to the new one when a setting (HDR, MSAA) makes it again
  (`take_copies`, `give_copies`): Bully paints Jimmy's jacket and hands once, and they went black.
- The SDK's first audio program (fa450138, 7699af32; Raving Rabbids) is `ax.rs`'s `Version::Old`,
  after Dolphin's: the voices' address is a command of its own, the output has no volume, and a
  voice can change once a millisecond. `--dump-audio FILE.wav` writes what a game plays, `--mute`
  or not. The settings block of the clock (`exi.rs`) says stereo: that game asks there.
- **Rayman Raving Rabbids** (RRBE41, `games/rabbids`), 26 December 2026: its disc has the program
  with all 24,389 names (`files/jaderevo_r.elf`). It starts at the first try; played by scripted
  presses, muted, through the films, the save, the arena and the first game, drawn with the pointer.
  Its controller library is KPAD's first (records of 136 bytes, `pad::STATUS_2006`). Its
  sound was measured in a file, not listened to. Not tried: a real controller, the games
  that shake both hands. The tutorial's film has a thin upright line at its middle.
- Settings are kept by game, in `sb4-recomp/<title>`.

## The options a game has

The menu shows only what does something in the game played: `Port::offers` says which of the game
language, text speed, music and effects volumes, Discord status and launcher music it has. By
default that is the language alone, which every game follows (the console's language, in
`SYSCONF`; each was seen in French or Spanish).

- **Music and effects volumes** (`sb4_host::sound`): the games on Nintendo's nw4r sound library
  hook `BasicSound::UpdateParam` and give an `Nw4r`: the vtable of its streams, the offsets of a
  sound's number and start volume, and the numbers of the sequences that are music (New Super
  Mario Bros. Wii, Mario Kart Wii, Kirby). The Galaxies' JAudio2 has `jaudio_mix`. Bully, Rayman
  Origins, Donkey Kong Country Returns and Epic Mickey have sound systems of their own: only the
  master volume there. A film's sound goes past the library, so neither volume reaches it.
- **Text speed** (`sb4_host::text`): both Galaxies, by the text former's one routine.
- A settings file from before version 6 goes back to 100% music in every game but Galaxy 2: it
  said 80% and nothing heeded it.

- **The remote's speaker** (`speaker_hooks!`): every game but Rabbids. The five library routines are the
  same in all of them (`tools/find-like.py` from Super Mario Galaxy). A packet's sound is taken as it was before the
  game encoded it, known by where its bytes were written; one that was not just encoded is
  decoded as the remote does. `--dump-audio x.wav` writes it to `x.speaker.wav`. Kirby sends only
  the sounds marked for it (its minigames'), and Rayman Origins sent none in its first level.
- **Save backups** (`crates/hw/src/saves.rs`): every file in the title's data folder but its
  picture and WiiConnect24's, each in `saves/<its name>/` beside the settings file, whether the
  game writes in it, moves another over it or deletes it. Galaxy 2 names its one save, as its
  launcher lists them.

## Upscalers and path tracing in the other games

Until 30 December 2026 a port was set up without the makers' upscalers. `prepare` now takes `--dlss`,
`--fsr` and `--xess`, each with its maker's licence accepted (`recomplauncher::accepted_kits`), and
fetches them beside the game's program (`hd/kits`); the manifest offers them as options.

Tried on an RTX 5070, on recorded frames of all eight games: DLSS, AMD's FSR, the engine's own FSR and
XeSS all draw the right picture. In play: DLSS in Donkey Kong and New Super Mario Bros. Wii; FSR frame
generation in Donkey Kong (60 to 120). DLSS frame generation was not seen: it needs Windows'
hardware-accelerated GPU scheduling, off on that computer.

Pixels of 6 bits with alpha (pixel format 1) turned into ones of 8 bits (0) without a clear: the low
6 bits of blue are the alpha then. Mario Kart makes its far blur's mask so, with an `or` of a blue
fog (`alpha_by_blue`, `RGBA6_BELOW`); taken as blue, a quarter of its sky was lighter.

Path tracing runs in Galaxy, Mario Kart, Epic Mickey, Donkey Kong, Kirby and Bully; it takes about 16
seconds to compile the first time, drawn as ever until then (so a replay needs `SB4_REPLAYS=1200`).
It stays off unless chosen. A game's profile tells it two things, without which it goes wrong:

- `hero`, how tall the hero is in the game's units: the tracer's distances are told in the Galaxies'
  (Mario is 150) and go by it. Kirby is 1.3, Donkey Kong 3.5 and Mickey 0.9, Bully's Jimmy 1.6: taken for 150, all the world was "near",
  Donkey Kong's sand had specks and no roof was found. To measure one: a hero's share of the picture's
  height, times 2 x depth / `1022` of the projection, both from `--trace-gx` (depth = `1025` / (z/w - `1024`),
  less its sign). `SB4_PT_HERO` tries another.
- `from_the_side`: levels cut open to be looked into (Kirby, Donkey Kong). The ground nearer the camera,
  lit from the front, left Kirby's caves in the dark (`CUT_OPEN` in pathtrace.wgsl).

A level with no light of the game's (its light is in its colours) keeps the game's own shadows.
Donkey Kong and Epic Mickey show two or three pictures for one recorded frame, of parts of it: `--trace-gx 2-6`.

### The interface over an upscaled picture, and between two frames

An upscaler that works over time smears what changes in place, so the interface is drawn over its picture
(`split_run`). It stayed in Mario Kart's scene, clock and all, for two reasons: its texts are held against
depth, but in a slice of the depth range in front of the world's (`Part::Front`, from the viewport's depths);
and its map is a copy of the framebuffer, painted once as the race begins (`Renderer::a_texture`).
`SB4_UI_SPLIT=log` tells every 30 frames what the draws are taken for, and which was the last of the picture's.

In a picture between two frames, a flat piece that stands where one of its kind stood has stayed there,
whatever it shows (`standing_pairs`). Paired by texture first, a clock's 0 slid to where the next 0 was.

A draw whose logic operation is `noop` still writes the constant alpha (`render_state`): Kirby marks what is in
a shadow's volume so. With the alpha kept, every shadow in the game was solid black (in its v0.0.1rc).

Found by looking at pictures one after another, not at one (a still says nothing of flicker), and mended:

- A game that reads its picture back half way (New Super Mario Bros. Wii, Donkey Kong, Mario Kart) hands it
  over in parts, cut elsewhere from picture to picture. The upscaler forgot its history at each. Now each
  part's motion is from the whole of the picture before (`joined`), and the motion vectors go on over them.
- A flat world held against depth is not the interface (`flat_world`).
- Textures painted in the framebuffer each time (Mario's hills take their light from them) get no jitter
  (`texture_draws`).
- Path traced, a framebuffer copy painted once is a texture, not a reflection (`painted_once`): Bully's
  jacket was a mirror.

- An interface drawn with the scene (Kirby, Mario) trembled with FSR and XeSS: standing still and opaque, it
  now keeps half its history (mode 3 of `motion_out`; with all of it, a digit that changed kept bits of the last).

- Coordinates are rounded with one allowance for all, a part of a pixel (`fixed_coord`): Epic Mickey's blur had thin
  upright lines at sizes that are not a whole number of times the console's (every upscaler's "quality").

Left: with XeSS that interface still trembles a little.
The shaders are compiled apart: `cargo run -p sb4-shaders` after changing one, or the change is not there.
A recorded frame does not hold textures painted before it (Bully's jacket is black in one): play up to it.

## What another game still lacks

1. **More kinds of controllers.** Missing: the Balance Board and GameCube pads (only Mario Kart of
   these games takes one; a gamepad as a Classic Controller does the same there).
2. **OS addresses** are found by comparing with a known game (`tools/find-like.py`); they could be
   found by signature without one.
3. **Modules** (REL, RSO) loaded at run time are run by the interpreter from memory when the
   game says it loads them (`Port::loads_modules`). A REL can be recompiled with the rest: a
   `module` line in game.cfg links it from the disc's own file (`crates/recomp/src/rel.rs`; the
   result is the same, byte for byte, as what the console's OS leaves in memory). Where it loads is
   found with `SB4_DUMP_MODULES=<folder>`, which writes each linked module's sections as the game runs (from the
   OS's list at 800030c8), and `text`/`data` lines in game.cfg take them into the recompile.
   Its functions start as run from memory, and each runs as recompiled from the first call at
   which its code in memory is the same as then (`linked_module_function` in the interpreter);
   an `icbi` over changed code sends it back. Disney Epic Mickey, New Super Mario Bros. Wii
   (its four modules) and Mario Kart Wii (StaticR) do so. Epic Mickey's cut the CPU it uses by
   a fifth; the other two gained little: what weighs in Mario Kart's race is a sound thread's mixing
   on the CPU (801b4d08 and 801b5194, called from StaticR's 8054ccd4: paired singles over 16-bit
   samples), in the DOL and recompiled either way. Those loads were made cheaper for every game (a table
   of the 64 scale factors, inline): the race's game thread went from 10.2 to 8.8 ms a frame. What is
   linked is the game's own code, kept in `games/*/modules` (git-ignored). RSO
   modules (Donkey Kong Country Returns) are not dumped yet.
4. **Sound.** The DSP programs of Nintendo's own games (`crates/audio/src/dac`) and the Wii's AX
   (`crates/audio/src/ax.rs`, its newer versions only; not the GameCube's AX, nor AX's compressor,
   initial time delay or the DSP ROM's polyphase rate converter, done as linear).
5. **The settings menu, its look and the launcher** are drawn from Galaxy 2's files
   (`crates/look`, `crates/render`: `room.rs`, `overlay/art.rs`, `prompts.rs`, `titlebar.rs`), and
   not in each game's own look.
6. **The renderer's guesses** (which draw is the sky, the shadow, the HUD) were made on Galaxy 2.

## Stages

1. Split the engine from Galaxy 2. Done, but for points 5 and 6.
2. A second, similar game to its title and into play (Super Mario Galaxy). Done to the first
   steps of play; to be played further.
3. A very different game (Rayman Origins): into its first level, with AX sound and its
   controllers. Next: play it through; modules recompiled (NSMBW).
4. One command that makes a project from a disc, and the guide to go with it.
5. Online: either the game's own mode (the console's network calls, `/dev/net/ip/top` and the
   services over it, with a server kept by fans), or local multiplayer with the controllers kept in step between PCs.
   Not studied yet.
