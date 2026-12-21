# Status

| Item | State |
| --- | --- |
| Repo config, lints, CI | CI green on `windows-latest` + Linux (fmt, clippy `-D warnings`, test, release build, deny, machete, actionlint, PSScriptAnalyzer) |
| Release workflow, local install script | written; **never run** |
| `engine` analysis (PE, unwind chunks, xrefs, RTTI, `LoadShaderDLL` resolver) | unit + integration tested against the real `materialsystem.dll` on Linux (static) |
| Windows modules (`CreateInterface`, `ShaderDLL004` object, `GModShade_Test` shader, entry) | type-checked and linted with `cfg(windows)` faked on Linux; **not built for Windows, not run** |
| Registration via `game_shader_dx9.dll` | **confirmed in game** (engine found `GModShade_Test`) |
| Draw path (vertex format `0x401`, snapshot state reset first) | **confirmed in game** on brushes and props (test material `gmodshade/test`), opaque and stable |
| Own `.vcs` shaders (`src/vcs.rs`, `src/shader_files.rs`, `addon/shaders/fxc`) | writer/reader unit-tested; **confirmed in game**: the engine loads the stored-block files, runs our vs_2_0/ps_2_0, and takes constants set from our code (brushes and props) |
| Lighting on props (`$gmodshade_lit 1`, `test_lit`): ambient cube + up to two local lights, `$flags2` vertex-lit bit, sRGB read/write | **confirmed in game**: reacts to light, independent of view angle, and a difference-mode screenshot against `VertexLitGeneric` (same texture, angle and position) showed no visible difference. Spot and directional lights, more than two lights, other lighting paths: not exercised |
| Flashlight pass (`src/flashlight.rs`, `gmodshade_flash_*20.vcs`): additive, depth-equal, cookie on sampler 0, base on sampler 1; engine asks via modulation flag 4 | **confirmed in game** on `test_lit` and `test_alphatest_lit` (matching `ref_stock_lit` and `ref_stock_alphatest`). Unshadowed (no depth texture), per-pixel N.L, lit materials only; attenuation is `const + linear/d + quad/d^2` as the stock shader, a first version with the wrong formula was invisible |
| Run-time loading through `LoadShaderDLL`; startup log lines | untested / not seen (startup `Msg` output may be lost before the console exists) |

Static findings and the open questions: `reverse-engineering/shader-registration.md`.

## Next

1. Material-flag state (`src/flag_state.rs`) is **confirmed in game** for `$ignorez`, `$nocull` and `$wireframe` (the other bits are implemented from the same routine but not exercised); `$color2` (VMT tint), `$additive`, `$translucent` blending and the entity's colour and alpha
   (`SetColor`, which the engine writes into `$color`/`$alpha` on props) are **confirmed in game**
   (`src/shader.rs`, blend table in `src/flag_state.rs`); `$alphatest` (state set from the flag and `$alphatestreference`, as the stock helper does) is implemented with test materials, confirmed in game (hard cut, references 0.1 and 0.9 cut differently, off is opaque; the test texture needed the EIGHTBITALPHA flag); more parameters are open.
2. Lighting: props are done as above. Open: check spot/directional lights and the light count above two; then the other VMT parameters, skinning, world/lightmaps/displacements, decals. Flashlight: done and confirmed in game, without shadows (depth texture) as the open part. The lighting debugging ladder (`$gmodshade_lit` 2 to 22, the `test_lit_*` materials) can be removed once nothing needs it.
3. Lua API, reload/lifecycle.
4. Shader model 3.0 (`vs_3_0`/`ps_3_0`): unlit shader is 3.0 by default (`gmodshaders_shader_model`, 30 or 20), engine accepts it; with 30 selected no 2.0 shader is loaded, so lit materials draw unlit and take no flashlight pass until their 3.0 port; the port waits on the stock `i0` light-count mechanism is understood (`reverse-engineering/shader-model-3.md`); earlier note: everything generated so far is `vs_2_0`/`ps_2_0`. Check which models the stock `.vcs` files use, whether the engine accepts a 3.0 token from our `.vcs` files, and whether it is needed for local lights (more instructions and constants, dynamic flow control). Do this once the 2.0 lighting is accurate, or earlier if local lights do not fit in 2.0.

## Shader model 3.0 status (2026-12-19)

- Default `gmodshaders_shader_model 30` (20 = old 2.0 path; no 2.0 file is loaded under 30).
- 3.0 unlit works in game.
- 3.0 lit (`rep i0` loop) and flashlight shaders are written and pushed (fd6ccfe). In game (2026-12-20) the 3.0 flashlight pass runs and lights, but the flashlight is dimmer than it should be on `test_lit`; the user reports this is not a regression from the 3.0 port (the 2.0 path is dim too). Cause not found: suspects are the stock colour scale at PS c28 (we pass the colour unscaled) and the sRGB read of the cookie. Debug switches `gmodshaders_flashlight_scale` and `gmodshaders_skip_cookie_srgb` (pushed, untested) are there to find which.
- The debug ladder is 2.0-only.
- Next: test 3.0 lit/flashlight in game (more than 2 lights, spot).
- Not done: flashlight shadows (depth texture) and alpha-to-coverage.

## Plans

- Replicate water with this module.
- Waterleveler may use it optionally (not discussed in the Waterleveler chat).