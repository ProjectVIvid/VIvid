# The game's own GPU passes on the RX 6750 XT, by name (2026-12-06)

Source: the card meter lines of the two gameplay runs (`victory-nvidia-20261206-183952.log` and
`victory-nvidia-20261206-185411.log`), only the heavy windows where the game's lists took 25 ms or more (33
windows, mean 31.5 ms of card time a frame). Names come from the port's own `known-shaders.bin` (the log's
16-hex number is the first 8 bytes of each shader's BLAKE3; `shader_names.py` builds `names.csv`;
`rank_passes.py` does the ranking). Read-only; the game folder was not opened.

The card meter times **batches** (host command lists), not single shaders, so each row is a batch labelled by
its first two shaders. Leaving one shader out (`VICTORY_LEAVE_OUT=<hash>`) removes only its share of the batch.

| ms a frame | batch (first shaders) | what it is | can it go? |
|---:|---|---|---|
| 4.90 | `CS_Gather_Classified_8` / `_15` (98 pipelines) | global illumination: the lighting gather, one shader per tile class (0-17+) | no: it is the scene's lighting |
| 2.41 | `CS_IrradianceCache_GenerateSchedulerDispatchArgs` / `CS_RayBudgeting_Cull_RayBinning` | global illumination: irradiance cache, ray budget | no |
| 2.20 | `CS_BatchCullMeshlets` / `CS_BatchCullInitArgs` | culling: decides what is drawn | no: removing it costs more |
| 1.68 | `CS_FinalGather` / `CS_ScreenProbes_TemporalResolve_ReflectiveCaustics` | global illumination final gather, caustics | no (caustics part: maybe, needs a per-shader time) |
| 1.45 | unnamed pixel shaders (180 pipelines) | material or decal draws | no |
| 1.35 | `CS_GenerateShadowMasks_HairOnly` / `CS_DenoiseShadowMaskLDSPacked` | shadow masks for hair, denoise | candidate: hair self-shadowing would go |
| 1.26 | `CS_MainBlur` / `CS_TAA2_Resolve` | post blur (depth of field or motion blur), anti-aliasing | `CS_MainBlur` candidate; TAA must stay |
| 1.10 | `CS_IrradianceCache_IntegrateIrradianceSH` / `CS_SpatialFilterAlpha` | global illumination | no |
| 0.65 | `CS_LightMap_NoAmbient` | light map | no |
| 0.58 | `CS_ResetCellGridCountBuffer` / `CS_MergeQuads` | grid bookkeeping | no |
| 0.56 | `CS_GenerateDiffusionHierarchy_Upscale` / `CS_ReconstructSurfaces` | diffusion (the heat-haze family; heat haze itself is already left out) | maybe, after checking |
| 0.46 | `CS_SSSDilateHalf_MipMaps` / `CS_HorizonVehicleLightCulling` | skin subsurface scattering, vehicle lights | skin would look plastic: unlikely |
| 0.44 | `CS_CloudDensityField` / `CS_CloudMap` | clouds | no: the sky would change |

The rows above add to about 19 ms; the rest of the 31.5 ms is many small batches.

## What this says

- **About 10 ms of the 31.5 is the game's global illumination** (gather, irradiance cache, final gather). It
  is the lighting itself: there is no free cut there. `Gather_Classified_0..17` are per-tile-class versions,
  not quality levels, so there is no cheaper one to swap in.
- **Candidates worth one supervised run each**, all small (well under 1.3 ms each, since each shares its
  batch with other work): `CS_MainBlur` (if it is depth of field or motion blur), the hair-only shadow masks,
  the caustics resolve, the diffusion upscale. Expected total if all were acceptable: about 1-3 ms a frame.
- **Before spending runs on them:** a per-shader time (which part of each batch each shader takes) would show
  whether any is worth it. That needs either a diagnostics build or a small change to the card meter.
