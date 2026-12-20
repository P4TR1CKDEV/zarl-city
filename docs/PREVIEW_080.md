# ZARL CITY 0.8.0-2 | Windows test build

Older launchers need Preview 2 installed once. Keep the stable folder intact and extract the preview into a separate directory. The GitHub ZIP contains zarl-launcher.exe and zarl.exe. Use System → Components if the new folder needs runtimes. The full local portable ZIP uses ZARL CITY.exe.

The preview stores launcher preferences in a preview-080 subfolder of the usual configuration directory. First launch imports the previous settings if available and selects the adjacent zarl.exe. Game data, saves and game settings can still be shared. Back up saves and record your graphics settings before applying profiles. To go back, close the preview and launch your original stable copy. Do not clear the shader cache.

## Updates and local compilation

Open **Updates → Update channel** at the top right. Stable is the default. Choose Preview to check GitHub for numbered Windows prereleases. The selection persists on this PC. Checks run on startup and immediately on channel change. When an update is offered, review the version and approve installation. If the release changes before installation, check again.

Stable tracks future stable versions. It does not roll back a newer build automatically. **Other versions** is for explicit stable rollback. Returning to an old launcher such as 0.7.8 removes the selector in that copy, so keep a separate preview folder.

Open **Play → Build shaders** after setup. The first launch of Preview 2 switches to a new compiled-cache-v1 directory within the preview configuration folder and resets preparation to Full. No old cache files are copied or removed. The launcher reuses its own compatible results on later launches. **Utilities → Shader storage** shows the directory and lets you inspect file counts. Settings → Folders lets you choose a different location. Hardware-specific pipelines can still build as new scenes load.

## Hardware recommendation

Open Utilities and choose **Apply recommended**. This is opt-in. On an 8 GiB card with 16 GiB system RAM the starting limits are 7168 MiB of GPU budget, a 2048 MiB free RAM threshold and five or six subrender workers depending on logical processor count. These are engine targets. Driver allocations and system memory consumption can exceed them. The DXGI budget and the existing streaming controller can reduce usable memory further.

Lite RTGI keeps its default 256 MiB position pool. For controlled comparisons, LARP_RT_POSITIONS_MB now works in Lite over 128–384 MiB. Compare position refusals and lighting against Full RT. Smaller pools can lose geometry detail. Selecting a profile resets manual pool overrides. NVIDIA uses DLSS Quality and other detected vendors use FSR Quality. Use the non-generated preset first and confirm frame generation is off in settings.

## Compare two runs

1. Open Play, allow the cache to warm and enter the world. F9 cycles compact, full and hidden. F10 opens the control center. Use its Bench tab or press Ctrl+F9 in gameplay.
2. Drive the same route for 60 seconds. Press Shift+F9 when a texture flashes. Ctrl+F9 stops early. A marker records the next sampled frame and memory state. It does not capture images. The recording includes pauses and menus during the window.
3. Open Benchmark and click Refresh. Repeat the route with the same resolution, weather, camera, driver and settings. Compare rendered FPS, 1% low and frames over 50 ms. The preceding run may have different settings. A low needs 100 samples. The recording stops at 60 seconds or 60,000 frame intervals. A run holds up to 128 markers.
4. Expand **Cache, memory and markers** and use **Copy report**. Include the GPU, driver, profile and location separately. Cache counts, RT refusals, streaming block evictions and discard initialization counts cover the process. The pool reading is a snapshot. Warm block evictions do not count individual textures. A discard initialization is a protective action, not proof of a visible flash.
5. Quit normally. Open Benchmark and refresh to see the last Play summary. It uses available log windows and may include loading screens. Its hitch threshold is 250 ms. Game RAM in that summary differs from whole-system RAM in manual captures. Local files are under %APPDATA%/app.zarl.city/benchmarks and sessions. The launcher displays the last twelve manual reports. No automatic upload.

The experimental pipeline scheduler allows one worker to keep draining speculative work after a long frame or under memory pressure. Requested and compute jobs bypass the extra delay. Set ZARL_WARM_PACING=0 in Utilities and restart for a comparison. The persistent cache formats and shader package remain unchanged. Drivers can reject cached blobs.

## Source review and limits

The [PengVIn source](https://radicle.network/nodes/iris.radicle.network/rad%3Az2K8fticzSEZb5PF9YDFk2GHY3V3b) at bd66bedcb0c35edd55cee7e90a3a0a9e207dce47 targets Linux with AMD RDNA 2–4 and emphasizes RDNA 4. Its warm/pacing.rs uses frame timing to defer background work. Its benchmark-session contract separates local results from the client. ZARL implements these ideas independently using the Windows worker queue and rendered-frame sampler. Neither the Vulkan backend nor the reported performance transfers directly to this build.

Reviewed [upstream 0.8.0](https://github.com/skuza-oss/vodka/releases/tag/v0.8.0), [DarlingLucia 2.4.20](https://github.com/Praisser/DarlingLucia/releases/tag/v2.4.20) and [Yotikz 3.1](https://github.com/Kosko4578/yotikz/releases/tag/v3.1). ZARL already floors elastic shrinkage at rounded live usage. Shader translation changes, queue merging and cross-key cache sharing remain outside this preview. GitHub returned HTTP 451 for Victory Bogdy. See ZARL_BUILD.md for prior integrations.

For future profile-guided optimization, scripts/preview-pgo.ps1 checks for llvm-profdata and supports Instrument and Optimize modes in a separate target directory. This developer workflow needs matching LLVM tools and representative gameplay samples from the same revision. The published binary is a normal optimized build. Performance gains and flicker fixes need paired gameplay measurements.
