# GModShade-rs

Native custom material shaders for Garry's Mod, as a Rust binary module.

**Status: early proof of concept. Nothing in this repository has been tested in game yet.**
See [docs/STATUS.md](../docs/STATUS.md) for exactly what exists and what has been verified.

## Supported platforms

Windows x86-64 only, and only the `dev` branch of Garry's Mod. No 32-bit, other operating
systems, `x86-64` beta branch or historical builds, and none are planned.

## How it works (verified by static analysis only)

The engine's material system loads `game_shader_dx<N>.dll` and `game_shader_generic_garrysmod.dll`
from the `GAMEBIN` path at start-up and registers the shaders they list. GModShade-rs is such a shader
DLL, so no hook, patch or offset is involved. As a fallback the Lua binary module can ask the engine to
load it at run time, through a function located by RTTI and string references instead of an address.
Details and evidence: [docs/reverse-engineering/shader-registration.md](../docs/reverse-engineering/shader-registration.md).

## Currently implemented

- One shader, `GModShade_Test`, that registers and draws nothing (milestone: registration only).
- The signature-free resolver for the engine's `LoadShaderDLL` (tested against the real
  `materialsystem.dll`, not against a running game).

Not implemented: drawing, HLSL/VCS, lighting, decals, Lua API, VMT parameters. Nothing is documented as
working until it has been tested.

## Installation (developer builds)

Run `scripts/install-local.ps1` (builds with Rust nightly and `target-cpu=native`, then installs to the default Steam
folder; pass `-GmodDir` otherwise). Release zips from CI unpack into the `garrysmod` folder.

## Testing the proof of concept

1. Install, start Garry's Mod (`dev` branch, 64-bit), open the console. You should see `[GModShade-rs <hash>] shader DLL connected`.
2. In a map, run this single line (the console splits commands at `;`, so it must not contain one):
   `lua_run_cl print(Material("gmodshade/test"):GetShader(), Material("gmodshade/test"):IsError())`
   Expected: `GModShade_Test false`. If the console refuses `lua_run_cl`, run `sv_allowcslua 1` first (it needs a local/singleplayer game or `sv_cheats`).
3. Please report the console output either way.

## Building

Rust nightly (see `rust-toolchain.toml`). `cargo build --release --locked`. CI/release builds use a portable
`x86-64-v2` target; the local script uses `native`. See [docs/development.md](../docs/development.md).

## Known limitations / troubleshooting

- The shader draws nothing yet.
- Run-time loading assumes the DLL is installed in `GAMEBIN`; unverified in game.
- No unloading: the engine keeps pointers into the shader DLL, so it is never unloaded.

## Licence

AGPL-3.0-or-later, see [LICENSE](../LICENSE). No Valve or EGSM code is included.
