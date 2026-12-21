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
| `gmodshaders_flashlight_scale` | `1` | multiplier on the flashlight colour in the flashlight pass, live |
| `gmodshaders_skip_cookie_srgb` | `0` | read the flashlight cookie as linear, not sRGB, *reload* |
| `gmodshaders_skip_srgb` | `0` | no sRGB read/write on lit materials, *reload* |
| `gmodshaders_skip_vertex_lit` | `0` | do not mark lit materials vertex lit, *reload* |
| `gmodshaders_skip_reset` | `0` | skip the snapshot state reset, *reload* |
| `gmodshaders_vertex_format` | empty | hexadecimal vertex format override, *reload* |
| `gmodshaders_lit_vs_test` | `0` | lit materials use the test vertex shader, *reload* |
| `gmodshaders_lit_ps_test` | `0` | lit materials use the test pixel shader, *reload* |
| `gmodshaders_shader_model` | `30` | shader model of the unlit shader (`test`, `test_additive`, ...): `30` is `vs_3_0`/`ps_3_0`, `20` the original `vs_2_0`/`ps_2_0`; with `30` lit materials use the 3.0 lit shader (a `rep i0` light loop) and a 3.0 flashlight pass; the debugging ladder draws unlit (no 2.0 shader file is loaded), *reload* |
| `gmodshaders_debug_materials` | `0` | enable the lighting debugging ladder (`test_lit_*`, `$gmodshade_lit` 2 to 19, 21, 22); without it those levels draw as `test_lit` and `gmodshaders_test` skips them, *reload* |

## Testing the proof of concept

The console splits commands at `;`, so each line below is a single command.

1. Install, start Garry's Mod (`dev`, 64-bit). Optional: `lua_run_cl require("gmodshade")` prints a banner in the console.
2. Check registration: `lua_run_cl print(Material("gmodshade/test"):GetShader(), Material("gmodshade/test"):IsError())`
   Expected: `GModShade_Test false` (and no `No render states` line / `Wireframe`).
3. Check drawing: spawn a prop, look at it, then run (needs a local or singleplayer game):
   `lua_run player.GetByID(1):GetEyeTrace().Entity:SetMaterial("gmodshade/test")`
   Console should print `InitShaderInstance ran...` and `DrawElements: ...` lines (first few only). (Debugging aids: setting the console variable `gmodshaders_skip_reset 1` skips the snapshot-state reset the stock shaders do, which brings back the see-through look; the console variable `gmodshaders_vertex_format`, hexadecimal, overrides the vertex format flags the test shader declares; see the table above.) Expected: the prop is drawn with `dev/dev_measuregeneric01`, unchanged in colour (the shader multiplies it by `$color` and `$alpha`, both default to 1; the earlier blue-cast demo is gone). If the engine cannot find or load the shader files it prints `Couldn't load vertex shader gmodshade_test_vs20` (or `pixel`), please send that line. A crash or a missing/black prop is also useful to hear about.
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

### Lighting (first attempt, untested in game)

`gmodshade/test_lit` sets `$gmodshade_lit 1`: the vertex format gains a normal (`0x403`) and a
hand-written vertex shader evaluates the engine's ambient cube (constants `c21..c26`) in the
normal's world-space direction (model matrix rows `c58..c60`). Both register ranges come from the
constant tables of the shipped lit shaders; **that the engine fills them for our draws is not yet
verified.** Apply it to a prop (`material "gmodshade/test_lit"`, then stand in a bright area and
a dark one, and look at sides facing different directions).

Please report one of: lit shading that follows the world lighting (good); a uniformly black prop
(the constants are not filled, or the matrix rows are not); or a uniformly bright/unshaded prop
(constants zero-normal). The console line `DrawElements: snapshot pass` shows the vertex format.

First run: the engine printed `Failed to create shader` and drew nothing, so Direct3D rejected one
of the two lit shaders. To find which, set the console variable `gmodshaders_lit_vs_test 1` (lit pixel
shader + test vertex shader) or `gmodshaders_lit_ps_test 1` (the reverse); the run without the
error names the stage that was good.

Result of that bisect: the lit pixel shader is accepted, the lit **vertex** shader is rejected
(`gmodshaders_lit_vs_test 1` draws, always bright). To find the offending instruction there is a
ladder of truncated vertex shaders, each with its own material: `gmodshade/test_lit_s1` (reads
the first ambient-cube register), `_s2` (adds the world normal), `_s3` (adds n² and the sign
mask), `_s4` (adds one axis of the cube). Apply each to a prop and report which print
`Failed to create shader`. The ones that draw show their intermediate value as a colour (the
numbers are meaningless as lighting).

Ladder result so far: `_s1` and `_s2` drew; the earlier `_s3` (which then did `mul`, `sub` and
`slt` together) was rejected even after every temporary component was written first, so that was
not the cause. The ladder is now finer, one new instruction per stage after the world normal:

| material | adds | shows as colour |
| --- | --- | --- |
| `gmodshade/test_lit_s1` | reads `c21` | first ambient-cube register |
| `gmodshade/test_lit_s2` | `dp3` with the model matrix | world normal |
| `gmodshade/test_lit_s3` | `mul` | normal squared |
| `gmodshade/test_lit_s4` | `sub` | black (zero vector) |
| `gmodshade/test_lit_s5` | `slt` | 1 where the normal is negative |
| `gmodshade/test_lit_s7` | (shows register) | `c27`, the first light register |
| `gmodshade/test_lit_s8` | (shows register) | `c22`, the ambient cube's -X face |
| `gmodshade/test_lit_s6` | `mov`/`sub`/`mad`/`mul` with `c21..c26` | one axis of the cube |

Apply each to a prop and report which print `Failed to create shader`.

Result: `_s1` to `_s3` drew; `_s4` (`sub`) was rejected. The shipped shaders contain no `sub`
(the compiler writes `add` with a negated source), so the lit shaders now do the same; please
retest `_s4` to `_s6` and `gmodshade/test_lit`.

All lit stages now draw, but the result was black or flat. Earlier I called dynamic-API slot 45
thinking it loads the ambient cube; it actually uploads fog parameters, which was wrong. Lit
materials now call slot 46, which uploads the engine's ambient cube to `c21..c26` when it has
changed (set `gmodshaders_skip_ambient_cube 1` to skip it). Please retest `test_lit_s1`, `_s2` and `test_lit`
and say what *colour* each is (black, white, grey, tinted?) and whether `test_lit` now changes
with the lighting. The model matrix rows (`c58..c60`), used for the normal, are not yet known to
be filled.

### Debug variables

The module logs, at start-up, `debug variables: none set (all defaults)` or
`WARNING: debug variables changed from their defaults: ...` listing every `gmodshaders_*`
debugging console variable that is not at its default. Check that
line before trusting a test.

Lit materials also log `light state getter bytes ..., int getters ...` for their first draws:
what the engine itself reports about lighting for the draw, which tells whether it has set up
lights for our material at all. Please include those lines in the next report.

### Lighting accuracy check

The ambient cube now reacts to light, but the response to the prop's *angle* was wrong. To judge
it without guessing, spawn `models/hunter/blocks/cube1x1x1.mdl` in a bright spot and compare:

* `gmodshade/test_lit_s2` shows the world normal as colour: with correct world-space normals the
  +X face is red, +Y green, +Z (top) blue and the other three faces black, **whatever the camera
  angle**. Walk around it, then rotate it (`lua_run player.GetByID(1):GetEyeTrace().Entity:SetAngles(Angle(0,90,0))`
  and again with `Angle(90,0,0)`): the colours should stay on the same *world* directions, not move
  with the cube.
* `gmodshade/test_lit` against `gmodshade/test_lit_transposed` (the same shader rotating the normal
  by the transposed matrix). Tell me which one looks right when you rotate the cube.

Report what the `_s2` faces look like at angle 0 and after each rotation.

Result of that check (build 36c79f2): after rotating the cube, `test_lit_s2` showed *one flat
colour on every face* (cyan, then yellow), so the normal reaching the shader did not vary per
face. Raw-input diagnostics: `gmodshade/test_lit_raw_normal` shows the vertex normal itself as a
colour (faces should be coloured by direction: +X red, +Y green, +Z blue, others black), and
`gmodshade/test_lit_c58`, `_c59`, `_c60` show each model-matrix register as a colour. Please apply
all four to the cube (unrotated first, then rotated with `Angle(0,90,0)`) and describe each.

Cause found for the constant normal (user-confirmed: `test_lit_raw_normal` was white): with the
compression flag (`0x400`) in the vertex format the engine declares the normal as four unsigned
bytes, not three floats, so the shader read raw byte values. The lit shaders now decode the packed
normal first. Please apply `gmodshade/test_lit_decoded_normal` to the cube: each face should show
its model-space direction (+X red, +Y green, +Z blue, others black) and, unlike `test_lit_s2`,
this one must not change when you rotate the cube. Then `gmodshade/test_lit_s2` (world normal,
should now move with rotation) and `gmodshade/test_lit` in bright and dark places.

Latest: `test_lit_decoded_normal` and `test_lit_s2` (both early exits after the normal decode) are
still rejected by Direct3D while `test_lit` (the full shader) is accepted. Two new materials run the
*whole* shader but show an intermediate value at the end: `gmodshade/test_lit_full_decoded` (the
decoded model-space normal: +X red, +Y green, +Z blue on the cube, unchanged by rotation) and
`gmodshade/test_lit_full_world` (the world-space normal: should stay on the same world directions
when the cube is rotated). Also, `test_lit` was reported to change brightness with the player's
*view angle*, which would mean `c58..c60` hold a view-space matrix: stand still, apply
`gmodshade/test_lit_c58` and turn only the camera, and say whether its colour changes.

Result (build 1e1b5e1): **the normal decode works in game** (`test_lit_decoded_normal`: front green,
top blue, left red, the other faces black). Shaders that go on to rotate the normal by `c58..c60`
(`test_lit_s2`, `_full_decoded`, `_full_world`, and the full `test_lit`) are rejected by Direct3D;
a rejected shader leaves the draw on the fixed-function pipeline, which is probably what `test_lit`
has been showing (white or black, following the view angle). To find the instruction:
`gmodshade/test_lit_dp3_x` (decode, then only the first `dp3` with `c58`) and
`gmodshade/test_lit_dp3_all` (all three `dp3`, no normalise). Report which print `Failed to
create shader`.

Result (build 7200ee3): `test_lit_dp3_x` and `test_lit_dp3_all` are accepted, so decode plus all
three `dp3` rows is fine; `test_lit_s2` (which adds `nrm r0.xyz, r0`) is still rejected. The `nrm`
reads and writes the same register, which Direct3D probably refuses; the next build normalises
into a separate register. Re-test `test_lit_s2`, `test_lit_full_world` and `test_lit`.

Result (build c28f51a): **the full lit vertex shader is accepted** (`test_lit_s2`,
`_full_world`, `test_lit` all create; the `nrm` fix was right) and `test_lit` reacts to light but
is dark. Likely cause: the engine's ambient cube is linear while this shader writes straight to the
back buffer, so mid-tones come out too dark. The next build gamma-encodes the lighting (`pow` 1/2.2)
in the pixel shader before it multiplies the texture. Not yet checked in game. The light-state
getter reports one light in the scene; local lights (`c27..`) are still not evaluated.

Result (build 5bcc794): with the gamma encode `test_lit` is brighter but still dimmer than
`dev/graygrid` drawn unlit. That alone proves nothing: a lit prop should be darker than an unlit
texture. Compare against the stock shader on the same prop in the same spot with
`gmodshade/ref_stock_lit` (`VertexLitGeneric`, same texture), under the same light, and with the
cube rotated; any remaining gap there is lighting we do not yet evaluate (local lights: the
light-state getter reports 2 lights on some draws).

Result (build df760bb): `test_lit` is still dimmer than `gmodshade/ref_stock_lit`. Reading the stock
`vertexlit_and_unlit_generic` shaders (static, from the shipped `.vcs` files) shows two things our
lit shader does differently: the stock vertex shader writes the lighting to **texture coordinate**
`oT2` (not clamped to 0..1) while ours writes colour `oD0` (clamped), and the stock pixel shader
ends with `result.rgb *= c30.x`, which the CTAB names `cLightScale`; it has no gamma step at all.
Two new materials test this (not yet run in game):

- `gmodshade/test_lit_show_c30` (level 21): shows `c30.xyz / 2` as the colour, to see whether the
  engine fills c30 for our draws and with what (grey 50% means 1.0, white means 2.0 or more,
  black means nothing was put there).
- `gmodshade/test_lit_stock_scale` (level 20): the stock structure: lighting through `oT1`,
  texture * tint * lighting * `c30.x`, no gamma. Compare with `gmodshade/ref_stock_lit`.

The shipped shader set also includes `vs30`/`ps30` files (see `docs/STATUS.md`, item 4).

Result (build db5b425): `test_lit_show_c30` printed `Failed to create shader` (its pixel shader read
two constant registers in one instruction; fixed, so the white was meaningless). `test_lit_stock_scale`
was too dark, but not black, so `c30.x` is not zero. The stock vertex shader for a draw with one
light also evaluates that light (point, spot or directional, one formula selected by flags in
`c27..c31`, ten registers for two lights), and the light count the engine reports for our draws is 1,
so the next build evaluates up to two local lights the same way (read from the shipped `.vcs`,
static analysis only; whether the engine fills `c27..c36` for our draws is unverified):

- `gmodshade/test_lit_stock_scale` (level 20): ambient cube plus local lights, stock structure,
  one vertex shader per light count chosen at draw time. Compare with `gmodshade/ref_stock_lit`.
- `gmodshade/test_lit_lights_only` (level 22): the local lights only, no ambient cube. Black
  everywhere means the engine is not filling the light constants for our draws.
- `gmodshade/test_lit_show_c30` (level 21): `c30.xyz / 2` as the colour (grey is 1.0).

Result (build 8786391): `test_lit_lights_only` and `test_lit_stock_scale` change whenever you look
around, and `c30` shows as bright green, slightly blue, constantly. Reading the shader API: the
function that uploads the light constants (`c27` and up, five registers a light) is only reached
for a material whose `IsVertexLit()` is true, which the engine computes as bit 1 of `$flags2`. The
stock lit shaders set that bit; ours never did, so our draws read whatever the last stock draw left
in those registers, which changes with draw order (so with where you look). The next build sets
the bit on lit materials (console variable `gmodshaders_skip_vertex_lit` turns it off). Re-test
`test_lit_lights_only` (it should now depend on where the prop is, not on where you look, and
brighten near lights), `test_lit_stock_scale` against `ref_stock_lit`, and `test_lit`.
`c30` showed as bright green, slightly blue, and constant: that is a leftover value, not
something the engine sets for our draws (the stock shaders set it themselves), so the pixel
shader's `c30.x` scale cannot be trusted yet; where the stock shaders set it, and to what, is the
next thing to find.

Result (build 239d7eb): with the vertex-lit flag set, the lit materials no longer depend on the view
angle and react to light; `test_lit_stock_scale` is brighter than `test_lit`, which does not
brighten much beside a light (it has no local lights), and `test_lit_lights_only` looks worst.
Next build: `test_lit` (level 1) now uses the same shaders as level 20 (ambient cube, up to two
local lights, texture * lighting * scale); the scale comes from `c1` (set by the module on every
draw, default 1.0) because the engine does not set `c30` for our draws and I could not find where the
stock shaders set it. To find the scale the stock shader effectively uses, set the console variable
`gmodshaders_light_scale` (a number, e.g. `0.5`, `1`, `2`), then set `gmodshade/test_lit` and `gmodshade/ref_stock_lit` on the same prop in the same spot and
compare; the console lists the variable when it changes.

Result (build 3ea4fad): `test_lit` is close in brightness to `ref_stock_lit` but a slightly
different colour (ours warmer, the stock one greyer). Cause (likely): the stock lit shaders turn on
sRGB read for the texture and sRGB write for the output in the snapshot state, which is why their
pixel shader has no gamma step; multiplying a gamma-space texture by linear light keeps more of the
light's hue. The next build does the same for levels 1 (`test_lit`), 20 and 22 (slots 27 and 28 of
`IShaderShadow`, read from `shaderapidx9.dll`; console variable `gmodshaders_skip_srgb` turns it off).
The light scale (default 1.0, `gmodshaders_light_scale`) may need to be re-checked after this, since
the brightness changes too.

Result (build 022f730): **confirmed**. `gmodshade/test_lit` and `gmodshade/ref_stock_lit` (`VertexLitGeneric`
with the same texture) photographed at the same angle and position show no visible difference in a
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

Lit materials (`$gmodshade_lit 1`) get a flashlight pass: the engine is told to request it (modulation flag 4 while the flashlight is on), and we draw additively with `gmodshade_flash_vs20`/`ps20` using the engine's flashlight state. It is **unshadowed** (no depth texture), so the light passes through objects.

To test: run `gmodshaders_test`, then `impulse 100` near the cubes and compare `test_lit` with `ref_stock_lit`. Paste the console lines containing `pass with modulation flags` and `flashlight pass:`.

## Shader model 3.0 (unlit shader confirmed in game; lit shaders still 2.0)

The engine accepted `gmodshade_test_vs30`/`ps30` and the unlit cubes drew, so 3.0 is the default for the unlit shader. The lit and flashlight shaders are still `vs_2_0`/`ps_2_0`: porting them is not a token conversion, see `docs/reverse-engineering/shader-model-3.md`.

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
