# GModShade-rs

Native custom material shaders for Garry's Mod, as a Rust binary module.

**Status: early proof of concept. Shader registration and drawing a textured test material on brushes and props are confirmed in game; everything else is untested or not written.**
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

- Shader `GModShade_Test`. **Confirmed in game (user report):** the engine loads `game_shader_dx9.dll` at start-up
  and finds the shader (`No render states in shader "GModShade_Test"` was printed by the engine itself, from the
  first build that drew nothing).
- Its draw path (declares a vertex format, takes a snapshot, binds `$basetexture`, draws) using the game's own
  compiled `g_premultiplied` shaders. **Written, not yet tested in game.**
- The signature-free resolver for the engine's `LoadShaderDLL` (tested against the real `materialsystem.dll`
  statically; the run-time loading path has not been exercised in game).

Not implemented: own HLSL/VCS, lighting, decals, Lua API, VMT parameters. Nothing is documented as working until it has
been tested.

## Installation (developer builds)

Run `build.ps1` (builds with Rust nightly and `target-cpu=native`, then installs to the default Steam
folder; pass `-GmodDir` otherwise). Release 7z archives from CI unpack into the `garrysmod` folder. The addon is installed as `addons/gmodshade-rs` (an older `addons/gmodshade` folder is left alone; remove it yourself once migrated, or two copies of the materials are mounted).

## Quick test: `gmodshaders_test`

On `gm_construct` (singleplayer or as superadmin), run `gmodshaders_test` in the console. It teleports you to
`-162 -912 -79.97` looking along `0 -90 0`, removes the cubes of an earlier run and spawns a frozen
`prop_physics` cube per `materials/gmodshade/*.vmt` from x 563 to x -867 (y -1655, z -48), each with its
material set and its name drawn below it (z -90, point filtered, not antialiased). On other maps it only prints
that it works on `gm_construct` only. Related console variables: `gmodshaders_test_model` (server, the cube
model), `gmodshaders_test_text_vertical` (1 reads the labels top to bottom so neighbours do not overlap, 0 draws them
horizontally) and `gmodshaders_test_text_height` (-90). **Not tested in game yet**: the label orientation is
calculated, not verified; if the text is mirrored or edge-on, tell me what you see.

## Debugging console variables

These replace the former `GMODSHADE_*` environment variables. They are client console variables created by
the addon's Lua; the native module cannot register engine console variables itself (that needs engine
interfaces that have not been analysed), so the Lua writes every value to
`garrysmod/data/gmodshade-rs_settings.txt` whenever one changes and the module re-reads that file (twice a second
at most). The ones marked *reload* only apply to materials that are (re)built, so the addon runs
`mat_reloadallmaterials` half a second after a change (**untested whether that command exists and does what is
needed**; if not, change level or `retry`). The module logs `debug variables: none set (all defaults)` or
`WARNING: debug variables changed from their defaults: ...` whenever the state changes.

| Variable | Default | Effect |
| --- | --- | --- |
| `gmodshaders_light_scale` | `1` | multiplier on the lit shader's lighting, live |
| `gmodshaders_skip_ambient_cube` | `0` | do not upload the ambient cube, live |
| `gmodshaders_flashlight_scale` | `1` | extra multiplier on the flashlight colour on top of the stock scale; 1 follows the stock shaders, live |
| `gmodshaders_skip_cookie_srgb` | `0` | read the flashlight cookie as linear, not sRGB, *reload* |
| `gmodshaders_skip_srgb` | `0` | no sRGB read/write on lit materials, *reload* |
| `gmodshaders_skip_vertex_lit` | `0` | do not mark lit materials vertex lit, *reload* |
| `gmodshaders_vertex_format` | empty | hexadecimal vertex format override, *reload* |
| `gmodshaders_debug_materials` | `0` | enable the light-count diagnostic `test_lit_count` (`$gmodshade_lit` 23); `gmodshaders_test` skips it otherwise, *reload* |

## Testing the proof of concept

The console splits commands at `;`, so each line below is a single command.

1. Install, start Garry's Mod (`dev`, 64-bit). Optional: `lua_run_cl require("gmodshade")` prints a banner in the console.
2. Check registration: `lua_run_cl print(Material("gmodshade/test"):GetShader(), Material("gmodshade/test"):IsError())`
   Expected: `GModShade_Test false` (and no `No render states` line / `Wireframe`).
3. Check drawing: spawn a prop, look at it, then run (needs a local or singleplayer game):
   `lua_run player.GetByID(1):GetEyeTrace().Entity:SetMaterial("gmodshade/test")`
   Console should print `InitShaderInstance ran...` and `DrawElements: ...` lines (first few only). (Debugging aid: the console variable `gmodshaders_vertex_format`, hexadecimal, overrides the vertex format flags; see the table above.) Expected: the prop is drawn with `dev/dev_measuregeneric01`, unchanged in colour (the shader multiplies it by `$color` and `$alpha`, both default to 1; the earlier blue-cast demo is gone). If the engine cannot find or load the shader files it prints `Couldn't load vertex shader gmodshade_test_vs30` (or `pixel`), please send that line. A crash or a missing/black prop is also useful to hear about.
4. Please report the console output either way.

Material flags (`$ignorez`, `$nocull`, `$wireframe`) are applied the way the stock shaders do.
Three extra materials test them; apply each the same way and compare with `gmodshade/test`:

- `gmodshade/test_ignorez`: the prop should show through walls and other props in front of it.
- `gmodshade/test_nocull`: a prop's inside faces should be visible (look into an open barrel).
- `gmodshade/test_wireframe`: the prop should draw as lines.

`$color2`, `$translucent`, `$additive` and the entity's colour and alpha are used:

On a prop the engine writes the entity's render colour and alpha into `$color` and `$alpha`
(a value written in the VMT is replaced), so the VMT tint is `$color2`. A first run showed `$color`
and `$alpha` reading exactly 1 although the VMT set other values; the explanation above is the
working one and the console line `material vars:` lets it be checked.

- `gmodshade/test_color2` (`$color2 "[0.2 1 0.2]"`): the grey grid should look green on props and
  brushes.
- `gmodshade/test_additive` (`$additive 1`): the grid should add light to what is behind it.
- `gmodshade/test_alpha` (`$translucent 1`): apply it to a prop, then run
  `lua_run player.GetByID(1):GetEyeTrace().Entity:SetRenderMode(RENDERMODE_TRANSCOLOR)` and
  `lua_run player.GetByID(1):GetEyeTrace().Entity:SetColor(Color(255, 255, 255, 128))`: the prop
  should become half see-through.
- Entity colour: with `gmodshade/test` applied,
  `lua_run player.GetByID(1):GetEyeTrace().Entity:SetColor(Color(255, 60, 60))` should tint the
  prop red.

If `gmodshade/test` itself now draws black or too dark, `$color`'s default is not being applied;
please say so.

### Debug variables

The module logs, at start-up, `debug variables: none set (all defaults)` or
`WARNING: debug variables changed from their defaults: ...` listing every `gmodshaders_*`
debugging console variable that is not at its default. Check that line before trusting a test.

### Lighting (confirmed in game)

`$gmodshade_lit 1` materials (`gmodshade/test_lit`) use the `vs_3_0`/`ps_3_0` lit shaders: the ambient cube plus the
engine's local lights (a `rep i0` loop), texture times lighting times `gmodshaders_light_scale` (default 1.0, standing in
for the stock `c30.x`), with sRGB read and write on, as the stock lit shaders do. `gmodshade/test_lit` against
`gmodshade/ref_stock_lit` (`VertexLitGeneric`, same texture) showed no visible difference in a
difference-mode comparison. See `docs/reverse-engineering/shader-registration.md` for what it took.

### `$alphatest` (confirmed in game)

`$alphatest` is bit 8 of `$flags`; the engine's own stock helper switches the shadow-state alpha
test on from that bit and, when `$alphatestreference` is above zero, sets the function to
greater-or-equal with it (read from `stdshader_dx9.dll`; `IShaderShadow` slots 17 and 18 from
`shaderapidx9.dll`). The module now does the same, and declares `$alphatestreference` (float,
default 0). The pixel shaders keep the texture's alpha in the output alpha, which is what the test
reads. The texture `gmodshade/alphatest_test` is generated by `cargo run --example gen_textures`: the top half has
an alpha gradient (0 at the left to 255 at the right, blue), the bottom half a hard-edged disc
(orange). It is a hand-written VTF 7.2 (BGRA8888, one mip level); if a material below shows the
engine's error texture instead, tell me, the file format is the first suspect.

Materials (apply them to a prop with `SetMaterial`, or to a brush):

- `gmodshade/test_alphatest_off`: no `$alphatest`; the whole square is solid (control).
- `gmodshade/test_alphatest`: reference 0.5; the left half of the gradient and the area outside
  the disc should be cut away, with hard edges, and the cut edge of the gradient should sit near
  the middle.
- `gmodshade/test_alphatest_0_1` and `gmodshade/test_alphatest_0_9`: the cut edge of the gradient
  moves to the left (0.1) and to the right (0.9).
- `gmodshade/test_alphatest_lit`: the same with the lit shader (`$gmodshade_lit 1`).
- `gmodshade/ref_stock_alphatest`: `VertexLitGeneric` with the same texture and `$alphatest 1` and
  `$alphatestreference 0.5`; compare it with `test_alphatest_lit` at the same angle and position
  (a difference-mode screenshot like the lighting one).

## Flashlight (confirmed in game, unshadowed)

Lit materials (`$gmodshade_lit 1`) get a flashlight pass: the engine is told to request it (modulation flag 4 while the flashlight is on), and we draw additively with `gmodshade_flash_vs30`/`ps30` using the engine's flashlight state. It is **unshadowed** (no depth texture), so the light passes through objects.

To test: run `gmodshaders_test`, then `impulse 100` near the cubes and compare `test_lit` with `ref_stock_lit`. Paste the console lines containing `pass with modulation flags` and `flashlight pass:`.

## Shader model 3.0

Every shader is `vs_3_0`/`ps_3_0` (shader models below 3.0 are no longer supported). See `docs/reverse-engineering/shader-model-3.md`.

### Light count register test (`test_lit_count`, untested)

With `gmodshaders_debug_materials 1`, `gmodshaders_test` also spawns `test_lit_count`. Its `vs_3_0` loops `i0` times and colours the cube `(i0/4, 0, 1)`: blue means `i0` is 0, more red means more iterations. Stand with the cube lit by 0, 1 and 2 lights (for example with and without the flashlight/extra lights) and report the colour. Blue everywhere means the engine does not set `i0` for our draws.

## Building

Rust nightly (see `rust-toolchain.toml`). `cargo build --release --locked`. CI/release builds use the default
baseline `x86-64` target (no `target-cpu`); the local script uses `native`. See [docs/development.md](../docs/development.md).

## Known limitations / troubleshooting

- The shader reuses stock `g_premultiplied` shaders; it has no HLSL of its own yet.
- Run-time loading assumes the DLL is installed in `GAMEBIN`; unverified in game.
- No unloading: the engine keeps pointers into the shader DLL, so it is never unloaded.

## Licence

AGPL-3.0-or-later, see [LICENSE](../LICENSE). No Valve or EGSM code is included.
