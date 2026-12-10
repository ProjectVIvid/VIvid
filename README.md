# VIvid

Runs an Xbox Series title natively on Windows, from files you supply. It is a compatibility layer:
the console's shaders are translated to DXIL and its runtime is rebuilt on Direct3D 12.

**VIvid is a modified version of [LNX-victory](https://github.com/Linox-IDK/LNX-victory)** (GPL-3.0),
tuned for **AMD Radeon RX 6000 cards with 12 GB and 32 GB of RAM**: a console-style locked 30 fps
(`VICTORY_PACE=auto`), raw constant-buffer reads on AMD (`VICTORY_PORT_CBV`), classic PC-style keyboard
and mouse bindings with sections for menus, the map, the phone, vehicles, aircraft and more, key
prompts drawn from your bindings (mouse buttons as a mouse), and notes from the tuning in
[`docs/notes`](docs/notes). The launcher keeps its file name, `LNX-VI.exe`; the switches keep their `VICTORY_` names.
LNX-victory's own text follows, unchanged except where it names this fork.

**This repository contains no game files, code or art.** You need your own legally obtained copy.
Not affiliated with or endorsed by the title's publisher, Microsoft, NVIDIA or AMD. No online play.

Problems with VIvid itself: open an issue here with your specs and the COPY LOG report. The upstream
project, LNX-victory, has its own Discord for its own builds.

## Quick start

1. Download the newest zip from [Releases](https://github.com/ProjectVIvid/VIvid/releases) and unzip it
   anywhere (keep the folder as it is).
2. Open **`LNX-VI.exe`** and pick your game folder (the one with `game_scarlett_master.exe`). It asks once.
3. NVIDIA: press **GET DLSS FILES** once (NVIDIA's files, about 70 MB). Windows 10 only: also run
   `Get-D3D12.cmd` once.
4. Press **PLAY**. The profile is picked for your card: on an NVIDIA RTX 20 to 50 card ray tracing, DLSS
   mode and frame generation by its speed and memory; on an AMD Radeon with 24 GB of RAM or more the AMD
   profile (the title's own upscaler, a locked 30 that steps to an even 25.7 or 22.5 when a scene is heavy).
   Mouse and keyboard keys are in `bindings.ini` in your data folder, with sections for menus, the map,
   the phone, driving, bikes, boats, aircraft, helicopters, passenger seats and the weapon wheel.
5. The first start builds every shader and pipeline before the game opens (long, once).

| When | Do this |
| --- | --- |
| It crashed or looks wrong | **COPY LOG**: saves one report on your Desktop (your user name taken out). Attach it to an issue. |
| Freezes when you reach new places | Type `-WarmAll` in SETTINGS > Launch arguments, press PLAY once (about 20 min, it warms everything and exits), then remove it. |
| A new version is out | SETTINGS > the game > **UPDATE**: it downloads and restarts the launcher. |
| In game | **F1** opens the settings menu. |

## Requirements

| | Minimum | Recommended |
| --- | --- | --- |
| Windows | 10 22H2 (with `Get-D3D12.cmd`) or 11 | 11 |
| Graphics card | NVIDIA RTX 2060 6 GB | NVIDIA RTX 4070 / 5070 with 12 GB or more |
| CPU | 6 cores, 12 threads (Ryzen 5 3600, Core i5-10400) | 8 cores (Ryzen 7 7800X3D, Core i7-12700) |
| RAM | 16 GB | 32 GB |
| Storage | **SSD with at least 250 GB free** | **NVMe SSD with at least 250 GB free** |
| Other | recent NVIDIA driver, VC++ x64 runtime | the card in a full PCIe x16 slot, Resizable BAR on |

- **Storage:** the game is about 210 GB. The port's shader cache takes about 6 GB more, and NVIDIA's
  shader cache up to 16 GB. A hard drive is too slow: the game streams constantly.
- **RAM:** the game commits a lot of memory (27-32 GB in the 4K tests). Leave the Windows page file on
  automatic.
- **Frame generation** needs an RTX 40 or 50 and hardware-accelerated GPU scheduling on (Windows settings >
  Display > Graphics). RTX 20/30 can use AMD's FSR frame generation instead (F1 menu).
- **AMD and Intel cards:** AMD runs, but is not tuned or tested. Intel is not supported. GTX cards have no
  ray tracing cores and are not supported yet.

## Benchmarks

All measured on one PC unless named: **RTX 5060 Ti 8 GB (PCIe 4.0 x8), Ryzen 5 9600X, 32 GB RAM,
Windows 11**. Native ray tracing on the RT cores, new game.

### Recommended settings on 8 GB (2026-12-02)

| Console | DLSS | fps (frame gen off) | With frame gen 2x | Card memory |
| --- | --- | --- | --- | --- |
| Series S | Ultra Performance | 22-23 standing | 45-47 | 6.4 GB |
| Series S | Balanced | 22-23 | 45 | 6.2 GB |
| Series S | Quality | about 15: cleanest picture | 30 | 6.0 GB |
| Series X | Balanced | 15-16 | | 7.2 GB, over the 8 GB budget |
| Series X | Quality | 13: looks best | 27 | 7.9 GB, over the budget |

### Driving at night after `-WarmAll` (2026-12-01)

Series S, DLSS Performance, frame gen 2x, 19 minutes (side streets, a main road, a parking garage, on foot):

| | |
| --- | --- |
| fps | driving 14-21 (28-41 with frame gen), garage 14-17, phone open 26 (52) |
| Pipeline freezes | **0** in the whole run (before `-WarmAll`: 0.8-5 s freezes in new areas) |
| Frames over 100 ms | 10 in the 4 minutes around the drive, longest 233 ms |
| Stability | 20-minute sessions and a 25-minute walk without a crash |

### PortWatch test (2026-12-01)

[PortWatch](https://portwatch-vi.xyz)'s rules: **render 2560x1440, output 3840x2160** (Series X),
**DLSS Quality**, **no frame generation**, no driver upscaling. New game, the prologue.
**These settings need a 12 GB card or more.**

<details open>
<summary><b>RT ON</b> (native, RT cores): 7 fps, out of memory after 7 min</summary>
<br>
<table>
<tr><td>Frame rate</td><td><code>██░░░░░░░░░░░░░░░░░░</code></td><td><b>~7 fps</b> in the prologue (median frame 137 ms);
26 on the opening titles</td></tr>
<tr><td>Image</td><td><code>██████░░░░░░░░░░░░░░</code></td><td>sharp when loaded, but textures missing on
every scene change (20,000 uploads refused for want of room)</td></tr>
<tr><td>Memory use</td><td><code>████████████████████</code> ▲</td><td><b>12.5 GB</b> VRAM wanted against a budget of 6.6
(the rest spilled to PC memory), <b>32 GB</b> committed</td></tr>
<tr><td>Stutter</td><td><code>██░░░░░░░░░░░░░░░░░░</code></td><td>730 frames over 100 ms in 2 minutes</td></tr>
<tr><td>Stability</td><td><code>█░░░░░░░░░░░░░░░░░░░</code></td><td>stopped after 7 min: out of memory
(<code>0x8007000E</code>)</td></tr>
</table>
</details>

<details>
<summary><b>RT OFF</b>: 9-15 fps, stopped at a cutscene movie after 4 min</summary>
<br>
<table>
<tr><td>Frame rate</td><td><code>█████░░░░░░░░░░░░░░░</code></td><td><b>9-15 fps</b> in the prologue (median frame 72 ms)</td></tr>
<tr><td>Image</td><td><code>████████░░░░░░░░░░░░</code></td><td>close to RT on (the title's own shadow maps,
screen-space reflections and baked light), textures still missing (82,000 uploads refused)</td></tr>
<tr><td>Memory use</td><td><code>████████████████████</code> ▲</td><td><b>8.9 GB</b> VRAM wanted against a budget of 6.8,
<b>27 GB</b> committed: about 4 GB less than RT on</td></tr>
<tr><td>Stutter</td><td><code>████░░░░░░░░░░░░░░░░</code></td><td>349 frames over 100 ms in 2.5 minutes</td></tr>
<tr><td>Stability</td><td><code>█░░░░░░░░░░░░░░░░░░░</code></td><td>stopped after 4 min when a cutscene movie began:
an invalid command (<code>0x80070057</code>), not memory</td></tr>
</table>
</details>

Bars: fps out of 60, memory out of the 8 GB card (▲ = over it); image, stutter and stability are rough marks.

### Other cards (2026-11-28 to 11-30)

Measured by VIctory-NVIDIA's testers on the same base, before native ray tracing was merged; the
settings are theirs, so compare with care.

| Card | Settings | fps |
| --- | --- | --- |
| RTX 2060 6 GB | Series S | 10-13 |
| RTX 5060 Laptop 8 GB, 16 GB RAM | Series S, the prison's day room | 16 (median) |
| RTX 4070 Ti SUPER 16 GB | their defaults | 19 |
| RTX 5070 Ti 16 GB | the first cutscene, every pipeline warmed | 27 |

More cards wanted: post yours on the Discord with the COPY LOG report.

## Known issues

- **Speckled car paint at night** and **some billboards drawn black or grey**: not looked at yet.
- **Flicker in some cutscenes** with frame generation on: being checked. Turn frame gen off in F1 to compare.
- A **4K output needs 12 GB or more**: on 8 GB use Series S.
- The pause menu and map draw the full world with ray tracing behind them (slow).
- 25,984 of 25,985 shaders translate. The one left is only preloaded, never used in play
  ([why](docs/PLAN.md)).
- **White textures on 8 GB cards:** `VICTORY_LEVELS_ON_DEMAND=0` (the launcher sets it).

## Settings by hand

The launcher does this for you. By hand, the switches go **in `-More`**: `play-nvidia.ps1` clears every
`$env:VICTORY_...` left in the window, so setting them with `$env:` does nothing (ray tracing stays off and
the light looks flat). In one PowerShell window, in the unzipped folder:

```powershell
$rt = @{
    VICTORY_BVH_BUILDER = '1'; VICTORY_BVH_NATIVE = '1'; VICTORY_RT_NATIVE_TRACE = '3'; VICTORY_BVH_CONSOLE = '0'  # ray tracing on the RT cores
    VICTORY_FILL_TITLE = '1'; VICTORY_PLACED_READS = '1'; VICTORY_RELAXED_CAST = '0'; VICTORY_WATER_LIGHT = '1'    # look fixes
    VICTORY_ASK_FIRST = '1'; VICTORY_OFF_LINE = '1'; VICTORY_RESIDENT_AT_CREATE = '1'; VICTORY_LEVELS_ON_DEMAND = '0'  # 8 GB
    VICTORY_DLSS_PRESET = 'k'
}
.\scripts\play-nvidia.ps1 -Exe 'D:\your\game\game_scarlett_master.exe' -SeriesS -Dlss balanced -FrameGen -Preload -More $rt
```

- Leave `-FrameGen` out on RTX 20/30.
- The log's first line (`%LOCALAPPDATA%\victory\logs`) lists the switches the game got: `VICTORY_BVH_BUILDER=1`
  must be in it.
- `-WarmAll` instead of `-Preload`: builds every known pipeline (72,000, 21 min on a 9600X) and exits. Run it
  again after a new build or graphics driver.

<details>
<summary>Tried on 8 GB without gain (no need to try again)</summary>

`VICTORY_CARD_BUFFERS_MB=2048`, the same with `VICTORY_TEXTURE_ROOM_PERCENT=70`, `VICTORY_CARD_WINDOWS_MB=768`,
`VICTORY_RANGE_MEMO`, `VICTORY_REFRESH_FRONT`, `VICTORY_WIDE_THREADS=6`. The limit now is both sides at
once: the submitting thread is busy all frame (about 34 ms) and the card about 90 % (33-35 ms).
</details>

## LNX-VI launcher

In the release zip, source in [`launcher/`](launcher) (Rust, egui).

- Settings picked for every RTX 20, 30, 40 and 50 card (desktop and laptop). Only the RTX 5060 Ti is
  measured; the others are scaled from it until testers report.
- COPY LOG, UPDATE (a release downloads the newest zip; a git checkout pulls and rebuilds), `-WarmAll` and
  switches in Launch arguments, Verify integrity, update log.
- **No art is shipped.** The name, icon and background are read from your own game files at start
  (`MicrosoftGame.Config`, `xbs_logo_480.png`, `xbs_splash.png`); they never leave your PC.

## Building from source

Needs the Rust toolchain and Visual Studio's C++ build tools.

```powershell
cargo build --release -p victory      # the port: target\release\victory.exe
cd launcher; cargo build --release    # the launcher; copy it to the repository folder as LNX-VI.exe
```

`LNX-VI.exe` in the repository folder then works like the release one, and its UPDATE pulls and rebuilds.

## What is merged, and credits

A tree of other people's work with a little on top.

| From | What |
| --- | --- |
| **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak | the loader, runtime services, Direct3D 12 back end and shader recompiler |
| **[VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA)** by trustno1-coder (base) | the preload and its window, pipeline book, DLSS and frame generation through Streamline, FSR 3 frame generation, F1 menu |
| **[Yorivel's native DXR](https://github.com/Yorivel/VIctory-NVIDIA/tree/native-rt-wip)** | ray tracing on the RT cores: about twice the frame rate of the console walk |
| **fxceless** | the console's ray tracing on by default, water light, builder fixes |
| **[foxhound](https://github.com/readmet3xt-lab/foxhound)** by readmet3xt-lab (and avatarmanz, codec-d/cool_fox, DexNom, Belobug, Zettrox, VItoriaBr) | exact NVIDIA max/min/med3, faster lighting, particle emitters |
| **ReVIctory** | geometry shader translation |
| **LNX** ([LNX-victory](https://github.com/Linox-IDK/LNX-victory), the base of VIvid) | memory resident at creation (no 8 GB stalls), the preload finishing before the game, 8 GB texture settings, the LNX-VI launcher |

NVIDIA Streamline, DLSS and Reflex belong to NVIDIA and are loaded at run time from files you fetch. FSR
belongs to AMD. Much of this fork's code was written with [Claude Code](https://claude.com/claude-code).

| **VIvid (this fork)** | the AMD profile, the paced 30, keyboard and mouse sections and key prompts drawn from them, the notes in `docs/notes` |

Upstream LNX-victory lands new features in its [`one`](https://github.com/Linox-IDK/LNX-victory/tree/one)
branch first. VIvid takes what it wants from there by hand.

## License

GPL-3.0-or-later, as VIctory. See [LICENSE](LICENSE). The one file that is not covered is named in
[docs/asset-policy.md](docs/asset-policy.md).
