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
| Run-time loading through `LoadShaderDLL`; startup log lines | untested / not seen (startup `Msg` output may be lost before the console exists) |

Static findings and the open questions: `reverse-engineering/shader-registration.md`.

## Next

1. Material-flag state (`src/flag_state.rs`) is **confirmed in game** for `$ignorez`, `$nocull` and `$wireframe` (the other bits are implemented from the same routine but not exercised); `$color2` (VMT tint), `$additive`, `$translucent` blending and the entity's colour and alpha
   (`SetColor`, which the engine writes into `$color`/`$alpha` on props) are **confirmed in game**
   (`src/shader.rs`, blend table in `src/flag_state.rs`); `$alphatest` and more parameters are open.
2. Lighting: ambient cube vertex shader written (`test_lit`), awaiting in-game result; then local lights, then skinning, world/lightmaps, decals, flashlights.
3. Lua API, reload/lifecycle.
4. Shader model 3.0 (`vs_3_0`/`ps_3_0`): not mentioned anywhere yet; everything generated so far is `vs_2_0`/`ps_2_0`. Check which models the stock `.vcs` files use, whether the engine accepts a 3.0 token from our `.vcs` files, and whether it is needed for local lights (more instructions and constants, dynamic flow control). Do this once the 2.0 lighting is accurate, or earlier if local lights do not fit in 2.0.
