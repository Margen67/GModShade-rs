# GModShade-rs

Rust module for native custom material shaders in Garry's Mod (win64 dev branch) via D3D9. Replaces EGSM (abandoned). Current status and next steps are in `docs/STATUS.md`.

## Requirements

- Rust nightly, 2024 edition, Cargo-only.
- License: AGPL-3.0-or-later.
- Native shaders go through the engine's D3D9 material system.
- Minimal hooks; signature/RTTI discovery; no hardcoded offsets.
- No Valve/EGSM code or proprietary binaries in the repo.
- D3D9 only. DX12 (Akabenko/shaderapidx12-gmod) is not a target; its author plans their own custom shaders. Test on stock DX9.

## Conventions

- Cvars/commands use the `gmodshaders_` prefix.
- Addon lives at `addons/gmodshade-rs`.
- `gmodshaders_test` spawns a cube per material on gm_construct.
- The lighting debug ladder is behind `gmodshaders_debug_materials` (off by default).
- README is `.github/README.md`.
- Reverse-engineering docs are separate: `docs/reverse-engineering/`. `docs/STATUS.md` holds the plan, including SM3.0 at the end.

## CI and builds

- CI produces a 7z artifact (`-mx9 -bb3`), baseline x86-64.
- The release workflow is separate and uses a locked `Cargo.lock`.
- Local `build.ps1` must use `target-cpu=native`; CI and release must not.

## Workflow

- The user tests in game and pastes console output/screenshots.
- Never claim untested things work. Report compile, unit, static, and in-game results separately.
- Never invent signatures, offsets, or vtable indices.
- Give in-game test steps for anything that needs testing.
- Log any debug variable changed from its default.
- If a file is needed and not provided, stop and ask for it. Never assume what is in a file you don't have.