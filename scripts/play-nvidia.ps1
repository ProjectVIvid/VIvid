# Starts your own copy of the title on VIctory-NVIDIA with the settings tested on an RTX 4070 SUPER (Series X profile,
# 2560x1440 output, DLSS Quality when NVIDIA Streamline is set up).
#
#   .\scripts\play-nvidia.ps1 -Exe 'D:\MyDump\game_scarlett_master.exe'
#   .\scripts\play-nvidia.ps1 -Exe ... -Dlss off            the title's own upscaling, no DLSS
#   .\scripts\play-nvidia.ps1 -Exe ... -Dlss balanced -FrameGen
#   .\scripts\play-nvidia.ps1 -Exe ... -SeriesS             Series S profile (1280x720 inside, faster, softer)
#   .\scripts\play-nvidia.ps1 -Exe ... -Build diag          diagnostics build (slower; captures, timelines)
#   .\scripts\play-nvidia.ps1 -Exe ... -FrameGen -ForceMfg   3x DLSS frame generation on an RTX 40 through MFG Unlocker (a mod)
#   .\scripts\play-nvidia.ps1 -Exe ... -FgType fsr4 -FrameGen   AMD FSR 4 upscaling (quality) and FSR 4 frame generation (experimental)
#   .\scripts\play-nvidia.ps1 -Exe ... -WarmUsed            warm pipelines seen in earlier runs, then exit
#   .\scripts\play-nvidia.ps1 -Exe ... -WarmAll             the full preload with EVERY known pipeline (~83,000; an hour
#                                                             or two, the driver's shader cache grows by GBs), then exit:
#                                                             fewer freezes when a new place needs a pipeline in play
#   .\scripts\play-nvidia.ps1 -Exe ... -More @{VICTORY_AMBIENT_SPECULAR='0'}   add or override switches
#   .\scripts\play-nvidia.ps1 -Exe ... -Preload             every shader and pipeline made first, with a progress
#                                                             window over the title's splash screen (-Splash <file or
#                                                             URL> for another picture, -NoPreloadWindow for none)
#   .\scripts\play-nvidia.ps1 -Exe ... -Dlss off -NoMenu    as asked here, whatever the F1 menu saved (measuring runs)
#   .\scripts\play-nvidia.ps1 -Exe ... -More VICTORY_AMBIENT_SPECULAR=0     the same where a hashtable
#       cannot be written (Steam's launch options); several pairs, comma-separated, in one -More
#
# In the game, F1 opens a settings menu (arrow keys pick and change, Enter does it). What it saves goes to
# victory-settings.txt under VICTORY_HOME, or in the repository folder by default. The script reads it at each start.
#
# Build first (README). Run from a normal window, not as administrator. Each run writes a log to
# the logs folder under VICTORY_HOME (default %LOCALAPPDATA%\victory).
# Every VICTORY_... switch is described in a comment where the code reads it.
param(
    [Parameter(Mandatory)][string]$Exe,
    [ValidateSet('diag', 'release')][string]$Build = 'release',
    [switch]$SeriesS,
    # 1440: output and scene 2560x1440 (Series X, the image is patched); 1080to1440: scene 1920x1080 upscaled by
    # the title; 4k: the stock Series X output (3840x2160).
    [ValidateSet('1440', '1080to1440', '4k')][string]$Res = '1440',
    # DLSS Super Resolution in place of the title's upscaling; needs NVIDIA Streamline (README).
    [ValidateSet('off', 'dlaa', 'quality', 'balanced', 'performance', 'ultraperformance')][string]$Dlss = 'quality',
    # DLSS Frame Generation (RTX 40 or later, hardware-accelerated GPU scheduling on); needs DLSS.
    [switch]$FrameGen,
    # Frames shown for each one rendered with -FrameGen: 2 to 6 (more than 2 needs an RTX 50; the layer asks the
    # driver how many this card does and gives no more).
    [ValidateRange(2, 6)][int]$FrameGenX = 2,
    # Frame generation is made ready at every start with Streamline, on or off, so that the F1 menu switches it
    # and changes its amount while playing. Only with -FrameGenReady now: ready but off, Streamline's swap chain
    # held this PC's frames at 14 a second (20 without), so frame generation off is off unless asked.
    [switch]$FrameGenReady,
    # (The default now; still taken.)
    [switch]$NoFrameGenReady,
    # Which frame generation: auto (DLSS Frame Generation where it runs, else AMD's FSR 3), dlss, or fsr (FSR 3
    # even on an RTX 40/50; 2X only). FSR 3 needs AMD's FidelityFX DLLs (VICTORY_FIDELITYFX_DIR, else
    # amd-sdk\FidelityFX\bin here, where Get-AMD-FSR.cmd puts them) and DLSS for the upscaling, on either console.
    # fsr4 (experimental, as `victory play --fg-type fsr4`): AMD's PC upscaler in place of DLSS (FSR 4 on RDNA 4,
    # VICTORY_PC_FSR), its scene at -Dlss's size (quality where -Dlss is off), and with -FrameGen FSR 4 frame
    # generation (VICTORY_FSR_FRAMEGEN=4, 2X). Same DLLs.
    [ValidateSet('auto', 'dlss', 'fsr', 'fsr4')][string]$FgType = 'auto',
    # Frames begin every 1/Fps s whatever the title asks (it asks 1/30). 1000, the default: no cap, a frame
    # begins as soon as the last is done. 30: the title's own rate.
    [ValidateRange(1, 1000)][int]$Fps = 1000,
    # -Fps also gives the title its own frame rate (VICTORY_FRAME_INTERVAL_MS), so that its simulation steps by the
    # time that passed: with only our clock faster, each frame still moved game time 1/30 s and above 30 fps the game
    # ran fast. -FixedStep: our clock alone (VICTORY_FRAME_INTERVAL_US), as before.
    [switch]$FixedStep,
    [switch]$ForceMfg,
    # Every shader and the loading pipelines made first (`victory preload`), then the game; the F1 menu's
    # PRELOAD SHADERS starts this again with it.
    [switch]$Preload,
    # The preload shows its progress in a window (scripts\preload-window.ps1) over the title's own splash screen
    # (SplashScreenImage in MicrosoftGame.config beside -Exe), or over the picture -Splash names: a file, or an
    # http(s) URL fetched once into %LOCALAPPDATA%\victory\splash. -NoPreloadWindow: in this window only.
    [string]$Splash = '',
    [switch]$NoPreloadWindow,
    [switch]$WarmUsed,
    # The full preload with every known pipeline (`victory preload --all`), then exit. A normal -Preload warms only
    # the pipelines earlier runs drew with (some 2,400 of 83,500); every other one is compiled the first time a draw
    # needs it, a freeze of 0.5 to 5 s (2026-12-01, RTX 5060 Ti). Optional: hours of CPU and GBs of driver cache.
    [switch]$WarmAll,
    # With -Preload: every known pipeline, not only those earlier runs drew (`victory preload --all`): the first
    # time about an hour, then only what is new. Play-VIvid.cmd passes it.
    [switch]$PreloadAll,
    # What the F1 menu saved (victory-settings.txt) is left out: this call's options stand. For runs
    # that are compared with each other: a saved DLSS mode went over "-Dlss off" otherwise.
    [switch]$NoMenu,
    # Switches to add or override: a hashtable (`-More @{VICTORY_X='1'}`), or, where a hashtable
    # cannot be written — Steam's launch options hand every argument over as it was typed, and
    # anything else starting this with -File does too, and no parameter can be given twice —
    # `NAME=VALUE`, several of them comma-separated in one `-More`; `NAME=` unsets a switch.
    [object[]]$More = @()
)
$repo = Split-Path $PSScriptRoot -Parent
. (Join-Path $PSScriptRoot 'preload-window.ps1')
$preloadWindow = $null
# The F1 menu's "PRELOAD SHADERS" restarts this with -Preload (and VICTORY_PRELOAD=1, read here before the
# switches below are cleared).
$preload = $Preload -or $env:VICTORY_PRELOAD -eq '1'
# Its "CLEAR SHADER CACHE" restarts this with VICTORY_CLEAR_SHADERS=1 (read here too): the shaders and pipelines
# made so far are deleted before the game starts (`victory clear-shaders`).
$clearShaders = $env:VICTORY_CLEAR_SHADERS -eq '1'
# What the F1 menu saved: its own choices (VICTORY_MENU_...) stand in for this script's options, and its
# switches go over the settings below. An empty value unsets a switch.
$homeDir = if ($env:VICTORY_HOME) { $env:VICTORY_HOME } else { Join-Path $env:LOCALAPPDATA 'victory' }
$menuDir = if ($env:VICTORY_HOME) { $homeDir } else { $repo }
$menuFile = Join-Path $menuDir 'victory-settings.txt'
$menu = [ordered]@{}
if (-not $NoMenu -and (Test-Path -LiteralPath $menuFile)) {
    foreach ($line in Get-Content -LiteralPath $menuFile) {
        if ($line -match '^\s*(VICTORY_[A-Z0-9_]+)\s*=(.*)$') { $menu[$Matches[1]] = $Matches[2].Trim() }
    }
}
$fpsWanted = $Fps
if ($menu.Contains('VICTORY_MENU_CONSOLE') -and -not $PSBoundParameters.ContainsKey('SeriesS')) { $SeriesS = $menu['VICTORY_MENU_CONSOLE'] -eq 'series-s' }
if ($menu['VICTORY_MENU_RES'] -in '1440', '1080to1440', '4k') { $Res = $menu['VICTORY_MENU_RES'] }
$hasSavedDlss = $menu['VICTORY_MENU_DLSS'] -in 'off', 'dlaa', 'quality', 'balanced', 'performance', 'ultraperformance'
if ($hasSavedDlss -and -not $PSBoundParameters.ContainsKey('Dlss')) { $Dlss = $menu['VICTORY_MENU_DLSS'] }
$timesWanted = $FrameGenX
if ($menu.Contains('VICTORY_MENU_FRAMEGEN')) {
    # 0: off; 2 to 6: that many frames shown for each one rendered (1, from an older file: 2).
    $FrameGen = $menu['VICTORY_MENU_FRAMEGEN'] -match '^[1-6]$'
    if ($menu['VICTORY_MENU_FRAMEGEN'] -match '^[2-6]$') { $timesWanted = [int]$menu['VICTORY_MENU_FRAMEGEN'] }
}
if ($menu['VICTORY_MENU_FG_TYPE'] -in 'auto', 'dlss', 'fsr', 'fsr4') { $FgType = $menu['VICTORY_MENU_FG_TYPE'] }
# F1's FORCE 3X ON RTX 40: MFG Unlocker (github.com/dashdogy/MFG-Unlocker, someone else's MIT mod, fetched and
# checked by scripts\get-mfg-unlocker.ps1) loaded by vivid.exe, and 3x where frame generation is on at 2x. The
# layer keeps 2x if the card still reports one generated frame at most.
if ($menu.Contains('VICTORY_FORCE_MFG_RTX40')) { $ForceMfg = $menu['VICTORY_FORCE_MFG_RTX40'] -eq '1' }
if ($ForceMfg -and $timesWanted -eq 2) { $timesWanted = 3 }
if ($menu['VICTORY_MENU_FPS'] -match '^\d+$' -and [int]$menu['VICTORY_MENU_FPS'] -ge 1 -and [int]$menu['VICTORY_MENU_FPS'] -le 1000) { $fpsWanted = [int]$menu['VICTORY_MENU_FPS'] }
# Pipeline workers raise shader-build throughput but also increase the startup memory peak.
# Use fewer on 16 GiB hosts; `-More` can still override this for a specific run.
$physicalRam = (Get-CimInstance -ClassName Win32_ComputerSystem -ErrorAction SilentlyContinue).TotalPhysicalMemory
$pipelineWorkers = '8'
if ($physicalRam) { $pipelineWorkers = if ($physicalRam -le 16GB) { '4' } else { '12' } }
$settings = @{
    # Submission and copy machinery
    # Left off: VICTORY_RELAY=2, as fast as off on an RTX 5070 Ti (26.9 against 27.4 fps, the first cutscene's diner
    # and the prologue's cell, release, every pipeline warmed) with more frames over 50 ms, and the switch
    # fxceless/victory-fork #89 found characters' skin missing with on an RTX 5070 Laptop.
    VICTORY_THIN = '1'; VICTORY_JOIN_PARTS = '8'; VICTORY_RELAY_COPY = '1'; VICTORY_WIDE_BACK = '1'
    VICTORY_CARD_REHASH_RUNS = '1'; VICTORY_JOIN_COPIES = '1'; VICTORY_CARD_STEPS = '2'
    # Not VICTORY_CARD_AWAKE (a compute job kept running between submissions): slower in the game, 17.4 fps against
    # 19.0 on an RTX 4070 Ti SUPER, and it held a menu back (#771). -More @{VICTORY_CARD_AWAKE='1'} turns it on.
    VICTORY_CARD_BUFFERS_MIN_KB = '64'; VICTORY_INDIRECT_WINDOW = '1'; VICTORY_INDIRECT_BATCH = '2'
    VICTORY_UPLOAD_AHEAD = '1'; VICTORY_SHOW_AFTER = '1'; VICTORY_MAP_THREADS = '1'
    # Shader writes into big write-combined copies stay on the card (-5 ms a frame)
    VICTORY_WC_NO_BACK = '1'; VICTORY_WC_NO_BACK_MIN_KB = '1024'
    # Shader writes copied back by memory class (docs\unified-memory-classes.md): not for GPU-read-only and
    # non-coherent memory, and small write-combined copies (1 KiB+) stay on the card unless another copy shares
    # their bytes. Alternate 3-min benches (2026-12-05, Ryzen 5 3600 / RTX 3070 / 16 GB, save's opening): steady
    # 18.5 / 16.6 fps against 15.5 / 15.0, median 13.7 / 12.7 against 11.9 / 11.6, submitting thread 48-49 ms
    # against 52-56, stutters 130 against 156 a minute, no new warnings; RTX 5090: -5 to -8 % frame time, the
    # picture checked. OFF since 2026-12-05 evening: with it a cutscene character's hair strands were stretched
    # through her face (the owner saw it on a bench; gone with VICTORY_UNIFIED_BACK=all on the same scene). To test
    # it again: -More "VICTORY_UNIFIED_BACK=wc;coherent;cpu-only;unknown,VICTORY_WC_PIECES=2,VICTORY_WC_NO_BACK_PC=1,VICTORY_WC_NO_BACK_MIN_BYTES=1024"
    # The title's page-mapping copies kept without Windows views (no cutscene freezes at scene cuts)
    VICTORY_SOFT_VIEWS = 'copies'
    # Textures: pool with no blocks made ahead, 32 ms a pass, no catch-up; auto selects on-demand levels for <=8 GiB budgets
    VICTORY_TEXTURE_POOL = '1'; VICTORY_RIPE_BLOCKS = '0'; VICTORY_TEXTURE_NO_WAIT = '1'; VICTORY_TEXTURE_CATCHUP = '0'
    VICTORY_TEXTURE_STAGE_MS = '32'; VICTORY_LEVELS_ON_DEMAND = 'auto'
    # VICTORY_POOL_SMALL at its default (textures of 64 KiB and less at 4 KiB multiples in the pool): the 64 KiB
    # placement was for device losses on an AMD card. On the RTX 5070 Ti the same ~18,000 textures took 1.52 GB
    # instead of 2.24 and the pool's blocks 2.8 GB instead of 3.9; no device loss in six minutes.
    # Small textures at 4 KiB. RTX 2060, Series S, one switch: about 10 fps to 13, about 800 MB less on the card (2026-11-28)
    VICTORY_PRELUDE_UPLOADS = '1'; VICTORY_SHOW_NEW_LATER = '1'; VICTORY_POOL_SMALL = '1'; VICTORY_TABLED_REREAD = '1'
    VICTORY_QUEUE_HOST_TEXTURES = '0'
    # Descriptor heaps' records
    VICTORY_HEAP_SYNC_FIRST = '1'; VICTORY_SYNC_IN_PLACE = '1'; VICTORY_SPANS_QUICK = '1'; VICTORY_SYNC_FINE = '1'
    VICTORY_HEAP_SYNC_AT_SUBMIT = '1'
    # A frame's texture passes within 8 ms together; helpers woken at each submission's start (foxhound 0.2.0-pre.4,
    # from its PR #13); the layer's threads a frame waits for above normal priority (foxhound 0.2.0-pre.3). As `victory play`.
    VICTORY_TEXSPK_PASS_MS = '8'; VICTORY_PASSES_HOT = '1'; VICTORY_HELPER_PRIORITY = '1'
    # Light without the title's ray tracing: an estimate of indirect light and of reflections
    VICTORY_AMBIENT = '0.8'; VICTORY_AMBIENT_AIR = '1.5'; VICTORY_AMBIENT_SPECULAR = '1'
    # Pixel programs keep the console's early depth test
    VICTORY_EARLY_DEPTH = '1'
    # Left out: the heat-haze pass (smears with DLSS). The face pass (decal heap defrag,
    # 02384a60fda6f2d0) runs: left out, faces flickered dark; it costs under 0.4 ms a frame now.
    VICTORY_LEAVE_OUT = '731a39171b568298'
    # Pipelines the title makes are written down, so `victory warm` can make them ahead
    VICTORY_PIPELINE_BOOK = '1'
    # Fewer makers on 16 GiB hosts reduce shader-build peak memory; `-More` can override.
    # Pipelines the library cannot hold are made again every start. The wait stays at 500 ms: at 50 ms a pass
    # a face needs is dropped.
    VICTORY_PIPELINE_LOWEST = '0'; VICTORY_PIPELINE_WORKERS = $pipelineWorkers; VICTORY_PIPELINE_SLOW = '0'
    # Memory stack (skornuta): unused texture slots given back, old allocators taken anew, small buffers packed
    VICTORY_SLOT_EVICT = '1'
    VICTORY_ALLOCATOR_TRIM = '1'
    VICTORY_BUDGET_PACK = '1'
}
# PCs with 16 GB of RAM or less: the host copies of title memory are cut on a 1 MiB grid, and an ask without a
# length (a root view) takes its 4 MiB cell from its own 256 KiB step on, not from the cell's start. Measured on an
# RTX 5060 Laptop (8 GB) with 16 GB of RAM, Series S, an interior (diagnostics build, memory line): the
# windows 3,400 -> 2,598 MB, of them those asked for without a length 2,732 -> 980 MB, the card's share of the PC's
# memory 6.0 -> 5.2 GB, and the slowest tenth of seconds 3.7 -> 11.9 fps (median 14.0 -> 14.4); release build,
# median 16.0 -> 16.4 fps. -More @{VICTORY_WINDOW_KB='4096'} restores the 4 MiB grid.
$ramGb = try { (Get-CimInstance Win32_ComputerSystem -ErrorAction Stop).TotalPhysicalMemory / 1GB } catch { 0 }
if ($ramGb -gt 0 -and $ramGb -le 16.5) {
    $settings.VICTORY_WINDOW_KB = '1024'; $settings.VICTORY_WINDOW_TAILS = '1'
    # The CPU sides of copies on the card in files Windows can page out, not in memory shared with the card, and the
    # big written copies compared lazily, as `victory play` has them (apps\victory\src\play.rs). An RTX 3070 with
    # 16 GB, Series S (2026-12-03): the card's share of the PC's memory reached 7,644 of 7,491 MB and a host list
    # reset failed for want of memory after eight minutes.  -More @{VICTORY_CARD_CPU_FILE='0'} restores the old way.
    $settings.VICTORY_CARD_CPU_FILE = '1'; $settings.VICTORY_LAZY_COMPARE_MB = '64'; $settings.VICTORY_LAZY_NARROW = '1'
    # Windows in card memory the CPU maps (a resizable BAR) at 1 GB, not the 3 GB `shadow::window_mapped_default`
    # gives a 16 GB PC: on an RTX 3070 8 GB they took 1,960 MB of a 6,840 MB budget and textures waited for room
    # ("the card has no room for more; they wait"), so detail came in late (2026-12-03).
    $settings.VICTORY_WINDOWS_BAR_MB = '1024'
    # No stand-in reflections (in `victory play`, apps/victory/src/play.rs, whole vehicles took garbage colours, green
    # or purple) and the light estimate's air at 1, as `victory play` has them. Not its VICTORY_POOL_SMALL=0 and
    # VICTORY_TEXTURE_CATCHUP=1 on an 8 GB card: with them an RTX 3070 (2026-12-03) filled its card, 6,873 of
    # 7,002 MB against 5,672 of 6,826 without, 2,754 MB of buffer copies stayed in the PC's memory against
    # 1,027, and the first cutscene stuttered longer and loaded slower.
    $settings.VICTORY_AMBIENT_SPECULAR = '0'; $settings.VICTORY_AMBIENT_AIR = '1'
    # Textures the title paints through another view of their pages looked at every frame once one was found so,
    # not on the 4/12/40/120/400-frame schedule: between looks they showed what they held up to seconds before
    # (crates/victory-gpu/src/draw.rs `painted_every`). An RTX 3070 run (2026-12-03): 71 such textures, objects
    # flickering and flashing. A look reads 48 KiB.
    $settings.VICTORY_PAINTED_EVERY = '1'
    # No process-memory census: its walk of some 80,000 regions took 1.0-1.6 s of a core every 5 s on a Ryzen 5
    # 3600 whose frame waits for the CPU (crates/victory-gpu/src/procmem.rs). The "memory now" line stays.
    $settings.VICTORY_PROCESS_MEMORY = '0'
    # The rest of `victory play`'s measured set (apps/victory/src/play.rs: 15.7 fps without it, 17.4-18.4 with it,
    # dips 12.7-15.7 instead of 8.8-10), less VICTORY_CARD_ALL, whose second sides are PC memory a 16 GB PC has
    # not got: waits with nothing to wait for left out, tables not walked again unchanged, idle texture copies
    # past 3 GB given back. None of them is in the shader cache's key.
    $settings.VICTORY_UAV_FOLD = '1'; $settings.VICTORY_WAIT_SHARE = '1'; $settings.VICTORY_QUIET_WAITS = '1'
    $settings.VICTORY_TABLE_SAME = '1'; $settings.VICTORY_TEXTURE_SOFT_MB = '3000'
    # Mouse and keyboard (F1, MOUSE AND KEYBOARD): every pad control on a key or button from bindings.ini, the
    # mouse aiming natively, and the title's prompts drawn with the keys. Off, the keyboard drove only the
    # stand-in pad's few keys and the prompts were the Xbox's ("CONTROLS is not KEYBOARD and MOUSE AND
    # KEYBOARD is off"). A pad still works beside it.
    $settings.VICTORY_MNK = '1'
    # The frame waits for one thread, victory-submit (about 57 ms of a 62 ms frame on the Ryzen 5 3600).
    # SUBMIT_CORE_ALONE keeps one physical core (both its logical processors) for it alone, so no SMT
    # sibling slows it; WAIT_SPIN=500 keeps it awake up to 0.5 ms for its helpers' last piece rather
    # than sleeping and waking late (2-4 ms a frame). cores.rs measured the pair at 20.2-20.5 fps
    # against 19.0-19.6 on an 8-core Ryzen. To undo: -More VICTORY_SUBMIT_CORE_ALONE=0 VICTORY_WAIT_SPIN=0
    $settings.VICTORY_SUBMIT_CORE_ALONE = '1'; $settings.VICTORY_WAIT_SPIN = '500'
    # Reverb and speaker convolutions (XDsp) on the title's own audio thread, as before 82497b9: on a worker they
    # can finish after the title reads them a block later, and the sound went thin and far away (2026-12-04).
    $settings.VICTORY_DSP_WORKERS = '0'; $settings.VICTORY_APU_WORKERS = '0'   # Opus decoding too (test, 2026-12-04)
    # Buffers made ahead while the logos show (ahead.rs): 3,584 instead of the small-RAM default of 512. The save's
    # first scene frame makes ~3,400 title buffer copies; made then, at ~2 ms a pair, that frame took 10.1-10.6 s.
    # Alternate runs (2026-12-05, Ryzen 5 3600 / 16 GB): that frame 5.5-5.6 s, player screen to scene 14.1-14.5 s
    # against 18.2-19.1, the same RAM committed (the buffers are made at the scene's start anyway). 24 GB+: 4,096.
    $settings.VICTORY_BUFFERS_AHEAD = '3584'
}
# A Radeon card with 24 GB of RAM or more (the owner's second PC: Ryzen 7 7700, RX 6750 XT 12 GB, 32 GB DDR5).
# This fork is tested on NVIDIA cards; this is `victory play`'s maintained set (apps/victory/src/play.rs) with
# the picture fixes found on the first PC, and what is safest on AMD:
# - small textures at 64 KiB places (VICTORY_POOL_SMALL=0): the 4 KiB places came with device losses on an AMD
#   card (crates/victory-gpu/src/pool.rs), and trees flashed with them; a 12 GB card has the room;
# - the measured set (15.7 -> 17.4-18.4 fps in play.rs's bench), with VICTORY_CARD_ALL, which 32 GB can afford;
# - no stand-in reflections, the light estimate's air at 1, repainted textures looked at every frame, no
#   process-memory census;
# - ray tracing left off (unset: off): RDNA2 traces slowly and the title's structure builder is untested on AMD.
#   -More @{VICTORY_BVH_BUILDER='1'} tries it.
# The Radeon has to be the card the game runs on: not when an NVIDIA card is in the PC too, and not a processor's
# built-in graphics ("AMD Radeon(TM) Graphics", "Radeon Vega 8 Graphics"), which Windows lists beside the real
# card once its driver is in. (2026-12-10: a Ryzen 7 7700's built-in graphics gave an RTX 3060 this profile,
# and the run ended in a device removal.)
$adapters = @(Get-CimInstance Win32_VideoController -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name)" })
$nvidiaCard = @($adapters | Where-Object { $_ -match 'NVIDIA' }).Count -gt 0
$radeonCard = @($adapters | Where-Object { $_ -match 'Radeon' -and $_ -notmatch 'Radeon(\(TM\))? Graphics$|Vega \d+ Graphics' }).Count -gt 0
$radeon = $radeonCard -and -not $nvidiaCard
# The settings measured as wins on the owner's PCs (Ryzen 7 7700, 32 GB, RX 6750 XT and RTX 3060; the 16 GB PC
# before it), which do not depend on the card: every profile gets them (2026-12-10), sized to this PC where they
# depend on its processor or memory. The Radeon-only ones (no DLSS, PORT_CBV, the light estimate) stay below.
$cpu = Get-CimInstance Win32_Processor -ErrorAction SilentlyContinue | Select-Object -First 1
$cores = if ($cpu.NumberOfCores) { [int]$cpu.NumberOfCores } else { 6 }
$threads = if ($cpu.NumberOfLogicalProcessors) { [int]$cpu.NumberOfLogicalProcessors } else { 12 }
# Pipelines made on as many threads as the processor has cores, which leaves the frame's own threads room
# (8 on an 8-core Ryzen, measured there; 12 had been the default above 16 GB).
if ($ramGb -gt 16.5) { $settings.VICTORY_PIPELINE_WORKERS = [string][math]::Max(4, $cores) }
# One physical core kept for victory-submit and its wait for helpers spun for 0.5 ms (cores.rs: 20.2-20.5 fps
# against 19.0-19.6 on an 8-core Ryzen); with fewer than 6 cores that core is worth more to the title.
if ($cores -ge 6) { $settings.VICTORY_SUBMIT_CORE_ALONE = '1'; $settings.VICTORY_WAIT_SPIN = '500' }
# The title's reverb, speaker convolutions and Opus decoding on its own audio thread: on workers they can finish a
# block late and the sound went thin and far away (2026-12-04).
$settings.VICTORY_DSP_WORKERS = '0'; $settings.VICTORY_APU_WORKERS = '0'
# Full mouse and keyboard with keyboard prompts (keys in bindings.ini under VICTORY_HOME); a pad still works.
$settings.VICTORY_MNK = '1'
# Compares put off and narrowed, the process-memory census off, repainted textures looked at every frame: set on
# both PCs measured (16 GB and 32 GB). The copies' CPU sides in shared memory (CARD_CPU_FILE=0: 15.8 / 15.2 fps
# against 13.8 / 14.4) with the 0.9 GB more RAM it commits only above 16 GB.
$settings.VICTORY_LAZY_COMPARE_MB = '64'; $settings.VICTORY_LAZY_NARROW = '1'
$settings.VICTORY_PAINTED_EVERY = '1'; $settings.VICTORY_PROCESS_MEMORY = '0'
if ($ramGb -gt 16.5) { $settings.VICTORY_CARD_CPU_FILE = '0' }
# Threads for refreshes and the heaps' records: 10 of 16 measured better than the default 6 (below); five eighths
# of the processor's threads, 4 to 10.
$settings.VICTORY_WIDE_THREADS = [string][math]::Min(10, [math]::Max(4, [math]::Round($threads * 5 / 8)))
# Borderless full screen at the screen's size (crates\victory-hle\src\modules\lifecycle.rs). The title asks for a
# 1920x1080 window; on a 1920x1080 screen a framed window does not fit and was fitted to 1834x1032 (log, 2026-12-06),
# so the picture was scaled down, and scaled up again when made full screen by hand. Alt+Enter goes back to a window.
$settings.VICTORY_FULLSCREEN = '1'
# Copies made small for want of room grow only into free ranges of the texture blocks that fit them, not into new
# 64 MiB blocks past the budget (draw.rs `grow_in_holes`). Run of 2026-12-06 without it: the card at 101-103 % of
# its 10.5 GB budget for 12 minutes, 1.5 GB free in the blocks' holes, 504,771 textures made small, plants flickering.
# On test from 2026-12-06; to undo: -More VICTORY_GROW_IN_HOLES=0
$settings.VICTORY_GROW_IN_HOLES = '1'
# Kept (2026-12-06, the same point of two runs, minute 8): the card at 94 % of its budget against 101 %, 39,180
# textures made small against 247,785, 102,774 slots shown neutral against 169,049, the same fps (22.7 / 22.8), less
# plant flicker by the owner's eye.
# Ten threads for refreshes and the heaps' records spread over several (shadow.rs `wide_threads`; three eighths
# of 16, i.e. 6, by default). tune-rig, 2 rounds (2026-12-07): steady 24.8 / 24.9 fps against 24.7 / 24.5 / 24.7
# with 6, the low (10th percentile of 5 s) 20.7 / 21.0 against 19.0 / 18.0 / 17.8, stutters 5.5 / 7.7 a minute
# against 7.7 / 7.9 / 6.9; 8 threads no clear difference. (Sized to the processor above.)
# The refreshes go to those threads 8 at a time (shadow.rs `wide_chunk`; one at a time by default): some 7,400 a
# frame, 85 % of them finding nothing to copy. A/B 2026-12-10 at matched scene load (6,000-10,000 draws): refreshes
# 15.3 ms a frame against 19.5, preparing 36.2 against 41.8, 18.1 fps against 16.6; at 3,000-6,000 draws 19.2
# against 16.7. Only how the work is split changes, not what is copied. To undo: -More VICTORY_WIDE_CHUNK=1
$settings.VICTORY_WIDE_CHUNK = '8'
# The AVX2 shadow compare off (shadow.rs `diff_avx2`): tune-rig, 2 rounds (2026-12-07), steady 26.6 / 27.4 fps
# without it against 27.5 / 27.4 / 27.3 with it, but stutters 4.3 / 4.7 a minute against 9.6 / 7.9 / 10.4: smoothness first.
$settings.VICTORY_DIFF_AVX2 = '0'
# The texture pass at most 12 ms a frame, not 24 (VICTORY_TEXTURE_STAGE_MS): tune-rig, 2 rounds (2026-12-08), the longest
# frame 156 / 140 ms against 2729 / 283 / 362, steady 30.8 / 29.4 fps against 31.0 / 29.3 / 30.5, lows and stutters
# the same. New areas' textures may sharpen a little later.
$settings.VICTORY_TEXTURE_STAGE_MS = '12'
# Console-style 30: every frame shown for exactly 6 refreshes of the 180 Hz screen (33.3 ms), no tearing
# (VICTORY_PACE, which needs the swap chain's own queue). Owner's play test (2026-12-08, after e4e741a fixed the
# refresh read as 12.1 ms): "smooth, keep it"; 86 % or more of the frames on time, a late one held a refresh longer.
# Quiet cutscenes no longer go past 30. auto (2026-12-08): starts at the count nearest 30 a second (6 at 180 Hz)
# and steps to 7 (25.7 fps) or 8 (22.5) when over a quarter of the frames are late, as driving at night (card
# 30-35 ms, submitting thread ~39 ms: 6/33/39/44 ms frames juddered), back to 30 but never past it (host.rs
# `fewest`; VICTORY_PACE_FASTER=1 lets it). Works on any refresh rate.
# Not on by itself any more (2026-12-10): it is the launcher's FPS limit "30 (smooth)" (game_settings.rs), which
# passes VICTORY_PACE=auto and VICTORY_PRESENT_QUEUE=1; by hand, -More VICTORY_PACE=auto,VICTORY_PRESENT_QUEUE=1.
# The title's streaming budget lowered from the Series S's 3977 MB to 3200 MB (VICTORY_STREAM_BUDGET_MB, after
# larp's pager; apps\victory\src\run.rs), its big categories in the same ratio. tune-rig, 2 rounds (2026-12-10):
# steady 23.6 / 25.7 fps against 24.3 / 23.6 / 25.6, lows 22.9 / 23.4 against 22.4-23.0, and the longest frame
# 418 / 626 ms against 3151 / 3595 / 3017: the seconds-long hitches gone. Textures may come in a level
# lower a little more often. 2500 MB was not measured.
# Measured against the Series S's own budget: only with -SeriesS.
if ($SeriesS) { $settings.VICTORY_STREAM_BUDGET_MB = '3200' }
# Kept (2026-12-06), over the 64 KiB places set above: small textures at multiples of 4 KiB, in blocks of their own
# (VICTORY_POOL_SMALL_APART, on by default, which came after the black walls of mixed blocks). Kept off before for
# two device losses on another AMD card (pool.rs `small_placement`) and trees flashing on an RTX card (play.rs).
# Same point of two runs (minute 8; VICTORY_POOL_STATS): texture blocks 2,496 MB against 3,904 (39,093 small
# textures in 453 MB), the card at 88 % of its budget against 93 %, 4,551 textures made small against 64,512,
# 23.2 fps against 21.6; no device loss in 11 minutes, plants and trees looking the same by the owner's eye.
$settings.VICTORY_POOL_SMALL = '1'
# Kept (2026-12-06): a slot the title rewrites with a texture of the same kind elsewhere goes on showing the one it
# showed until the new one's upload has run (descriptor\host.rs `kept_meanwhile`), not the neutral texture
# (`checked`, the default, kept only 9,033 of 132,216 such rewrites and showed 123,383 neutral: the plants'
# flashes). `checked` came for wrong textures shown until a late upload; with the card at 86-88 % uploads land
# within frames. Run with it: 222,402 rewrites kept, none neutral, plants flickering less by the owner's eye, no
# wrong textures seen.
$settings.VICTORY_KEEP_SHOWN = '1'
# Kept (2026-12-06), over the measured set above: the title's waits for shader writes kept as the title records
# them (list.rs `uav_fold`, `wait_share`, draw.rs `quiet_waits`). Those three leave a wait out when nothing that
# writes was seen since the last; they were measured on NVIDIA cards only. With slots no longer shown neutral,
# plants still popped in and out on this RX 6750 XT: the title culls them on the card (CS_BatchCull*, arguments its
# draws read), where a missing wait shows as exactly that. Run with them off: plants pop far less by the owner's
# eye, the frame the same (median 40.3 ms against 39.9, p95 52.7 against 52.3), no draws dropped but the
# ray-tracing passes left out on purpose. No fps to win back, so all three stay off.
$settings.VICTORY_UAV_FOLD = '0'; $settings.VICTORY_WAIT_SHARE = '0'; $settings.VICTORY_QUIET_WAITS = '0'
if ($radeon -and $ramGb -ge 24) {
    Write-Host 'Radeon with 24 GB of RAM or more: the AMD profile (no DLSS; the title''s own FidelityFX upscales).'
    # DLSS is NVIDIA's: not asked for on a Radeon unless -Dlss is given (the F1 menu's saved choice included).
    if (-not $PSBoundParameters.ContainsKey('Dlss') -and -not $hasSavedDlss) { $Dlss = 'off' }
    # (POOL_SMALL=1 and TEXTURE_STAGE_MS=12, measured on this card, are set for every PC above.)
    $settings.VICTORY_TEXTURE_CATCHUP = '1'
    $settings.VICTORY_CARD_ALL = '1'; $settings.VICTORY_TABLE_SAME = '1'; $settings.VICTORY_TEXTURE_SOFT_MB = '3000'
    # CARD_CPU_FILE=0: the copies' CPU sides in shared memory the card copies from directly, not a file sent
    # through upload snapshots. Alternate release runs on the 16 GB PC (2026-12-04): steady 15.8 / 15.2 fps
    # against 13.8 / 14.4, submitting thread 53.7 / 53.2 ms against 56.6 / 54.8, no new picture warnings;
    # it commits ~0.9 GB more RAM, which 32 GB has room for. To undo: -More VICTORY_CARD_CPU_FILE=1
    # (LAZY_COMPARE, CARD_CPU_FILE and the rest measured here are set for every PC below the Radeon settings.)
    # The light estimate without stand-in reflections: ray tracing stays off on a Radeon.
    $settings.VICTORY_AMBIENT_SPECULAR = '0'; $settings.VICTORY_AMBIENT_AIR = '1'
    # Renderer port 5 (VICTORY_PORT_CBV=1, port_cbv.rs): constant buffers read as raw bytes. The AMD compiler made
    # the constant-buffer reads (cbufferLoadLegacy of heap CBVs) per-lane typed loads, ~120 VGPRs held through the
    # GI gather's march; raw reads become scalar loads. RGA gfx1031, all 32 CS_Gather_Classified variants: 256 VGPRs
    # and 624-2288 B scratch each -> 128-161 VGPRs, no scratch. tune-rig, 2 rounds (2026-12-08): steady 29.7 / 30.0
    # fps against 28.4 / 26.9 / 27.4, low 23.5 / 24.5 against 20.9-22.7, stutters 4.9 / 3.9 against 4.7-7.1; the
    # owner's play test: no new glitch, ~30 fps, 40 in quieter cutscenes.
    $settings.VICTORY_PORT_CBV = '1'
    # Not VICTORY_DSTORAGE_STAGING_NEXT=1 (larp #1549's streaming bypass), alone or with VICTORY_DSTORAGE_WORKERS=12:
    # tune-rig, 2 rounds (2026-12-08), lows 22.5 / 22.4 and 23.5 / 22.8 against 22.6 / 21.9 / 21.7, the heavy-loading
    # stretches 15.0-15.4 fps against 9.5-17.3, stutters the same: no clear difference.
    # Not VICTORY_COPY_FILTER=1 (shadow.rs, from MiniXS #383: refreshes skip unchanged 256-byte blocks, about half of them
    # here, 0 wrong in check mode): tune-rig, 2 rounds (2026-12-08), steady 28.4 / 29.0 fps against 29.9 / 29.1 / 28.8, the
    # submitting thread 24.9 / 24.4 ms against 23.6 / 24.1 / 24.0: hashing costs what the writes saved.
    # Not a 30 fps cap (VICTORY_FRAME_INTERVAL_MS=33.333, VICTORY_TITLE_FPS=30): same run, lows 22.3 / 22.8 against
    # 24.5 / 20.9 / 23.8, stutters 5.7 / 5.7 a minute against 2.5 / 4.9 / 5.7: no smoother.
    # Not VICTORY_HEAP_HOOKS=1 (heap_hooks.rs: the title's stores into its view heap hooked, the sync reads only the
    # slots written): tune-rig, 2 rounds (2026-12-07), steady 27.7 / 28.8 fps against 27.5 / 27.3 / 27.2 but the low
    # 19.9 / 20.3 against 22.3-22.6 and the longest frame 404 / 677 ms against 223-264; the submitting thread still
    # waited 2.3-2.6 ms a frame for the heaps' records (2.6-3.0 without), and 15 % more texture MB a frame.
    # Not VICTORY_SUBMIT_FRAMES=2 (the title a frame further ahead, queue\behind.rs `frames_most`): tune-rig, 2 rounds
    # (2026-12-07), steady 27.1 / 26.9 fps against 28.0 / 26.8 / 27.2, stutters 7.7 / 6.5 against 8.5 / 6.5 / 4.8.
    # Not VICTORY_LAND_ASIDE=1 (host.rs `land_aside`, the landed lists' reset on the helper thread): tune-rig, 3 rounds
    # (2026-12-07), steady 25.8 fps with it against 25.7 without, the submitting thread 26.3 ms a frame either way: the
    # 4.6 ms after the sending was waiting for the card, not the reset.
    # The memory line breaks the card's use down by kind once a second (resource.rs `breakdown`): a log line, no change.
    $settings.VICTORY_CARD_BREAKDOWN = '1'
    # Not VICTORY_FSR_PATH=1 (the title's own FSR 4 at 1280x720, as a Series S picks it): tried 2026-12-06, the
    # picture much worse on this RX 6750 XT, frames blurring into each other with black smears (its temporal history
    # or motion vectors wrong through the translator). The known build's patches keep the Series X's own upscaler.
    # Not VICTORY_INDIRECT_MERGE: indirect::tests::host_list_records_held_runs fails on this RX 6750 XT (5 of 15 groups
    # ran), so joined runs of indirect executions lose records on this card.
}
if (-not $SeriesS) {
    if ($Res -eq '1440') { $settings.VICTORY_NATIVE_1440P = '1' }
    elseif ($Res -eq '1080to1440') { $settings.VICTORY_RENDER_1080P = '1' }
}
# Where vivid.exe keeps NVIDIA's and AMD's files (its get-dlss and get-fsr, and its first start): VICTORY_HOME,
# else %LOCALAPPDATA%\victory. Looked in after this repository's own folders, as vivid.exe looks there before
# its own: without it, a PC set up with vivid.exe ran this launcher without DLSS and said so only in this
# window (an RTX 5070 Ti, 2026-11-28: six measured runs with the title's own upscaling instead of DLSS Quality).
$victoryHome = if ($env:VICTORY_HOME) { $env:VICTORY_HOME } else { Join-Path $env:LOCALAPPDATA 'victory' }
# The game window's and taskbar's icon: the game's logo made for this PC (VIctoryData\branding\game.ico, from
# the game's official logo), where there is one; else the title's own small logo (cratesictory-hle icon.rs).
$brandIcon = Join-Path $victoryHome 'branding\game.ico'
if (-not $settings.ContainsKey('VICTORY_ICON') -and (Test-Path -LiteralPath $brandIcon)) { $settings.VICTORY_ICON = $brandIcon }
if ($Dlss -ne 'off' -and $FgType -ne 'fsr4') {
    # NVIDIA's files: where VICTORY_STREAMLINE_DIR says, else where Get-NVIDIA-DLSS.cmd puts them, else vivid.exe's.
    $sl = if ($env:VICTORY_STREAMLINE_DIR) { $env:VICTORY_STREAMLINE_DIR } else {
        @((Join-Path $repo 'nvidia-sdk\Streamline\bin\x64'), (Join-Path $victoryHome 'nvidia-sdk\Streamline\bin\x64')) |
            Where-Object { Test-Path (Join-Path $_ 'sl.interposer.dll') } | Select-Object -First 1
    }
    if (-not $sl) { $sl = Join-Path $repo 'nvidia-sdk\Streamline\bin\x64' }
    if (Test-Path (Join-Path $sl 'sl.interposer.dll')) {
        # Absolute: the title is started from the repository's folder, where a relative path is not found.
        $sl = (Resolve-Path -LiteralPath $sl).ProviderPath
        $settings.VICTORY_DLSS = '1'; $settings.VICTORY_DLSS_MODE = $Dlss; $settings.VICTORY_STREAMLINE_DIR = $sl
        if ($FrameGen) { $settings.VICTORY_FRAMEGEN = '1'; $settings.VICTORY_FRAMEGEN_X = [string]$timesWanted }
        elseif ($FrameGenReady -and -not $NoFrameGenReady) { $settings.VICTORY_FRAMEGEN = '1'; $settings.VICTORY_FRAMEGEN_X = '0' }   # ready, off
        # Frame generation takes 1.5 to 2 GB of the card's memory, which the layer otherwise fills with textures up
        # to nine tenths of its budget (on a 12 GB card it then ran out: no generated frames). On from the start, it
        # is left a fifth of the budget; ready but off, a little less is held back.
        if ($settings.VICTORY_FRAMEGEN -eq '1') {
            $settings.VICTORY_TEXTURE_ROOM_PERCENT = if ($FrameGen -and $timesWanted -gt 2) { '74' } elseif ($FrameGen) { '80' } else { '86' }
            # (held back only when a frame-generation backend was made available on this adapter)
            $settings.VICTORY_FRAMEGEN_ROOM_RESERVE = '1'
        }
    } else {
        Write-Host "No NVIDIA files in ${sl}: running without DLSS and frame generation. Get-NVIDIA-DLSS.cmd in the"
        Write-Host "repository folder fetches them from NVIDIA once (about 70 MB); VICTORY_STREAMLINE_DIR names another folder."
    }
}
# AMD's FidelityFX DLLs: where VICTORY_FIDELITYFX_DIR says, else where Get-AMD-FSR.cmd puts them, else vivid.exe's.
$fx = if ($env:VICTORY_FIDELITYFX_DIR) { $env:VICTORY_FIDELITYFX_DIR } else {
    @((Join-Path $repo 'amd-sdk\FidelityFX\bin'), (Join-Path $victoryHome 'amd-fidelityfx')) |
        Where-Object { Test-Path (Join-Path $_ 'amd_fidelityfx_framegeneration_dx12.dll') } | Select-Object -First 1
}
if (-not $fx) { $fx = Join-Path $repo 'amd-sdk\FidelityFX\bin' }
if (Test-Path -LiteralPath $fx) { $fx = (Resolve-Path -LiteralPath $fx).ProviderPath }
# -FgType fsr4: AMD's PC upscaler takes the title's upscalings, as `victory play --fg-type fsr4` sets it up
# (play.rs). Its scene at -Dlss's size, quality where that is off: with frame generation and no mode named the
# layer keeps the scene at the output's size, which on an RX 9070 XT (2026-11-29) rendered 2560x1440 with
# nothing upscaled and fell from about 22 to 3 fps once a save was loaded.
if ($FgType -eq 'fsr4') {
    $settings.VICTORY_PC_FSR = '1'; $settings.VICTORY_FIDELITYFX_DIR = $fx
    $settings.VICTORY_DLSS_MODE = if ($Dlss -eq 'off') { 'quality' } else { $Dlss }
    if (-not (Test-Path (Join-Path $fx 'amd_fidelityfx_upscaler_dx12.dll'))) {
        Write-Host "No AMD FSR files in ${fx}: Get-AMD-FSR.cmd in the repository's folder fetches them from AMD (about"
        Write-Host '30 MB, once). Without them the title upscales on its own.'
    }
}
# AMD FSR 3 frame generation: made ready as DLSS Frame Generation is (on, or ready and off for the F1 menu).
# auto: the layer uses it only where DLSS Frame Generation does not run; fsr: DLSS Frame Generation is not asked;
# fsr4: FSR 4 frame generation on AMD's PC upscaler, without DLSS.
if ($FgType -ne 'dlss' -and ($FrameGen -or ($FrameGenReady -and -not $NoFrameGenReady))) {
    # Asked whatever is here: the layer checks the files and the card, and the start's notice (on the picture for
    # its first 30 s, and in this window) says what runs and why not. Without DLSS it stays off, on either
    # console: it needs DLSS for the upscaling.
    $settings.VICTORY_FSR_FRAMEGEN = if ($FgType -eq 'fsr4') { '4' } else { '1' }; $settings.VICTORY_FIDELITYFX_DIR = $fx
    if (-not (Test-Path (Join-Path $fx 'amd_fidelityfx_framegeneration_dx12.dll'))) {
        Write-Host "No AMD FSR 3 files in ${fx}: Get-AMD-FSR.cmd in the repository's folder fetches them from AMD (about"
        Write-Host '30 MB, once). Needed only on cards without DLSS frame generation, or with FSR 3 chosen in F1.'
    }
    if ($FgType -in 'fsr', 'fsr4') { $settings.Remove('VICTORY_FRAMEGEN') }
    if (-not $settings.VICTORY_FRAMEGEN_X) { $settings.VICTORY_FRAMEGEN_X = if ($FrameGen) { [string]$timesWanted } else { '0' } }
    if (-not $settings.VICTORY_TEXTURE_ROOM_PERCENT) {
        $settings.VICTORY_TEXTURE_ROOM_PERCENT = if ($FrameGen) { '80' } else { '86' }
        $settings.VICTORY_FRAMEGEN_ROOM_RESERVE = '1'
    }
}
if ($FixedStep) { $settings.VICTORY_FRAME_INTERVAL_US = [string][int][math]::Round(1000000 / $fpsWanted) }
elseif ($fpsWanted -ge 1000) {
    # No wait of ours, and the title told 59 (not its "no limit", which halves a per-frame scale of its own):
    # real speed from 15 to 59 rendered frames a second, measured 0.985x at 30-36.
    $settings.VICTORY_FRAME_INTERVAL_MS = '0'; $settings.VICTORY_TITLE_FPS = '59'
}
else { $settings.VICTORY_FRAME_INTERVAL_MS = ([math]::Round(1000 / $fpsWanted, 3)).ToString([Globalization.CultureInfo]::InvariantCulture) }
foreach ($k in $menu.Keys) {
    if ($k -like 'VICTORY_MENU_*') { continue }
    if ($k -eq 'VICTORY_TEXTURE_ROOM_PERCENT') { $settings.Remove('VICTORY_FRAMEGEN_ROOM_RESERVE') }
    if ($menu[$k]) { $settings[$k] = $menu[$k] } else { $settings.Remove($k) }
}
# -More: a hashtable from a PowerShell window, or NAME=VALUE strings where one cannot be written
# (Steam's launch options, and anything else that starts this with -File, hand the arguments over
# as they were typed).
$moreSettings = [ordered]@{}
foreach ($item in $More) {
    if ($item -is [System.Collections.IDictionary]) {
        foreach ($k in $item.Keys) { $moreSettings["$k"] = "$($item[$k])" }
        continue
    }
    # A command line PowerShell did not split itself (Steam's, and -File's): the pairs may be
    # comma-separated there. A comma inside a value is left alone — VICTORY_LEAVE_OUT has one —
    # so only a comma in front of another NAME= separates.
    foreach ($pair in ("$item" -split ',(?=\s*VICTORY_[A-Z0-9_]+\s*=)')) {
        if ($pair -match '^\s*(VICTORY_[A-Z0-9_]+)\s*=(.*)$') {
            $moreSettings[$Matches[1]] = $Matches[2].Trim()
        } elseif ("$pair") {
            Write-Host "Ignoring -More `"$pair`": not NAME=VALUE."
        }
    }
}
foreach ($k in $moreSettings.Keys) {
    if ($k -eq 'VICTORY_TEXTURE_ROOM_PERCENT') { $settings.Remove('VICTORY_FRAMEGEN_ROOM_RESERVE') }
    if ($moreSettings[$k]) { $settings[$k] = $moreSettings[$k] } else { $settings.Remove($k) }
}
# A held mouse that is not put back in the middle stops at the window's edge, and with it the turning.
if ($settings.VICTORY_MOUSE_CAPTURE -eq '1' -and -not $settings.Contains('VICTORY_MOUSE_WARP')) { $settings.VICTORY_MOUSE_WARP = '1' }
# Mouse and keyboard (F1, MOUSE AND KEYBOARD), as vivid.exe play does it (play.rs): the keys and
# sensitivity in bindings.ini in %LOCALAPPDATA%\victory (VICTORY_HOME if set), written with the
# repository's defaults the first time, and the game started with it. Without that file named, the game
# had no mouse and keyboard however the menu was set, and KEY BINDINGS asked to turn them on (#1369).
# A VICTORY_MNK_BINDINGS given with -More names another file.
if ($settings.VICTORY_MNK -eq '1' -and -not $settings.VICTORY_MNK_BINDINGS) {
    $mnkHome = if ($env:VICTORY_HOME) { $env:VICTORY_HOME } else { Join-Path $env:LOCALAPPDATA 'victory' }
    $bindings = Join-Path $mnkHome 'bindings.ini'
    if (-not (Test-Path -LiteralPath $bindings)) {
        New-Item -ItemType Directory -Force -Path $mnkHome | Out-Null
        # A copy that fails when the file is there, so the player's own keys are never written over
        # (a file made since the check above, or one the check could not see); as play.rs does it.
        try { [System.IO.File]::Copy((Join-Path $repo 'bindings.ini'), $bindings, $false) } catch { }
    }
    if (Test-Path -LiteralPath $bindings) {
        $settings.VICTORY_MNK_BINDINGS = $bindings
        Write-Host "mouse/keyboard on: keys and sensitivity in $bindings"
    }
}
$console = if ($SeriesS) { 'series-s' } else { 'series-x' }
# For the menu: what it shows as the current choices, where it saves, and how it starts the game again
# (-More is not carried over a restart from the menu).
$settings.VICTORY_MENU_CONSOLE = $console
$settings.VICTORY_MENU_RES = $Res
$settings.VICTORY_MENU_DLSS = if ($hasSavedDlss -or $settings.VICTORY_DLSS -eq '1') { $Dlss } else { 'off' }
if ($ForceMfg -and $settings.VICTORY_DLSS -eq '1') {
    $mfgDir = Join-Path $env:LOCALAPPDATA 'victory\mfg-unlocker'
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot 'get-mfg-unlocker.ps1') -To $mfgDir
    $mfgDll = Join-Path $mfgDir 'MFGUnlocker.dll'
    if (Test-Path -LiteralPath $mfgDll) {
        $settings.VICTORY_MFG_UNLOCKER = '1'; $settings.VICTORY_MFG_UNLOCKER_DLL = $mfgDll; $settings.VICTORY_FORCE_MFG_RTX40 = '1'
    } else {
        Write-Warning 'MFG Unlocker did not arrive: frame generation stays at what the card gives (2x on RTX 40).'
    }
}
$settings.VICTORY_MENU_FRAMEGEN = if ($settings.VICTORY_FRAMEGEN -eq '1' -or $settings.VICTORY_FSR_FRAMEGEN -in '1', '4') { [string]$settings.VICTORY_FRAMEGEN_X } else { '0' }
$settings.VICTORY_MENU_FG_TYPE = $FgType
$settings.VICTORY_MENU_FPS = [string]$fpsWanted
$settings.VICTORY_MENU_FILE = $menuFile
$settings.VICTORY_MENU_PLAY = $MyInvocation.MyCommand.Path
$settings.VICTORY_MENU_CWD = $PWD.ProviderPath
$settings.VICTORY_MENU_ARGS = "-Exe `$env:VICTORY_MENU_EXE -Build $Build$(if ($FrameGenReady -and -not $NoFrameGenReady) { ' -FrameGenReady' })$(if ($FixedStep) { ' -FixedStep' })" +
    $(if ($Splash) { " -Splash '$($Splash -replace "'", "''")'" }) + $(if ($NoPreloadWindow) { ' -NoPreloadWindow' })

$victory = Join-Path $repo "target\$Build\vivid.exe"
if (-not (Test-Path $victory)) {
    # Not built yet: built here, once.
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { Write-Host "No $victory, and no cargo to build it with: install Rust (README), then start this again."; exit 1 }
    Write-Host 'Building the layer (a few minutes the first time) ...'
    Push-Location $repo
    try {
        if ($Build -eq 'diag') { cargo build --locked --profile diag -p victory --features diagnostics }
        else { cargo build --release --locked -p victory }
    } finally { Pop-Location }
    if (-not (Test-Path $victory)) { Write-Host "The build did not make $victory."; exit 1 }
}
if (-not (Test-Path -LiteralPath $Exe)) { Write-Host "No $Exe."; exit 1 }
# Absolute before the folder changes below: the title is started from the repository's folder, where a
# relative path would not be found (the check above looks from the folder the launcher was started in).
$Exe = (Resolve-Path -LiteralPath $Exe).ProviderPath
# Every translated shader is SM 6.6. Windows 10's own Direct3D 12 stops at 6.5, and with no D3D12\D3D12Core.dll
# beside vivid.exe it makes no device at all ("none"); `victory get-d3d12` fetches Microsoft's newer runtime
# there, as `victory play` does. Asked only while that folder is missing; nothing is fetched at 6.6 or above.
if (-not (Test-Path -LiteralPath (Join-Path (Split-Path -Parent $victory) 'D3D12\D3D12Core.dll'))) {
    $model = "$(& $victory shader-model 2>$null | Select-Object -Last 1)".Trim()
    if ($model -notmatch '^\d+\.\d+$' -or [version]$model -lt [version]'6.6') {
        Write-Host "Direct3D 12 here runs shader model $(if ($model -match '^\d+\.\d+$') { $model } else { 'none (no device)' }); the game's translated shaders need 6.6."
        & $victory get-d3d12
        if ($LASTEXITCODE -ne 0 -and $model -match '^\d+\.\d+$') {
            Write-Host "Microsoft's Direct3D 12 runtime did not arrive: every shader would be refused. ``$victory get-d3d12`` tries again."
            exit 1
        }
    }
}
$settings.VICTORY_MENU_EXE = $Exe
# The optional ReShade host has its own application directory. DXGI and its
# add-ons are discovered next to that executable, including at process start.
# For an RTX 40, install the full add-on edition of ReShade and the optional
# mavismmg/MFGAdaUnlock-RenoDx add-on in target/<build>/ada-mfg. In a new
# PowerShell session set $env:FG_ADA_MFG='1' and $env:FG_FRAMEGEN_X='4',
# then run .\PLAY_FRAMEGEN.cmd 3. The multiplier override accepts 2 through 6.
if ($env:FG_ADA_MFG -eq '1') {
    $hostDir = Join-Path $repo "target\$Build\ada-mfg"
    foreach ($file in 'dxgi.dll', 'renodx-mfgunlock.addon64') {
        if (-not (Test-Path -LiteralPath (Join-Path $hostDir $file) -PathType Leaf)) {
            throw "The optional Ada MFG host is missing $file in $hostDir"
        }
    }
    $hostExe = Join-Path $hostDir 'vivid.exe'
    if (-not (Test-Path -LiteralPath $hostExe) -or (Get-FileHash $victory).Hash -ne (Get-FileHash $hostExe).Hash) {
        Copy-Item -LiteralPath $victory -Destination $hostExe -Force -ErrorAction Stop
    }
    $victory = $hostExe
}
# Switches left over in this window are cleared; path settings and the card stay, as the launcher's KEPT
# keeps them (apps\victory\src\play.rs; victory.toml gives the paths otherwise). Cleared, VICTORY_HOME sent
# the preload's and the game's caches to %LOCALAPPDATA% (#751).
$paths = 'VICTORY_MENU_PAD', 'VICTORY_HOME', 'VICTORY_ADAPTER', 'VICTORY_CONFIG', 'VICTORY_GAME_DIR', 'VICTORY_CACHE_DIR', 'VICTORY_DATA_DIR', 'VICTORY_STREAMLINE_DIR', 'VICTORY_FIDELITYFX_DIR', 'VICTORY_LOG'
Get-ChildItem Env:VICTORY_* -ErrorAction SilentlyContinue | Where-Object { $_.Name -notin $paths } | ForEach-Object { Remove-Item "Env:$($_.Name)" }
# Play mode's defaults that are part of the shader translation key (apps\victory\src\play.rs): without them
# a cache made by `victory preload` is never hit and every shader is translated again in play (#4067).
foreach ($k in 'VICTORY_BVH_MISS', 'VICTORY_NAN_SCRUB', 'VICTORY_SAMPLED_MARKS') { if (-not $settings.ContainsKey($k)) { $settings[$k] = '1' } }
foreach ($k in $settings.Keys) { Set-Item "Env:$k" $settings[$k] }

$logs = Join-Path $homeDir 'logs'; New-Item -ItemType Directory -Force $logs | Out-Null
$log = Join-Path $logs ('victory-nvidia-{0:yyyyMMdd-HHmmss}.log' -f (Get-Date))
$writer = [IO.StreamWriter]::new($log, $false, [Text.UTF8Encoding]::new($false)); $writer.AutoFlush = $true
$writer.WriteLine("# console=$console build=$Build preload=$preload warm-used=$WarmUsed switches: " + (($settings.GetEnumerator() | Sort-Object Name | ForEach-Object { "$($_.Name)=$($_.Value)" }) -join ' '))
Write-Host "Log: $log"
Push-Location $repo   # victory.toml is read from here
try {
    if ($clearShaders) {
        & $victory clear-shaders 2>&1 | ForEach-Object { $line = "$_"; $writer.WriteLine("# clear-shaders: $line"); $line }
    }
    if ($WarmUsed) {
        $warmArgs = @('warm', '--used')
        if ($settings.VICTORY_PRELOAD_JOBS -match '^[1-9][0-9]*$') {
            $warmArgs += @('--jobs', $settings.VICTORY_PRELOAD_JOBS)
        }
        & $victory @warmArgs 2>&1 | ForEach-Object { $line = "$_"; $writer.WriteLine($line); $line }
        exit $LASTEXITCODE
    }
    if ($WarmAll) {
        # With this start's switches, as the preload below (the translations depend on them).
        Write-Host 'Full preload: every shader and EVERY known pipeline. An hour or more; stopped, it goes on next time.'
        $began = Get-Date
        & $victory preload ([IO.Path]::GetDirectoryName($Exe)) --all 2>&1 | ForEach-Object {
            $line = "$_"; $writer.WriteLine("# preload --all: $line"); $line
        }
        $code = $LASTEXITCODE
        $said = 'Full preload {0} after {1:N1} min.' -f $(if ($code -eq 0) { 'done' } else { "ended with code $code" }), ((Get-Date) - $began).TotalMinutes
        $writer.WriteLine("# $said"); Write-Host $said
        exit $code
    }
    if ($preload) {
        # With this start's switches (the translations depend on them); its lines go to the log too.
        Write-Host 'Preloading shaders before the game starts. This takes a while (see the lines below).'
        $began = Get-Date
        if (-not $NoPreloadWindow) {
            $preloadWindow = Start-PreloadWindow -Splash (Get-SplashImage $Exe $Splash) -Icon (Get-SplashIcon $Exe) `
                -StateFile (Join-Path $env:LOCALAPPDATA 'victory\preload-last.txt')
        }
        # (Split-Path -LiteralPath with -Parent: no such parameter set in Windows PowerShell 5.1.)
        $preloadArgs = @('preload', [IO.Path]::GetDirectoryName($Exe))
        if ($PreloadAll) { $preloadArgs += '--all' }
        & $victory @preloadArgs 2>&1 | ForEach-Object {
            $line = "$_"; $writer.WriteLine("# preload: $line"); Update-PreloadWindow $preloadWindow $line; $line
        }
        $code = $LASTEXITCODE
        $minutes = ((Get-Date) - $began).TotalMinutes
        $how = if ($preloadWindow -and $preloadWindow.Skipped) { 'skipped (what it did is kept)' } elseif ($code -eq 0) { 'done' } else { "ended with code $code" }
        $skipped = $preloadWindow -and $preloadWindow.Skipped
        # The game starts only after a whole preload or a skip asked for in its window: a preload that was
        # stopped or failed (its process killed, a crash) starts nothing, so no game runs beside a preload
        # started again.
        $go = $skipped -or $code -eq 0
        $said = 'Preload {0} after {1:N1} min. {2}' -f $how, $minutes, $(if ($go) { 'Starting the game.' } else { 'The game is not started; start again to go on where it stopped.' })
        $writer.WriteLine("# $said"); Write-Host $said
        Complete-PreloadWindow $preloadWindow ('Preload {0} after {1:N1} min.' -f $how, $minutes) ($code -eq 0)
        if (-not $go) { $global:LASTEXITCODE = if ($code) { $code } else { 1 }; return }
    }
    # DLSS Enabler (winmm.dll beside vivid.exe) stays off in a process with a console window or console output,
    # so the layer runs without a window and its output comes through a pipe.
    $env:VFG_BIN = $victory; $env:VFG_EXE = $Exe
    $psi = [Diagnostics.ProcessStartInfo]::new('cmd.exe', ('/d /s /c ""%VFG_BIN%" run "%VFG_EXE%" --console {0} --execute 2>&1"' -f $console))
    $psi.UseShellExecute = $false; $psi.CreateNoWindow = $true; $psi.RedirectStandardOutput = $true
    $psi.StandardOutputEncoding = [Text.UTF8Encoding]::new($false); $psi.WorkingDirectory = $repo
    $p = [Diagnostics.Process]::Start($psi)
    while ($null -ne ($line = $p.StandardOutput.ReadLine())) { $writer.WriteLine($line); $line }
    $p.WaitForExit()
    # How vivid.exe ended, in the log: a run that stops without an error line (2026-12-06, RX 6750 XT) says here
    # whether it crashed (0xC0000005 an access violation, 0xC0000409 a fast fail, 0xC0000374 heap corruption) or quit.
    $writer.WriteLine(('# vivid.exe exited with code {0} (0x{0:X8}) at {1:HH:mm:ss}' -f $p.ExitCode, (Get-Date)))
    $global:LASTEXITCODE = $p.ExitCode
}
finally { Pop-Location; $writer.Dispose(); Close-PreloadWindow $preloadWindow }
# What `victory run` returned: a title that failed is a failed start for whoever called this script.
exit $LASTEXITCODE
