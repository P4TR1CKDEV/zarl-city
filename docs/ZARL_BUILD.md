# ZARL CITY | Graphite

For 0.8.0-1 see the [preview test guide](PREVIEW_080.md).

[GitHub releases](https://github.com/P4TR1CKDEV/zarl-city/releases) · [Support ZARL on Ko-fi](https://ko-fi.com/zarlcity)

Use Updates in the sidebar to check for a newer stable release. The app verifies the ZIP checksum, build IDs and launcher version before installation. On first run, it imports previous launcher settings if available. Keep your original data and cache folders.

Start ZARL CITY.exe. In Settings, open Folders and select the directory containing
`game_scarlett_master.exe`. The game is not included. Keep the engine and
its sibling runtime and shader directories together.

After setup, select **Graphics profiles** on Play to open Utilities. Start with **Lite RTGI**
and compare it with **Full RT** after restarting the game. Both use Series S,
1920 × 1080, DLSS or FSR Quality, full texture detail, VSync and 100% draw distance,
crowds and traffic. The profiles disable Ray Reconstruction, neural rendering
and Frame Warp. The two FSR 2× versions enable generated frames. Undo restores
the last profile change while the Utilities view remains open.

Lite keeps hardware ray intersection testing for the full scene. It skips
secondary position copies for updatable geometry. The existing lighting
shaders use their missing-position path for those hits. Non-updatable geometry
is a proxy for static surfaces. There is no room classifier or new bounce
shader. A 256 MiB position pool leaves 16 MiB for instance tables, with
256 KiB mapping chunks when sparse resources are supported. The original
512 MiB pool was already sparse. Halving its virtual size does not guarantee
256 MiB of physical savings. Check the expanded F9 panel for RT positions
and allocation misses. Switch to Full RT if shadows or reflections change.

The engine uses adaptive streaming and compilation limits. The preset selects
six recording workers, 16 MiB texture blocks, compact staging and a 1536 MiB
available RAM threshold for shadow copies. This threshold is not a hard
memory limit. The engine may reduce distant mip detail under pressure.
The profiles enable 32 MiB card heaps, lazy pipeline preparation with prior
draw replay, asynchronous audio and helper-list batching. Direct ReBAR
uploads are an optional comparison because the base project's six-core
measurements favored the parallel upload path. The engine checks hardware
support before using direct uploads.

F9 cycles between compact, expanded and hidden. F10 opens the settings
inspector. Use Q and E to switch pages. Set `ZARL_OVERLAY_THEME=classic`
for the old layout. On a GPU removal, reset or hang exit code, the launcher
disables frame generation for the next Play session without changing the
saved setting. A repeated GPU failure arms recovery again.

## Reusing shaders and pipelines on Windows

At startup, ZARL CITY checks the configured cache for shader and pipeline files.
For the default location, the launcher also checks previous VODKA settings,
the roaming cache and common portable install folders. It prefers caches with
both types and samples filenames to estimate which has more entries. A custom
location stays selected. The launcher uses one directory in place and does
not merge, move or clear caches.

Choose **Use cache** during initial setup, or **Play** on an existing install.
**Cache detected** means the launcher recognized cache entries. The engine
checks individual shader keys, file integrity and driver acceptance on use.
A new GPU, driver or graphics configuration can still require compilation.
**Prepare & play** remains available for an optional complete scan.

Starting with 0.7.8, detecting a cache enables **Lazy Pipeline Compilation**
once. Play still prepares essential pipelines and defers other graphics work
until needed. This can cause a hitch on first use. Turn the setting off if
you prefer a full warm-up.

**Pipeline queue** starts at zero for each batch. The counters below it cover
the whole session. **Loaded** counts accepted pipeline blobs, **Skipped**
counts work avoided and **Built without cache** counts pipelines created
without a usable blob. If the last number keeps climbing on repeat launches,
use **Copy diagnostics** after Play to capture the latest cache statistics.

If the cache is in an unusual location, select the parent of `shaders` and
`pipelines` under **Settings → Folders → Shader Cache Directory**.
Install the required runtimes on each PC separately.

## Checking texture stability

Try the same interior, nighttime waterfront and dense drive after warming
the cache. Use F9 for performance and F10 for settings. Compare real FPS,
frametimes, memory pressure and visible flashes at the same locations.
For a controlled comparison, set `ZARL_ZERO_DISCARDS=0` in Utilities and
restart the game. Remove that line to restore the fix. A log message
containing `initialized a discarded shared texture` confirms the first use
when info logging is enabled. No desktop recording or input automation is needed.

Run `./scripts/session-summary.ps1` from PowerShell after playing for a
numeric report from the entire mobile-run.log. Blank fields indicate absent
telemetry. Loading screens count toward the hitch total. Sampled peaks can
miss short spikes. The report excludes raw lines and personal paths.

## Source and limitations

This build extends the local ZARL CITY port of skuza-oss/vodka v0.7.6.
The shared texture initialization adapts GPL code and techniques from
[DarlingLucia v2.4.19](https://github.com/Praisser/DarlingLucia/blob/v2.4.19/crates/larp-gpu/src/barriers.rs)
and [yotikz v2.13](https://github.com/Kosko4578/yotikz/blob/v2.13/crates/yotikz-gpu/src/barriers.rs).
The negative watch lookup cache adapts the generation check from
[DarlingLucia watch.rs](https://github.com/Praisser/DarlingLucia/blob/v2.4.19/crates/larp-gpu/src/watch.rs).
Use `LARP_WATCH_FAST_FILTER=0` to compare without this optimization.
The source for Victory Bogdy v2.4.0 was unavailable. Its local main archive
describes an older snapshot. Existing engine fixes include pressure-aware
streaming, shader bytecode shedding, shared pipeline requests, depth-twin
barriers and VSync handling. This release preserves the shader compiler.
Changing RT mode can change which startup manifest is selected.

This is a selective integration. In particular, merging all direct queue groups
would remove intermediate signals used for GPU writes in this base. The engine
keeps those boundaries. A new cross-key PSO cache, PGO training, a full port
of every fork feature and live comparison on the target machine are outstanding.

The discard fix uses one reusable 2 MiB source for eligible single-plane
shared color textures on graphics lists. Depth, multisample, split transitions
and ambiguous overlapping transitions are excluded. It cannot address all
possible causes of flicker. Never delete shader caches to test this change.

## Testing on another PC

1. Extract the entire ZIP to a writable folder. Keep all files together.
   This Windows x64 build targets Skylake with AVX2. Use a compatible
   processor, a current DirectX 12 GPU driver and the WebView2 runtime.
2. Open ZARL CITY.exe and verify the engine path under Settings > Folders
   points to zarl.exe inside the extracted folder. Select the local game
   folder. Do not copy another computer's GPU cache.
3. On an RTX card, start with Graphics profiles > Full RT, with FG off.
   On a non-RTX card, change DLSS to FSR or XeSS in Settings after applying
   each profile. Leave direct ReBAR uploads unchecked for the first run.
4. Prepare the shaders. Run the route once to warm the cache, then measure
   the same two minutes of play. Include a dark interior, a drive with
   traffic, and reflections near water. Repeat after selecting Lite RTGI
   and restarting the game. Compare rendered FPS before enabling FSR 2x.
5. After each session, keep a copy of the relevant log before the next
   launch. The session summary script reads the default mobile-run.log.
   If the log is elsewhere, pass its path with -Log. Share only the summary
   and relevant error lines, removing personal paths.

### Results to send

- Build: Graphite
- CPU, GPU, VRAM, RAM, driver version and output resolution
- Profile, upscaler, frame generation, ReBAR option, cold or warm run
- Rendered FPS, 1% low, VRAM, RAM and RT position misses from F9
- Location and time of day of any flicker, its color and whether it
  happens standing still, moving the camera or driving
- Hitch count and any GPU reset code


