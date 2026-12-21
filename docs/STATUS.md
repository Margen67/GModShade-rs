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
2. Lighting: props are done as above. Open: check spot/directional lights and the light count above two; then the other VMT parameters, skinning, world/lightmaps/displacements, decals. Flashlight: done and confirmed in game, without shadows (depth texture) as the open part.
3. Lua API, reload/lifecycle.
4. Shader model 3.0 (`vs_3_0`/`ps_3_0`): done; shader models below 3.0, the 2.0 lighting debugging ladder, `gmodshaders_shader_model`, `gmodshaders_skip_reset`, `gmodshaders_lit_vs_test` and `gmodshaders_lit_ps_test` were removed (2026-12-21). See `reverse-engineering/shader-model-3.md`.

## Shader model 3.0 status (2026-12-21)

- Only 3.0 shaders exist; there is no 2.0 path.
- 3.0 unlit, lit and flashlight run in game.
- Flashlight brightness (open): on `test_lit` the flashlight is dimmer than stock, and it depends on `mat_hdr_level` (user, 2026-12-20): with `gmodshaders_flashlight_scale 5` it was "pretty close" at the user's default level; at `mat_hdr_level 0` it is too dark; at `mat_hdr_level 2` it is slightly too bright (scale 0.7 to 0.8 is closer, and `gmodshaders_skip_srgb 1` is closer but the wrong colour); `gmodshaders_skip_cookie_srgb 1` does not match. We do not read the engine's tone-mapping scale or HDR level anywhere, so the same colour is used at every level; the stock setter scales the colour. Needs: where the stock code gets that scale (the dynamic API's tone-mapping scale getter, vtable slot not yet found), then use it for PS c28 (and check whether the lit pass needs it too).
- Next: test 3.0 lit/flashlight in game (more than 2 lights, spot).
- Not done: flashlight shadows (depth texture) and alpha-to-coverage.

## Plans

- Replicate water with this module.
- Waterleveler may use it optionally (not discussed in the Waterleveler chat).