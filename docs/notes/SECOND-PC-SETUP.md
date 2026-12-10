# Setting up the second PC (Ryzen 7 7700, RX 6750 XT 12 GB, 32 GB DDR5)

The launcher's script recognises that PC by itself (a Radeon card and 24 GB of RAM or more) and uses
a profile made for it. Nothing about this PC (RTX 3070, 16 GB) carries over.

## 0. The quick way: four zips, each under 75 MB (they fit on Signal)

`VIctory-for-other-PC.zip` (74 MB) and `VIctory-pipelines-part1.zip`, `-part2.zip`, `-part3.zip` (66 MB
each: the game's shaders the pipeline preload needs, too big for one file). Unzip **all four** to
`D:\Games\LNX-victory-main\` (say yes to merging folders), then double-click
`D:\Games\LNX-victory-main\VIctoryData\cache\pipelines\join-known-shaders.cmd` once: it joins the three
parts into `known-shaders.bin`. Without the parts everything still runs, but the first session builds
pipelines while you play (freezes) instead of before. The main zip gives `D:\Games\LNX-victory-main\LNX-victory-main` (VIctory,
`LNX-VI.exe`, the built `victory.exe`), `D:\Games\LNX-victory-main\VIctoryData` (your keys and the
pipeline lists the preload needs), and the handover files for Claude (`CLAUDE-HANDOFF.md`,
`CLAUDE-PROMPT.txt`, this guide). The zip has no translated shaders, so the first start translates them
all: expect a long first launch (let it run, and let its preload finish). Then go on with step 2 below.
Afterwards, to measure what helps on that PC (about an hour, leave the PC alone):
`powershell -File scripts\tune-rig.ps1` in `D:\Games\LNX-victory-main\LNX-victory-main`.

## 1. What to copy (about 5 GB: a USB stick is enough)

That PC already has the game files, so **don't copy the game**. Copy only VIctory, ideally to the same
place (`D:\Games`) so no paths change:

| Copy | Size | Why |
|---|---|---|
| `D:\Games\LNX-victory-main\LNX-victory-main` | about 2.8 GB | VIctory, the launcher (`LNX-VI.exe`) and the built `target\release\victory.exe` |
| `D:\Games\LNX-victory-main\VIctoryData\cache\shaders` | about 2 GB | translated shaders: saves a long first start (they fit the same game version) |
| `D:\Games\LNX-victory-main\VIctoryData\bindings.ini` | tiny | your keyboard and mouse keys |
| `D:\Games\LNX-victory-main\VIctoryData\cache\pipelines`, **without its `adapters` folder** | about 250 MB | the game's pipelines and the list of the ~2,000 it draws with: the first start's preload builds exactly those for the AMD driver, so they are not built in play (each one built in play is a 0.5-5 s freeze) |
| `D:\Games\CLAUDE-HANDOFF.md`, `D:\Games\CLAUDE-PROMPT.txt`, this file | tiny | for Claude Code on that PC: open it in `D:\Games\LNX-victory-main\LNX-victory-main` and paste the prompt from `CLAUDE-PROMPT.txt` |

Leave out of `VIctoryData`: `cache\cpu-mirrors` (temporary files), `cache\pipelines\adapters` (360 MB
built by NVIDIA's driver: useless on AMD), and `logs`. Make the empty folder `VIctoryData\logs`.

No Rust or build tools are needed on that PC: `victory.exe` is already built.

**The old port on that PC: this one fully replaces it.** Claude on that PC removes the old port (its
folder and its data folder) after showing you what it will delete. **The game files are never touched**:
anything holding `game_scarlett_master.exe` stays. Both launchers share one settings file
(`%LOCALAPPDATA%\LNX-VI\launcher.cfg`): it is backed up first, then set up for the new port in step 3.

## 2. That PC's BIOS and Windows, once

- **EXPO** (DDR5's version of XMP) on, so the RAM runs at its rated 5600 MT/s (it reads 4800 without it). In the BIOS it may be
  called "EXPO", "DOCP" or "Memory profile". The CPU-bound part of this port depends on RAM speed.
- **Smart Access Memory / Resizable BAR** on (with "Above 4G Decoding"). Ryzen 7000 boards usually
  have it on already. Check in AMD Software: Performance > Tuning, or GPU-Z ("Resizable BAR: Enabled").
- **The newest AMD Adrenalin driver.**
- Windows 11, the High Performance or Balanced power plan, and the pagefile left on (system managed
  is fine with 32 GB).

## 3. First start

1. Run `D:\Games\LNX-victory-main\LNX-victory-main\LNX-VI.exe`.
2. In SETTINGS: game folder = wherever the game is on that PC (the folder with `game_scarlett_master.exe`).
   Remove any `VICTORY_HOME` line left by the old port and add the environment line
   `VICTORY_HOME=D:\Games\LNX-victory-main\VIctoryData`.
3. Launch arguments: clear the field, then put only `-SeriesS` to start with. Leave out everything from the old port and from the first PC
   (its DLSS, `VICTORY_PIPELINE_WORKERS=2`, ray-tracing switches: the profile sets these for that PC).
4. The first launch builds the pipelines for the AMD driver (its preload window counts them, about
   2,000). Let it finish, don't skip it: a pipeline not built here is built the first time it is drawn,
   and that is a freeze. It takes a while once.
   Later launches should take under a minute (40-55 s on the first PC).
5. When the game window opens, the launcher's console says
   `Radeon with 24 GB of RAM or more: the AMD profile`. If it doesn't, tell Claude.

## 4. Things to try afterwards, one at a time

- **Series X** instead of Series S (remove `-SeriesS`): sharper picture, more work for the card. The
  6750 XT is about as fast as the console's own GPU.
- **AMD's FSR upscaler**: AMD's files are already in the zip (`amd-sdk\FidelityFX\bin`, FidelityFX SDK v2.4.0, AMD-signed); add `-FgType fsr4` to the launch arguments. Experimental. Without it, the
  game's own built-in FSR upscaling is used, which already works.
- **FSR frame generation**: `-FgType fsr4 -FrameGen`. Smoother-looking motion, but more input lag; try
  it last.
- **Ray tracing**: add `VICTORY_BVH_BUILDER=1` to the launch arguments. Off by default: RDNA2 is slow at
  it and the title's ray tracing has not been tested on AMD with this fork.

## 5. If something goes wrong

This fork is built and tested on NVIDIA cards. On AMD it may crash where NVIDIA doesn't, often inside
the driver. If it does, bring the newest log from `D:\Games\LNX-victory-main\VIctoryData\logs` (the
newest `victory-nvidia-*.log`) back to this PC or a Claude session on that PC, and say what happened.
