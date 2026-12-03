# Status (WIP)

Done: repo config (Cargo, lints, rustfmt, deny, build.rs), platform-independent `engine` analysis
(PE image, unwind chunks, xref scan, RTTI, `ShaderSystem002` -> `LoadShaderDLL` resolver). Type-checks on host.
Not done: Windows-only modules referenced by `lib.rs` (`entry`, `log`, `shader`, `shader_dll`), integration tests against
real DLLs, CI workflows, `scripts/` local install script, README, addon VMT. Nothing tested in game.
Findings: `reverse-engineering/shader-registration.md`.
