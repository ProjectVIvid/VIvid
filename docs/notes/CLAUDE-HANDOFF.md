# Handover for Claude: optimising LNX VIctory on the second PC

> **Newest state: see the last section, "Update 2026-12-06: read this first". It overrides anything older below.**


You are picking up work started on the owner's first PC. Read this whole file before doing anything,
then read `LNX-victory-main\LNX-victory-main\AGENTS.md` (the repository's own rules).

## The setup

- **What it is.** LNX VIctory runs an Xbox Series title's own x86-64 exe natively on Windows. It
  translates D3D12.X to the host's D3D12 and the console's shaders to DXIL. It is a Rust workspace.
- **Where things are:**
  - Repository: `D:\Games\LNX-victory-main\LNX-victory-main`. It is a local git repo with no remote;
    commit there.
  - Data: `D:\Games\LNX-victory-main\VIctoryData`, which is `VICTORY_HOME` (caches, logs).
  - Game: `D:\Games\game` on the first PC. On this PC the game files were already there before (ask
    the owner where; LNX-VI's SETTINGS shows the game folder). An older, unoptimised port is also on
    this PC. The owner wants it **fully replaced**: find its folder and data folder, show the owner what
    you would delete (with sizes), delete only after their OK, and never touch the game files (anything
    holding `game_scarlett_master.exe`). Back up `launcher.cfg` first and clear the old launch arguments.
  - Launches took 40-55 s on the first PC once pipelines were built.
- **Private port.** It is for the owner's PCs only, so tune for the hardware directly rather than
  generically.
- **How it starts.** The owner starts it with `LNX-VI.exe` (the launcher). The launcher runs
  `scripts\play-nvidia.ps1`, which builds the `VICTORY_*` switches and starts
  `target\release\victory.exe run <exe> --console series-s|series-x --execute`.
  - The launcher's own settings are in `%LOCALAPPDATA%\LNX-VI\launcher.cfg`. Its `launch_args`
    reach the script as `-More NAME=VALUE` pairs (plus flags such as `-SeriesS`), and these override
    the script.
  - **LNX-VI rewrites `launcher.cfg` from memory whenever it saves**, wiping external edits. Have the
    owner paste switches into its SETTINGS > Launch arguments field instead, or put per-PC defaults
    into `scripts\play-nvidia.ps1`.

## This PC: Ryzen 7 7700, RX 6750 XT 12 GB, 32 GB DDR5

- `scripts\play-nvidia.ps1` has an **AMD profile** for this PC: the block that begins
  `$radeon = ...` and applies when the card is a Radeon and RAM is at least 24 GB (commit
  `542abb6`). The console should print "Radeon with 24 GB of RAM or more: the AMD profile".
- **The profile is untested on this PC.** The fork itself is built and tested on NVIDIA only; on
  AMD it may crash inside the driver.
- What the profile sets:
  - **`victory play`'s maintained set** (`apps\victory\src\play.rs` `SETTINGS`): `CARD_ALL`,
    `UAV_FOLD`, `WAIT_SHARE`, `QUIET_WAITS`, `TABLE_SAME`, `TEXTURE_SOFT_MB=3000`,
    `LAZY_COMPARE_MB=64`, `LAZY_NARROW`, `CARD_CPU_FILE`. play.rs's bench measured it at 15.7 to
    17.4-18.4 fps.
  - **`POOL_SMALL=0`:** the 4 KiB placement came with device losses on an AMD card, and trees flashed
    with it.
  - **`TEXTURE_CATCHUP=1` and `TEXTURE_STAGE_MS=24`.**
  - **`AMBIENT_SPECULAR=0`:** the stand-in reflections gave garbage colours.
  - **`AMBIENT_AIR=1`.**
  - **`PAINTED_EVERY=1`:** fixes stale or flickering textures that the title repaints through another
    view.
  - **`PROCESS_MEMORY=0`:** the census cost 1-1.6 s of a core every 5 s.
  - **`PIPELINE_WORKERS=8`.**
  - **DLSS off:** it is NVIDIA-only. The title's own FidelityFX upscales instead.
  - **Ray tracing off.** Unset `VICTORY_BVH_BUILDER` means off.
- The owner may not yet have done these: EXPO (the RAM's rated speed), Smart Access Memory /
  Resizable BAR, and the latest Adrenalin driver. Check them early; see "Useful checks" below.

## What was learned on the first PC (Ryzen 5 3600, RTX 3070 8 GB, 16 GB)

It ended at a smooth 15-16 fps walking with very little stutter. Before the work it crashed and
stuttered at 12-17 fps.

- **The frame is bound by one CPU thread**, VIctory's submitting thread, not by the GPU. That thread
  spent about 57 ms a frame on:
  - refreshes of host copies of title memory (about 19 ms);
  - keeping copies on the card current (about 10 ms);
  - asking the write watch what changed (about 9 ms).
  The GPU was idle 30-40% of the frame. This is the cost of bridging the console's unified memory.
  `docs\unified-memory-audit.md` describes it in full.
- **Running out of RAM caused the worst dips.** 16 GB is below the title's own 13.5 GB plus VIctory's
  copies. With 32 GB this should not happen here. Verify it.
- **Running out of video memory caused stutter, slow loading and glitches.** Keep the card below
  about 85-90% of its DXGI budget.
  - Turning on `POOL_SMALL=0` plus `TEXTURE_CATCHUP=1` filled the 8 GB card (6,873 of 7,002 MB) and
    made everything worse.
  - With Resizable BAR, "windows" go into CPU-mapped VRAM (`VICTORY_WINDOWS_BAR_MB`). On the small
    card they took about 2 GB and starved textures.
  - The 12 GB card has more room, but check the "memory now" line.
- **A code bug fixed** (commit `01901ba`, `crates\victory-gpu\src\shadow.rs`
  `default_window_card_mb`). 8 GB cards report a budget under 8 GiB, so they got 0 MB of card for
  windows. The line is now 6.5 GiB. A 12 GB card was never affected.
- **A code fix for a crash** (commit `aefa4c0`, `host.rs` `reset_with_room`): a host command list
  Reset that hit E_OUTOFMEMORY now frees spare chunks and retries.

## Rules

- **Do not modify the game's files** (`D:\Games\game`).
- **Do not edit `crates\victory-shader`.** Its source fingerprint is the shader cache's key, so any
  change retranslates every shader. The same applies to switches the script lists as part of the
  translation key (`BVH_MISS`, `NAN_SCRUB`, `SAMPLED_MARKS`).
- **The driver's pipeline cache is keyed by `victory.exe`'s path.** A build in another target
  directory (for example `target\diag`), or a moved exe, starts cold, with more stutter on the first
  run.
- **Change one thing per test run.** Compare logs before and after, and tell the owner what each
  change was for. Several runs on the first PC were confounded by changing many things at once.
- **Ask before running BIOS-level or firmware changes.** The owner does those themselves.
- **Building:** `cargo build --release -p victory` takes about 6 minutes. A focused test is
  `cargo test -p victory-gpu --release --lib <name>`. Rust may need installing first (rustup,
  stable MSVC toolchain).

## Reading a run's log

Logs are `VIctoryData\logs\victory-nvidia-YYYYMMDD-HHMMSS.log`. The name keeps "nvidia" on AMD too.
Strip ANSI colours first (`sed 's/\x1b\[[0-9;]*m//g'`).

- **First line:** the console and every switch the run used. Check that the profile applied.
- **`victory_gpu::host: N fps, N ms/frame (N preparing: copies ..., textures ...; N on the GPU; N copying back ...), N draws/frame, dropped N ...`**
  is printed every 5 s.
- **`preparing per frame, the submitting thread: ...`** breaks down the CPU-bound thread.
- **`the card's clock per frame: nothing of ours queued N ms (the card about N% busy ...)`** says
  whether the GPU waits for the CPU.
- **`memory now: committed N MB, the card's own N MB in use of a budget of N MB, the PC's shared with the card N MB`**
  shows RAM and VRAM pressure.
- **`memory placement: ...`** shows where copies live, and why some are refused the card
  ("budget", "cap", "switch off").
- **`frame_times: ... median, p95, p99, longest`** shows stutter.
- **Warnings that point at picture problems:**
  - "a texture picked by index changed after its upload ..." means repainted textures;
  - "HERO LEAD" means a texture view in memory another texture was copied into;
  - "the card has no room for more; they wait" means VRAM is full.

## Useful checks on this PC

```powershell
Get-CimInstance Win32_PhysicalMemory | Select-Object ConfiguredClockSpeed   # EXPO: should be the kit's rated speed
Get-CimInstance Win32_VideoController | Select-Object Name, DriverVersion
```

Use GPU-Z for "Resizable BAR: Enabled". `nvidia-smi` does not exist on AMD.

## Suggested order of work

1. Confirm the first run starts. Read the log's first line and confirm the AMD profile applied, then
   check for crashes. If the driver crashes, look for AMD-specific switches in the repository and
   docs (`docs\findings.md` was measured on an RX 7900 XTX), and try turning the profile's riskier
   parts off one at a time.
2. Take the baseline: fps walking and in the first cutscene, the submitting thread's breakdown, GPU
   busy %, and memory now.
3. If the GPU is the limit (busy above 90%), try lighter settings: Series S, the title's upscaler
   quality.
4. If the CPU is the limit (as on the first PC), compare Series S with Series X. Then look at
   `docs\unified-memory-audit.md` sections 3.6 and 4 for the submitting thread's candidates. Each
   change goes behind a switch, is judged by the log, and is committed separately.
   Two switches worth one run each on this 8-core CPU: `VICTORY_MNK=1` (full keyboard/mouse with key
   prompts; worked great on the first PC) and `VICTORY_SUBMIT_CORE_ALONE=1 VICTORY_WAIT_SPIN=500`
   (a core kept for the submitting thread; neutral walking, cutscenes up to 25 fps on the first PC;
   `crates\victory-gpu\src\cores.rs` measured about +1 fps on an 8-core Ryzen).
   **FSR on this PC.** By default the title's own FidelityFX upscaling runs (DLSS is off on AMD). AMD's PC
   upscaler is an experimental option: AMD's FidelityFX SDK v2.4.0 DLLs are already in `amd-sdk\FidelityFX\bin` (loader, upscaler, frame
   generation; AMD-signed; `nvidia-sdk` was left out of the zip), so add `-FgType fsr4` to the launch arguments (and `-Dlss quality|balanced|
   performance` to pick its size). FSR 4 itself is RDNA 4 only; on the RX 6750 XT the SDK should fall back
   to FSR 3.1 (untested). `-FgType fsr4 -FrameGen` adds AMD frame generation (2X): it needs a steady base
   rate and adds latency, so try it only after the base fps is known. See `play-nvidia.ps1` around
   `$FgType -eq 'fsr4'` and `play.rs`'s `--fg-type fsr4`; measured once on an RX 9070 XT at about 22 fps.
5. Try ray tracing (`VICTORY_BVH_BUILDER=1`) only once everything else is stable.

## Update 2026-12-04 (late): what changed for this PC, and what to measure first

The owner's goal here: **a stable 30 fps, no stutter, no visible glitches.** The first PC (Ryzen 5 3600,
16 GB) can't show most CPU-side gains because it pages, so several changes are opt-in switches waiting
to be measured on this PC.

- **Pipelines (the main stutter risk on a new GPU).** `VIctoryData\cache\pipelines` should have come
  over **without** its `adapters` folder: `early-pipelines.txt` lists the ~2,000 pipelines the title
  draws with, and `known-pipelines.bin` / `known-shaders.bin` hold them. The launcher's `-Preload` then
  warms exactly those for the AMD driver (`apps\victory\src\warm.rs`; its done marks are per card).
  If the folder is missing, the first session builds pipelines while drawing (0.5-5 s freezes); a
  second launch's preload then catches up. Check the first log's preload lines ("N to make").
- **Profile additions** (`play-nvidia.ps1`, Radeon and 24 GB+): `VICTORY_SUBMIT_CORE_ALONE=1`,
  `VICTORY_WAIT_SPIN=500`, and `VICTORY_CARD_CPU_FILE=0` (copies' CPU sides in shared memory; on the
  16 GB PC two alternate rounds gave steady 15.8 / 15.2 fps against 13.8 / 14.4, submitting thread
  -2.2 ms, no new picture warnings, ~0.9 GB more RAM).
- **Measure the candidates unattended:** `powershell -File scripts\tune-rig.ps1` (about an hour; runs
  `scripts\bench-unattended.ps1` plain and with each candidate in alternating rounds, prints a table and
  a KEEP / worse / no clear difference line per switch, writes `VIctoryData\logs\tune-*.txt`).
  Candidates by default:
  - `VICTORY_WIDE_NESTED=1` (a pass inside a pass offers its pieces to idle threads; `shadow.rs`);
  - `VICTORY_WIDE_TEXTURE_READ=1` (big texture reads and hashes split over threads; `texture.rs`);
  - `VICTORY_CARD_CPU_FILE=1` (checks the profile's `=0` holds here);
  - `VICTORY_SUBMIT_CORE_ALONE=0` (checks the profile's choice).
  Put winners into `play-nvidia.ps1`'s Radeon block, one commit each, with the numbers in a comment.
- **Frame cap.** F1 > FRAME RATE CAP > 30 gives even pacing, but only once uncapped play is clearly
  above 30 (steady fps 34+): a frame that misses the 33.3 ms tick waits for the next one.
- **Not worth doing (measured):** a GPU pull of the title's constants ring at `0xb10000`
  (`docs\ring-pull.md`): about 1 ms of the submitting thread. Skip-style ceiling tests must check the
  title still renders the same work (indirect mesh groups, card ms), or they mislead.
- In-run A/B (`VICTORY_AB=<seconds>,<switch>...`) works only in diag/ab builds; those run with a cold
  driver pipeline cache (different exe path), so prefer `tune-rig.ps1` with the release build here.
- **The card is near its limit too, not only the CPU.** On the RTX 3070 (Series S, DLSS performance)
  the card meter (`victory_gpu::cardmeter` lines) puts the title's own lists at **32-34 ms a frame**,
  the card ~86% busy; our own copy/compare lists add only ~1.6 ms. The RX 6750 XT is in the same class,
  so 30 fps needs the title's GPU work at or under ~30 ms here. First thing to read on this PC: the
  `cardmeter` line and "the card about N% busy". If the card is above ~90%, the CPU work alone will not
  reach 30: stay on Series S, keep ray tracing off, and compare the title's own upscaling with
  `-FgType fsr4` (AMD's PC upscaler at `-Dlss performance`), one run each with `tune-rig.ps1 -Candidates`.
  The largest list kinds are compute (3.3 + 3.3 + 1.8 + 1.8 ms a frame): `cardmeter`'s "largest follow"
  lines name their pipelines.

### To test and optimise on this PC (checklist for Claude)

1. First launch: profile applied (log's first line), preload warmed ~2,000 pipelines, no crash.
2. Baseline from one normal play: steady fps, submitting thread ms, card busy %, card meter ms,
   memory now (RAM should not page with 32 GB; card below ~90% of its budget).
3. `scripts\tune-rig.ps1` (the four candidate switches above); keep only clear winners.
4. If GPU-bound: the upscaler comparison above.
5. If CPU-bound (submitting thread above ~30 ms): the opt-in switches above, then
   `docs\unified-memory-audit.md` section 4 and `docs\ring-pull.md` (what has been measured already).
6. Once uncapped steady fps is 34+: F1 frame rate cap 30 and check stutter per minute in the run report
   (`python scripts\run-report.py <log>`).
7. Glitches: the run report's "Signs of visible problems" list; F8 in play marks a glitch in the log.
- **Measured on the first PC, 2026-12-05 (don't repeat):** `VICTORY_SUBMIT_CORE_CLEAR=1` (keeps the title's
  pinned threads off the submitting thread's kept core) gave no gain there (15.3 / 15.6 against 16.2 /
  15.7 steady fps). On this PC's 16 logical processors the kept core (14-15) is outside the title's
  masks anyway, so it does nothing here. Optional extra `tune-rig.ps1` candidates if time allows:
  `VICTORY_WIDE_THREADS=8` (default here is 6) and `VICTORY_TEXTURE_STAGE_MS=48` (more texture uploads a
  frame: fewer blurry textures, maybe a little lower fps).

## Update 2026-12-05: faster loading (already in this build, nothing to switch on)

- **Preload skipped when nothing changed.** `victory preload` (run by the launcher before every start)
  took ~35 s even with nothing to do. It now writes `preload-stamp.txt` beside the pipeline lists after
  a whole preload and skips the next one when the stamp matches. On the first PC: game window in ~6 s
  instead of ~42 s, and no pipelines built during play in the skipped runs. The stamp covers victory.exe,
  every `VICTORY_*` switch (so **changing a switch makes the next start do one whole preload**, expected),
  the game files, the translated shaders, the card and its driver, and the pipeline lists and library.
  `VICTORY_PRELOAD_ALWAYS=1` forces a whole preload every time. If anything looks wrong after a driver
  update or a copy of the cache, delete `cache\pipelines\preload-stamp.txt`.
- **Buffers made ahead during the logos** (`VICTORY_BUFFERS_AHEAD`). The save's first scene frame makes
  ~3,400 buffer copies; the first PC (16 GB) made only 512 ahead by default and the save load took 18-19 s
  from the player screen to the scene. With 3,584 it is 14-14.5 s. **This PC (32 GB) gets 4,096 by
  default already**, so no change is needed. To check: the log's `victory_gpu::ahead` line, and
  the load-screen-to-scene gap (the first frame line with 1,000+ draws after the player screen).
- What's left in that frame is ~1,800 pipelines bound for the first time (~3 s on the first PC). They
  come from the library, and with 16 threads here they should load faster. If loading is still slow,
  compare `VICTORY_PIPELINE_WORKERS` (the launcher's launch arguments may set 2; the default is 3/4 of the
  processors) with `tune-rig.ps1 -Seconds 60 -Candidates 'VICTORY_PIPELINE_WORKERS=12'`, and read the
  load gap rather than fps.

## Update 2026-12-05 (afternoon): the unified-memory lever to test here, Resizable BAR

With a resizable BAR (AMD: Smart Access Memory) the CPU writes straight into the card's memory, so memory the
title only writes needs no second copy, no compare and no send: the closest a PC gets to the console's shared
memory. The code exists; it was never measured until now. **First ask the owner to turn on Smart Access
Memory / Resizable BAR (and Above 4G Decoding) in the BIOS** (the owner does BIOS changes). Check: the log
line "memory separation: CPU-mapped VRAM in use" appears when a switch below is on, and nothing says the
card memory can't be mapped.

Measured on the first PC (3600 / RTX 3070 with ReBAR / 16 GB, pages; 3-min benches, alternate rounds):

| | steady fps | median fps | submitting thread | "wrong texture" warnings |
|---|---|---|---|---|
| plain | 15.1 / 14.9 | 13.3 / 12.0 | 50.8 / 57.0 ms | 1 / 3 |
| `VICTORY_WC_BAR=1` | 15.7 / 16.6 | 11.2 / 12.6 | 53.1 / 48.4 ms | 6 / 6 |
| `VICTORY_SEND_BAR=1` | 17.3 / 15.4 | 13.3 / 10.7 | 58.7 / 65.1 ms | 8 / 2 |

`WC_BAR` won steady fps both rounds (+8 %) but not median; `SEND_BAR` was inconsistent and slowed the
submitting thread (dropped). On a 16 GB PC windows already go to the BAR (`VICTORY_WINDOWS_BAR_MB`, the
profile's 1024); **on this 32 GB PC they do not** (`residency::shared_is_small` is false), so test both:

    powershell -File scripts\tune-rig.ps1 -Candidates 'VICTORY_WC_BAR=1','VICTORY_WINDOWS_BAR_MB=2048','VICTORY_WC_BAR=1,VICTORY_WINDOWS_BAR_MB=2048'

Keep a winner only if steady AND median fps improve in every round, and the run report's "wrong texture" /
"repainted" counts don't rise; then the owner plays 10 minutes looking for flicker or wrong textures (F8).
Watch "Video memory peak / budget": these use card memory that textures also want (12 GB here is room).

## Update 2026-12-05 (later): copy-back by memory class is now ON in the profile (all PCs)

`play-nvidia.ps1` now sets `VICTORY_UNIFIED_BACK=wc;coherent;cpu-only;unknown`, `VICTORY_WC_PIECES=2`,
`VICTORY_WC_NO_BACK_PC=1`, `VICTORY_WC_NO_BACK_MIN_BYTES=1024` (docs\unified-memory-classes.md): shader
writes are not copied back to title memory for GPU-read-only and non-coherent memory, nor for small
write-combined copies. On the first PC it won every measure in both rounds: steady 18.5 / 16.6 fps against
15.5 / 15.0, median +12 %, submitting thread -6 ms, stutters -16 %, no new warnings. **It has never run on
an AMD card.** First thing on this PC: check the log says
`VICTORY_UNIFIED_BACK: shader writes copied back only in these memory classes`, then have the owner watch the
opening cutscene and a few minutes of play for faces pulled out of shape, overexposed or very dark scenes,
characters' skin missing. If anything is wrong: launch argument `VICTORY_UNIFIED_BACK=all` turns it off;
compare one run each way with `tune-rig.ps1 -Candidates 'VICTORY_UNIFIED_BACK=all'`.

See also `PORT-ANALYSIS-2026-12-05.md` (beside this file): how the port works, where the time goes, how other ports compare, and why ~25-30 fps is the current ceiling for every port.

**Resolution on this PC (owner, 2026-12-05): the monitors are 1080p.** Series S outputs 1920x1080 (right for
them). On the first PC the scene renders at 960x540 (DLSS Performance). Here, without DLSS, the title's own
FidelityFX upscaler picks its Series S render size: read it from the log line
`FidelityFX: the title's first upscale dispatch ... render=[W, H]`. If the card is the limit, compare with
`-FgType fsr4 -Dlss performance` (AMD's PC upscaler from 960x540; FSR 3.1 on RDNA 2) in `tune-rig.ps1` or two
plays, card meter ms and how it looks.

## Update 2026-12-06: read this first (supersedes the memory-class section above)

The owner's goal for this PC: **smooth 25-30 fps, no stutters, no graphical glitches**. Smoothness and a clean
picture matter more than peak fps; never keep a switch that adds a glitch.

- **Memory-class copy-back is OFF again** (commit ba145fd). With it, a cutscene character's hair strands were
  stretched through her face on the first PC. Do not turn it back on unless the owner asks; to test it:
  launch argument `VICTORY_UNIFIED_BACK=wc;coherent;cpu-only;unknown,VICTORY_WC_PIECES=2,VICTORY_WC_NO_BACK_PC=1,VICTORY_WC_NO_BACK_MIN_BYTES=1024`.
- **Present pacing is ON** (commit 72e125e, ported from the Darner fork): an early frame is held to the recent
  frames' mean gap, so frame times are even. First PC: p95 frame time 80 -> 58 ms, p99 100 -> 73 ms, frames over
  100 ms 1.9% -> 0.5%, median unchanged. It does nothing while frame generation is on, so judge smoothness with
  FG off. `VICTORY_PRESENT_PACE=0` turns it off. For a locked 30 on a 60 Hz screen, `VICTORY_PACE=2` also exists.
- **Audio:** the owner hears a little sound in the intro as muffled. The untouched 12-03 baseline build is muffled
  too on the first PC, so neither the audio worker change (82497b9) nor anything else in this tree caused it.
  First PC suspects: its audio setup (VB-Audio Cable), a Gaming Services update of 12-04. Commit 9dfdafc replaces
  the linear sample-rate conversion with a 4-point cubic (fewer dulled highs; no fps cost, 19.7 steady on the
  bench); not yet listened to. `VICTORY_APU_LINEAR=1` brings back the old one. **Ask the owner how the intro
  sounds here** - if crisp on this PC, the first PC's setup was the cause.
- Possible future port from Darner, not done: `heap_twin` (graphics heap as write-watched private memory with a
  ReBAR GPU_UPLOAD twin; its author measured 71 -> 59 ms frames on an RTX 5080). Needs Smart Access Memory on, and
  ~20 call sites (xmem private heap hooks, watch::writes_after, inplace placement). Only if the basics are smooth.
