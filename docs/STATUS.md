# Status

| Item | State |
| --- | --- |
| Repo config, lints, CI, release workflow, local install script | written; workflows and script **never run** |
| `engine` analysis (PE, unwind chunks, xrefs, RTTI, `LoadShaderDLL` resolver) | unit + integration tested against the real `materialsystem.dll` on Linux (static) |
| Windows modules (`CreateInterface`, `ShaderDLL004` object, `GModShade_Test` shader, entry) | type-checked and linted with `cfg(windows)` faked on Linux; **not built for Windows, not run** |
| In-game behaviour | **untested** |

Static findings and the open questions: `reverse-engineering/shader-registration.md`.

## Next

1. Run CI; fix whatever the real Windows build finds.
2. In-game test of the proof of concept (steps in the README).
3. Extract the `.vcs` format; verify `IShaderShadow`/`IShaderDynamicAPI` slots; draw geometry.
4. Needed from the user: `filesystem_stdio.dll` (how `LoadModule` resolves path IDs) for the run-time loading path.
