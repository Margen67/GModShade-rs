# GModShade-rs notes

## Plans

- Replicate water with this module.
- Waterleveler may use it optionally (not discussed in the Waterleveler chat).

## Status (2026-12-19)

- Default `gmodshaders_shader_model 30` (20 = old 2.0 path; no 2.0 file is loaded under 30).
- 3.0 unlit works in game.
- 3.0 lit (`rep i0` loop) and flashlight shaders are written and pushed (fd6ccfe), but NOT yet run in game.
- The debug ladder is 2.0-only.

## Next

1. Test 3.0 lit/flashlight in game (more than 2 lights, spot).
2. Remaining VMT params.
3. Skinning.
4. World/lightmaps/displacements.
5. Decals.
6. Lua API.
7. Reload/lifecycle.

Not done: flashlight shadows (depth texture) and alpha-to-coverage.
