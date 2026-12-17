# ZARL CITY implementation and verification

Base: `skuza-oss/vodka` tag `v0.7.6`, peeled commit
`0f331e0875b1fec4acfb663a098a4d4bd7bc0fdc` (verified 2026-12-16).
The Windows build and verification ran from this source tree.

## Source audit

| Requested source | Pinned revision | Initial state |
| --- | --- | --- |
| VODKA #971, weedeater-png | 8d32e556706c8cfd1a1d411b1f45cc8ec0011e64 | Partial local port; missing texheap FFI wrappers caused compilation errors |
| VODKA #1119, ilovetoscam | c29090f6a9a64db4ea4d8f95e80a8fb837136cf5 | Local changes in host and wait test support |
| VODKA #786, victorportelada | fec63b4fab0777e319fc80630447dfee21b7f3be | Local thin-list changes |
| VODKA #1247, startRED | d3a3e5353a60039e80a16400715f8d1b5a0e6551 | Local sessionwatch module and integration |
| VODKA #1099, ilovetoscam | a6fb08c12610c7c9b9b899841045f967c45bb493 | Local sampler changes |
| VODKA #575, rison1337 | bd169975c7b42768ba1e72dd9546d187198ade17 | Local DLSS/sharpen/input changes |
| VODKA #1093, jfmmm | c2ea2ab2a107abdaf65d73329f787ce300da0cbb | Local map cursor changes |
| VODKA #1036 | ed8c9a6dd3ffa5e9ee71c95d0bb708ee2cae4666 | Adapted in the launcher settings, validation and process environment |
| Victory Bogdy v2.4.0 | Unverified | Local archive describes V2.4.0; the GitHub tag and the cited port revisions could not be confirmed |

All eight PRs were open and unmerged when queried. Their numeric IDs do not
establish that they were authored after v0.7.6.

Already in the base: refusal yield (pager.rs credits LarpCity #6659), DXIL
shedding with disk-byte validation and reload tests, 16 MiB texture block
override, compile worker RAM/commit limits, three F9 modes and memory graphs.

## Graphite on Windows

The Windows package pairs the ZARL CITY launcher with zarl.exe. The launcher
uses app.zarl.city and imports existing paths on first run. Keep the original
save and cache directories. The cache compatibility tests cover disk formats,
pipeline keys, translation inputs and shader replacements.

Graphite includes the experimental Lite RTGI profile, a new launcher layout,
the Z icon and GitHub release checks. See [the build guide](ZARL_BUILD.md)
for hardware settings and limitations. Actual FPS, texture stability and cache
reuse still need gameplay tests on the target PC.
