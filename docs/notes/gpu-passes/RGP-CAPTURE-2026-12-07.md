# Radeon GPU Profiler capture after the translator port (2026-12-07 20:08)

Capture: `<RGP profiles>\victory-20261207-200813707.rgp` (131 MB;
"Collect counters" off; a busy outdoor scene). Build: commit 4760fa9 (VICTORY_LOOP_EXIT and VICTORY_JOIN_EDGES on,
VICTORY_WIDE_THREADS=10, VICTORY_DIFF_AVX2 on). Compare `RGP-CAPTURE-2026-12-06.md`.

## Summary

- RGP's verdict: still **CPU bound**. The recorded stretch: 61.6 ms (16.2 Hz between presents RGP saw), **GPU idle
  57 %** (43 % the day before). If it again holds two title frames, ~31 ms a frame against ~45.
- Barriers and the rest: not looked at again (0.38 % the day before).

## Register pressure: what the port changed

| | 2026-12-06 (old translator) | 2026-12-07 (LOOP_EXIT, JOIN_EDGES) |
|---|---|---|
| GI gather (`Dispatch(790|1020,1,1) [indirect]`, CS_Gather_Classified_*) | 256 VGPRs, spills, 4 / 16 waves, ~4.1 ms each | **256 VGPRs, spills, 4 / 16 waves**, ~3.4 ms each (0xB5B147FE4F76814D, 0x4C3CF5CB91DD7F96) |
| `Dispatch(920,1,1)` (0x701B80B6EABF2018 the day before) | 256 VGPRs, spills, 1.3 ms | not among the pipelines that spill |
| Mesh pipelines (VS/GS/PS) that spill | ~50, 0.6-1.4 ms each over two frames | **8**, ~0.35 ms each; the costliest mesh pipelines 64-128 VGPRs, no spill |
| Other compute that spills | 0x00D3D3B720C6D1B6 1.9 ms | 0xACF93F4C19838A18 0.22 ms, small ones |

## Next on the GPU side

The GI gather is the one big pass that still spills (about 11 % of the card's time in this capture). LOOP_EXIT's
exit caps (`lower.rs` `find_exit_caps`) did not reach it: likely its loops' exit branch is one the whole wave takes
together (`st.wide`, which the caps leave out), or no branch out of the loop dominates every latch. Next step: dump
its translation (`VICTORY_EMIT_DUMP`, the gather's shader hashes from `gpu-passes\names.csv`, CS_Gather_Classified_*)
and see which loop keeps the abort return.
