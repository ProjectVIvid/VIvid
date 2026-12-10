# LNX VIctory: how the port works, where the time goes, and how it compares (2026-12-05)

## How a frame runs

1. **The game's own code runs natively.** The Xbox executable is x86-64, so the game's CPU work (simulation,
   streaming, building its command lists) runs at full PC speed. The port replaces the console's system DLLs
   (`victory-hle`: memory, files, DirectStorage, input, audio) with PC versions.
2. **Graphics calls are translated.** The game records Xbox D3D12.X command lists; `victory-gpu` re-records
   them as PC D3D12 lists, with shaders translated from the console's compiled RDNA2 code to DXIL
   (`victory-shader`, ~26,000 shaders, cached).
3. **Unified memory is emulated.** On the console the CPU and GPU share one memory. Here the game writes
   graphics data with plain CPU stores into PC RAM, so before every submission (~18 a frame) the port must:
   - ask Windows which pages were written (`GetWriteWatch`, ~4-5 ms a frame);
   - copy and compare changed buffer ranges into its copies and send the changes to the card ("refreshes",
     ~9-13 ms; ~7,000 a frame, ~85% found unchanged);
   - after the card runs, find what shaders wrote (hash + ~340 compare passes a frame) and copy it back
     into game memory so the game's CPU sees it (the "relay" thread, off the critical path);
   - mirror the descriptor records the game writes as raw bytes (~10 ms on another thread).
   All of that runs on **one submitting thread**, which is the bottleneck on the Ryzen 5 3600 (48-56 ms a frame).
4. **The card** does the game's own work: 28-32 ms a frame on an RTX 3070 at Series S + DLSS Performance.
   Our own GPU work is only ~1.5 ms of that.

## What other ports do (an outside test lab, 1440p upscaled to 4K, RT off, tester medians)

| Port | Approach | Median | Fast cards |
|---|---|---|---|
| VIctory-xmem (Linux, AMD only) | patched RADV driver maps the game's memory straight into the GPU: no copies | 20.8 | RX 9070 XT 25, 7900 XTX 25.4, **RX 6750 XT 18** |
| Darner (Windows) | copy-based, like ours | 18 | RTX 4090 25.5, RX 9070 XT 25 |
| ReVIctory (Windows, AMD-first) | copy-based | 16 | RX 9070 XT 20.7, RX 6750 XT 6 |
| foxhound (this port's base) | copy-based | 14 | RTX 3070 13 |

**The key fact:** every port, including the one with *no* unified-memory copying, tops out around
**25 fps even on an RTX 4090 / RX 9070 XT / 7900 XTX**. A 4090 is ~3x a 3070, so that ceiling is not the
card. It is per-frame CPU work in the shared VIctory core (translation, submission, synchronisation), which
every fork inherits. Nobody has broken through it yet, so 30+ at those settings isn't currently achievable
by anyone.

## Where this port stands now

Today's changes on the 3600 / 3070 (Series S, DLSS Performance, 1440p output):

- memory-class copy-back on: steady 15.0-15.5 -> 16.6-18.5 fps, submitting thread -6 ms;
- save load 18-19 s -> 14 s, start 42 s -> 6 s when nothing changed.

Estimate for the Ryzen 7 7700 / RX 6750 XT / 32 GB at Series S settings: the submitting thread scales with
single-core speed (~1.6x) and stops paging, so ~25-30 ms; the card ~30 ms. **About 28-33 fps: 30 is
reachable at Series S, but "stable 30 with no dips" is at the edge**, and dense scenes will dip.
60 fps is out of reach on that hardware for any port.

## Opportunities, ranked by expected value

1. **Already done and pending checks on the 7700:** memory-class copy-back (look for visual faults),
   Resizable BAR candidates (`VICTORY_WC_BAR`, `VICTORY_WINDOWS_BAR_MB`), `tune-rig.ps1`, a 30 fps cap
   once uncapped steady fps is 34+.
2. **Linux + VIctory-xmem on the 7700 (the owner's call; a different project and OS).** It is the only port
   that removes the unified-memory copying entirely, it targets AMD cards like the RX 6750 XT, and it leads
   the board. The one 6750 XT figure (18 fps, 3 reports, heavier lab settings) isn't better than what we
   expect here, so it is not clearly worth a Linux install for 30 fps.
3. **The shared core ceiling (big work, not started):** split the submitting thread's per-submission work
   across threads (today one thread prepares ~18 submissions a frame in order; `VICTORY_SUBMIT_SPLIT` moves
   only the send and was measured flat). Weeks of work with high risk of rare glitches. Not for before Sunday.
4. **Things measured and found not worth it (don't repeat):** ring pull (~1 ms), `SEND_BAR`,
   more pipeline workers, `SUBMIT_CORE_CLEAR`, `RELAY=2`, `WIDE_NESTED`, `WIDE_TEXTURE_READ`.
