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

1. Run `scripts/install-local.ps1` on the real machine.
2. Identify the render-state calls the stock shader makes (see RE notes) and set blending/constants explicitly.
3. Extract the `.vcs` format; verify `IShaderShadow`/`IShaderDynamicAPI` slots; own shaders.
