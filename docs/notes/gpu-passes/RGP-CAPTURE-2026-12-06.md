# Radeon GPU Profiler capture, RX 6750 XT (2026-12-06 23:17)

Capture: `<RGP profiles>\victory-20261206-231713728.rgp`
(210 MB; RGP 2.7.1.13, Radeon Developer Panel 3.5.1.13, default settings, victory.exe, a busy outdoor scene).
Profile in use: the AMD block of `scripts\play-nvidia.ps1` as of commit b869f08.

## What RGP says

- Verdict on its frame: **"The application is CPU bound."** GPU idle 42.94 % of the frame.
- The recorded "frame" (between two presents RGP saw) is 91 ms and holds **two title frames**: the same work
  repeats (events 2512 / 9312, 739 / 7576, 890 / 7724, 3273 / 10070, about 6,800 events apart).
- Per title frame (~45 ms during the capture): **~31 ms of GPU work** (matches the card meter's 33-36 ms) and
  **~12-14 ms with the GPU idle at the frame's start**, waiting for the first submission.
- **Barriers: 0.38 % of the frame.** Not a cost.
- Wavefront occupancy while working: mostly **25-50 %**, compute-dominated.

## The shaders: register pressure and spilling

| pipeline (API PSO hash) | time over 2 frames | share | VGPRs | spill | occupancy |
|---|---:|---:|---:|---|---|
| 0x34929B6C29ED0B45 (Dispatch(1020,1,1) indirect: the GI gather, CS_Gather_Classified_*) | 8.28 ms | 9.1 % | 256 | **yes** | 4 / 16 |
| 0x701B80B6EABF2018 (Dispatch(920,1,1), 32x1x1 groups, 1 KiB LDS) | 2.62 ms | 2.9 % | 256 | **yes** | 4 / 16 |
| 0xAB5806B8042F784B (Dispatch(10,8,1)) | 2.43 ms | 2.7 % | 128 | no | 8 / 16 |
| 0x39DB38A61F66ADE3 (Dispatch(240,135,1), 1920x1080 threads) | 2.29 ms | 2.5 % | 106 | no | 9 / 16 |
| 0x00D3D3B720C6D1B6 | 1.86 ms | 2.0 % | 256 | **yes** | 4 / 16 |

- About 50 mesh-shader pipelines (shown as VS/GS/PS) also spill, with a stage at 256 VGPRs (VGPR range 30-256).
- Several unused compute pipelines in the capture also sit at 256 VGPRs.
- Every wave is wave32 on the host (the translator splits console wave64 programs over two host waves where it
  can, `crates\victory-shader\src\emit\lds.rs`; that does not double per-lane registers).
- Likely cause (not proven): values the console keeps in scalar registers end up in vector registers after
  translation, so programs that fit on the console need more than 256 VGPRs per lane here and spill to scratch.
  RDNA 2 has the smaller register file of the RDNA generations, so it is hit harder than the RX 7900 XTX that
  `docs\findings.md` was measured on.

## What follows

1. CPU side (code in `victory-gpu`, allowed): the ~12-14 ms of GPU idle at each frame's start is the submitting
   thread and the title's own CPU work. The audits' candidates: heap-record reads at 4 KiB parts instead of
   64 KiB pages (`descriptor.rs`, `watch.rs`), landing lists on the helper thread (`host.rs` `land`).
2. GPU side: register pressure of translated shaders. That is `crates\victory-shader`, which the handoff says not
   to edit (its source is the shader cache's key: every change retranslates all ~26,000 shaders). Needs the
   owner's decision; a large and risky piece of work.
