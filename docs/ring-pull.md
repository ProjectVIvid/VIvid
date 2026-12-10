# Ring pull: the card takes the title's constants ring itself (design, 2026-12-04)

Goal: take the refresh of the title's 174 MB buffer at `0xb10000` (its ring of constants, which
skinning passes also write) off the submitting thread. Switch: `VICTORY_RING_PULL` (off unless set).

## Why

Bench `scripts/bench-unattended.ps1` (save's opening scene, Ryzen 5 3600 / RTX 3070, Series S):

| | steady fps | submitting thread |
|---|---|---|
| as is (two runs) | 15.9, 14.2 | 50.9, 50.5 ms |
| that copy never refreshed (`VICTORY_SKIP_REFRESH_AT=b10000`, picture wrong) | 20.8, 22.6 | 43.2, 39.0 ms |

`VICTORY_REFRESH_TELL=1`: steady play refreshes ~24 MB a frame over ~1,400 copies; ~12 MB of it
(8-9 refreshes) is this one buffer. Upstream (`docs/PLAN.md`): shaders reading it in place over
the bus (`VICTORY_PORT_CONSTANTS`) 2.6 fps; writing it through the BAR (`VICTORY_WC_BAR`) slower;
`VICTORY_SUBMIT_SPLIT` no gain. The CPU path is already AVX2 and multi-threaded.

## How the CPU path works today (facts from the code)

- `Shadow::update` -> `update_ranges` (copies around ranges shaders write, `pending`) ->
  `update_free`: `watch::writes` gives the pages written since their last copy -> `copy_stale`
  -> `take_all` -> `take` per run.
- `take` for a carded copy with `changes_only` (shaders store undeclared into it: `keep_stores`)
  or `send_changed()`: each 4 KiB page of title memory is read (`copy_mapped`), compared dword by
  dword with the CPU side `self.data` (`word_runs_and_update`, AVX2), the CPU side updated, and the
  differing dword runs marked: `changed_runs` (snapshots) and `card_changed_runs` (`card.dirty`,
  later sent up by `send_up` / `Host::card_take` / `card_record` from an upload buffer into
  `shadow.buffer`, then re-hashed: `VICTORY_CARD_REHASH_RUNS`).
- The CPU side is the **reference** for landing: after a flight the card copy is hashed and
  compared (`card_pass`), differing pieces are fetched, and `land.rs` / `safecopy::merge` compares
  the fetched bytes with what the card held (the CPU side) to find the dwords shaders wrote, which
  go into title memory. `take_landed` / `land_echo` keep a landing's own bytes from being sent back.

## Design (simpler form, chosen first)

The CPU keeps its side current with a plain copy of the written pages (`copy`: no dword compare,
no runs, no send), so landing is unchanged. The card does the rest: for the same pages a compute
pass compares title memory (read through the placed buffer) with `gref` and writes the dwords
that differ into `gref` and `shadow.buffer`; then the ranges are re-hashed as sends are. A dword
that changed between the CPU's copy and the pass is newer on the card than in the CPU side; if a
piece holding it is fetched for landing, the merge puts that same (current) value into title
memory, which is harmless unless the title rewrote it again within the landing's latency (the
ring wraps in about 14 frames). Later, if the CPU copy is measurable, try leaving it out.

## Design (full form, if the simpler one is not enough)

1. **Source.** Our own view of the buffer's section run(s), opened as a host heap
   (`inplace::SectionView`, `OpenExistingHeapFromAddress1`, as `port.rs` does), one placed buffer
   per run. The ring is two runs in swapped order (`0xb10000`+27 MB = section offset `0x9e00000`;
   `0x2610000`+147 MB = offset 0): a range is split at the run boundary.
2. **GPU reference.** A buffer on the card the size of the copy (`gref`), made equal to the CPU
   side once, at the switch-on.
3. **Pull pass**, at the submission's prelude where sends are recorded: for the pages
   `watch::writes` found written (the CPU still asks; it does not read the bytes), a compute pass
   reads title memory through the placed buffer, and for every dword where title != `gref`
   writes it to `gref` and to `shadow.buffer`. Then the same re-hash the sends get.
4. **Landing** of a pulled copy uses `gref`'s piece as the reference: the fetch takes it beside
   the card's piece, and the merge compares against it. Dwords landed are written into `gref` too
   (an upload of the landed runs), so the next pull does not send them back.
5. The CPU side of a pulled copy is not kept current: anything else that reads it for this copy
   must be found and pointed at title memory or `gref` (to audit: snapshots, `placed_copy`,
   `card_held`, upcheck, card steps' reads).

## Validation

- Unit tests for the range split and the pass's recording on the software adapter where possible.
- `VICTORY_RING_PULL=check`: both paths; the CPU path's result stays in charge, and the GPU's
  `gref` is compared with the CPU side every N frames (log the differing dwords).
- Bench A/B with `scripts/bench-unattended.ps1`, then the owner plays (faces, skinning, flicker).

## Measured: where the ring's cost is (2026-12-04, `VICTORY_TIME_REFRESH_AT=b10000`)

The ring's own CPU refresh (write-watch asking, page copies, dword compare, runs) is 4.1-6.3 ms a
frame for 10-13 MB in 22-32 refreshes (2.5 GB/s; spikes of 30-140 ms under paging). The sends of
all copies are ~2 ms a frame (`VICTORY_SEND_OWN` line). Yet leaving the ring out gained ~10 ms of
the submitting thread and ~20 ms of the frame: the rest is downstream (compare passes, fetches and
landing of the ring's pieces, the submitting thread's waits for fetches, memory bandwidth).
So a GPU-side diff alone removes only part of it; the CPU's exact reference (`held`) stays.

## Status

- [x] Ceiling measured (above).
- [ ] 1 source heap  - [ ] 2 gref  - [ ] 3 pull pass  - [ ] 4 landing  - [ ] 5 audit  - [ ] check mode

## Step 1, the refresh passes (2026-12-04)

Timeline (`VICTORY_TIMELINE`, diagnostics build): the refreshes in front of a submission run as one
pass on the kept threads, and a pass lasted as long as its longest piece far more often than not
(62 ms of passes in 19, 44.5 ms of them their longest piece): one texture read and hashed whole
(up to 11.7 ms), or one big copy's refresh (up to 5.8 ms; its 256 KiB parts run on one thread,
since a pass inside a pass ran inline).

Tried, both kept as opt-in switches, off by default:
- `VICTORY_WIDE_NESTED=1`: a pass inside a pass offers its pieces to the kept threads that ran out of
  their own. 42 in-run A/B phases: 144 pieces a frame offered, 31 done by others, frame times the
  same. A first version let the pass's caller take offered pieces too and crashed (a texture's
  refresh begun inside one on the same thread); `a_pass_caller_never_runs_pieces_others_offered`.
- `VICTORY_WIDE_TEXTURE_READ=1`: a big texture's read and hash in 1 MiB pieces. No difference.

Likely why: on this 16 GB PC (18.6 GB committed) the long pieces are page faults more than work,
and spreading faults over threads does not make the disk faster. Worth trying again on the
Ryzen 7 7700 / 32 GB, where nothing pages.

Profile for that PC (`play-nvidia.ps1`, Radeon with 24 GB or more): `VICTORY_SUBMIT_CORE_ALONE=1`,
`VICTORY_WAIT_SPIN=500`, measured +5 % on an 8-core Ryzen (cores.rs) and set before only for 16 GB.

## Where the 40 % came from (2026-12-04, evening): not from the ring's refresh

Leaving the ring unrefreshed (`VICTORY_SKIP_REFRESH_AT`) changed what the title renders, not only
what we copy. Its constants feed the title's GPU-driven culling and skinning; frozen, they made it
draw a third less (bench ringA2 against ringB2, per frame, steady play):

| | refreshed | frozen |
|---|---|---|
| indirect mesh groups asked | 3,953 | 802 |
| the title's lists | 275 | 170 |
| card time of the title's lists | 29.9 ms | 11.8 ms |
| landed (shader writes put into title memory) | 3.1 MB | 0.5 MB |
| sent up to copies on the card | 13.4 MB | 3.5 MB |

So the "ceiling" was a smaller frame, not a cheaper refresh.

What the ring's own refresh costs, measured fairly: `VICTORY_PULL_PROBE_AT=b10000` keeps the
CPU side current by a plain copy and sends nothing of it (what a pull by the card would leave the
CPU), with the title rendering as much as before (mesh groups 9.6k against 10-11k, card time the
same). Alternate release runs: steady 14.9 / 15.2 fps as is, 15.5 with the probe; submitting thread
54.3 / 54.5 ms as is, 53.4 with it. About 1 ms: the ring already sends only the dwords the title
changed (`keep_stores`), 0.6 MB a frame.

Decision: the ring pull is not built. It could save about 1 ms of a 54 ms submitting thread.
