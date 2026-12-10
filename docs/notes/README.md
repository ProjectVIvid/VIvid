# Working notes

Notes from tuning this port on one PC (Ryzen 7 7700, Radeon RX 6750 XT 12 GB, 32 GB RAM), kept beside
the code they explain. They describe measurements and findings; nothing here is needed to build or run.

| File | What it holds |
|---|---|
| `CLAUDE-HANDOFF.md`, `CLAUDE-PROMPT.txt` | The hand-over between sessions on the two PCs: setup, what was tried, what was kept |
| `PORT-ANALYSIS-2026-12-05.md` | A comparison of the other ports' approaches |
| `SECOND-PC-SETUP.md` | Moving the build to the second PC |
| `gpu-passes/` | Radeon GPU Profiler captures read pass by pass, and the scripts that rank the passes |

## Folder layout on the PC

```
<root>\
├─ LNX-victory\   this repository
├─ VIctoryData\   VICTORY_HOME: shader cache, logs, saves, bindings.ini (never committed)
├─ research\      frame recordings, shader dumps, other ports' sources, test scripts (never committed)
└─ game\          the game's own files (never committed; see docs/asset-policy.md)
```

`Play-VIctory.cmd` finds `VIctoryData` and `game` beside this folder (`..\VIctoryData`, `..\game`), and
the launcher looks for `..\VIctoryData` beside its own folder, so the three can move together.
