# GModShade-rs

Rust module: native custom material shaders for Garry's Mod (win64 dev branch) via D3D9. Replaces abandoned EGSM. Status/next steps: `docs/STATUS.md`.

## Requirements

- Rust nightly, 2024 edition, Cargo-only. AGPL-3.0-or-later.
- Shaders go through the engine's D3D9 material system. D3D9 only (DX12/shaderapidx12-gmod is not a target); test on stock DX9.
- Minimal hooks; signature/RTTI discovery; no hardcoded offsets.
- No Valve/EGSM code or proprietary binaries in the repo.

## Conventions

- Cvars/commands: `gmodshaders_` prefix. Addon: `addons/gmodshade-rs`. README: `.github/README.md`.
- `gmodshaders_test` spawns a cube per material on gm_construct.
- Light-count diagnostic (`$gmodshade_lit` 23) is behind `gmodshaders_debug_materials` (off by default).
- Reverse-engineering docs: `docs/reverse-engineering/`. `docs/STATUS.md` has the plan.

## CI and builds

- CI: 7z artifact (`-mx9 -bb3`), baseline x86-64. Release workflow is separate, locked `Cargo.lock`.
- Local `build.ps1` uses `target-cpu=native`; CI and release must not.
- GitHub Actions: omit default `shell:`; reference actions by default branch, not tag; use `|-` for multiline `run`; Windows jobs: `POWERSHELL_TELEMETRY_OPTOUT: 1`.

## Workflow

- The user tests in game and pastes console output/screenshots. Give in-game test steps for anything needing testing.
- Never claim untested things work; report compile, unit, static and in-game results separately.
- Never invent signatures, offsets or vtable indices.
- Log any debug variable changed from its default.
- If a needed file isn't provided, stop and ask; never assume its contents.