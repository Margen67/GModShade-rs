# Shader registration (GMod `dev`, win64) — findings

Method: static analysis only (PE exports/imports, RTTI, unwind tables, disassembly) of the
attached `materialsystem.dll`, `game_shader_generic_garrysmod.dll`, `shaderapidx9.dll`,
`stdshader_dx9.dll`. Nothing here has been tested in game. RVAs are for the build analysed and
are evidence only; the code finds everything by string, RTTI and unwind tables.

## Verified (static)

- `game_shader_generic_garrysmod.dll` exports only `CreateInterface` (+ `cvar`). It answers
  `ShaderDLL004` with a `CShaderDLL` (RTTI) object. Vtable (primary, 6 slots): 0 `Connect(factory, bool isMaterialSystem)`,
  1 `Disconnect(bool)`, 2 `ShaderCount()`, 3 `GetShader(int)`, 4 `Connect(factory)` (calls slot 0 with false),
  5 `Disconnect()` (calls slot 1 with false). Secondary base at +8: `InsertShader(IShader*)`.
  `Connect` fetches `MaterialSystemHardwareConfig012`, `VMaterialSystemConfig002`, `ShaderSystem002` from the factory.
- `materialsystem.dll` (mod shader loader, chunk at RVA 0x4a1fd): skips if game dir is empty/cstrike/hl2mp/
  lostcoast/episodic/portal/tf... etc.; otherwise loads `game_shader_dx%d%s` for %d = 6..dxSupportLevel
  (suffix ".dll"), then `game_shader_generic_garrysmod.dll`, each via `CShaderSystem` vtable slot 21
  with path ID `"GAMEBIN"` and `bModShaderDLL = true`.
  => **A DLL named `game_shader_dx9.dll` in the GAMEBIN directory is loaded by the engine at start-up, no hooks.** (not yet tested)
- `CShaderSystem::LoadShaderDLL(this, name, pathID, bMod)` = primary vtable slot 21 (RVA 0x4a4d0):
  `IFileSystem::LoadModule(name, pathID, !bMod)` (fs vtable +0xc8; Unload +0xd0), module factory,
  `factory("ShaderDLL004")`, `Connect(factory, false)`, record appended to a 72-byte-per-entry array, shader map rebuilt (RVA 0x4b1c0).
  It is the only primary-vtable function that references the string `ShaderDLL004` => found without a signature.
  Calling it again for an already-loaded name takes a different (replace) path: do not.
- `ShaderSystem002` create function returns `&g_ShaderSystem + 8`, i.e. the **secondary-base** subobject
  (RTTI locator offset 8, 7 slots). The complete object's primary vtable has 22 slots. The static object is
  pre-initialised in `.data` (vptrs at RVA 0xdb5a0/0xdb5a8).
- `IShader` vtable of `CBaseShader`/`CShader` (20 slots), from `g_premultiplied` etc.:
  0 GetName, 1 GetFallbackShader(params)->NULL, 2 GetNumParams (=13 base + own), 3 InitShaderParams,
  4 InitShaderInstance, 5 DrawElements(params, modFlags, shadow, api, vertexCompression, ctxData),
  6 GetParamName, 7 GetParamHelp, 8 GetParamType, 9 GetParamDefault, 10 ComputeModulationFlags,
  11 NeedsPowerOfTwoFrameBufferTexture (params[2] int @+0x10, bit 14), 12 NeedsFullFrameBufferTexture (bit 15),
  13 IsTranslucent (params[0] int @+0x10, bit 21), 14 GetParamFlags, 15 GetFlags,
  16 GetSoftwareVertexShader (`[this+8]`), 17-19 protected OnInitShaderParams/OnInitShaderInstance/OnDrawElements.
  Slots 10, 15, 16 semantics are inferred (names from SDK order); the others match code behaviour.
- 13 base params (name | type | default | flags): $flags 1 - 1; $flags_defined 1 - 1; $flags2 1 - 1;
  $flags_defined2 1 - 1; $color 2 "[1 1 1]" 0; $alpha 7 - 0; $basetexture 0 "shadertest/BaseTexture" 0;
  $frame 1 - 0; $basetexturetransform 10 "center .5 .5 scale 1 1 rotate 0 translate 0 0" 0;
  $flashlighttexture 0 "effects/flashlight001" 1; $flashlighttextureframe 1 - 1; $color2 2 "[1 1 1]" 0;
  $srgbtint 2 "[1 1 1]" 0. Entries are 40 bytes: name, help, type(i32), default, flags(i32).
- Hardware shaders: `IShaderShadow` (slots seen: 15 EnableBlending, 16 BlendFunc, 23 SetVertexShader(name, idx),
  24 SetPixelShader) take a *name*; shaderapidx9 loads `shaders\fxc\<name>.vcs` (fallback `shaders\vsh|psh\<name>.vcs`);
  header version check (5 and 6 handled; expected value not yet extracted). shaderapidx9 still imports `d3dx9_42.dll` (D3DXCompileShader).
  Shadow/dynamic API slot indices beyond these are NOT verified (they differ from my memory of the SDK by 2 after slot 16).

## Draw sequence of a stock shader (static) and in-game confirmation

In game, `Material("gmodshaders/test"):GetShader()` with the no-op shader printed `No render states in shader "GModShade_Test"`
and then used `Wireframe`: registration through `game_shader_dx9.dll` works, and a shader that never calls
`TakeSnapshot` is treated as having no render states (so the engine falls back).

`g_premultiplied` (`OnDrawElements`): snapshot pass (shadow != null): shadow slot 22 `VertexShaderVertexFormat(1, 1, null, 0)`,
23 `SetVertexShader("g_premultiplied_vs20", 0)`, 24 `SetPixelShader("..._ps20", 0)`, slots 15/16 blend, then
`ShaderSystem->TakeSnapshot()` (via the game's `Draw`). Dynamic pass (api != null): bind helper, `api` slot 40 with 0,
then `ShaderSystem->DrawSnapshot(true)`. `ShaderSystem002` has 7 slots: 2 `BindTexture(sampler, ITexture*, frame)`,
3 `TakeSnapshot()`, 4 `DrawSnapshot(bool)` (others not used). The bind helper calls `IMaterialVar` slot 0 (`GetTextureValue`).
The factory passed to `Connect` returns `ShaderSystem002`. Slot 40 is inferred (called once by every stock shader; shaders
with a second index also call 41). Implemented in `src/api.rs`; not yet tested in game.

## InitShaderInstance and texture loading (static)

Slot 4 `InitShaderInstance(params, shaderInit, matName, texGroup)` of the game shader DLL stores
the three arguments in globals, calls virtual `OnInitShaderInstance` (vtable +0x90), then clears
them. Its `LoadTexture(paramIndex, flags)` helper does `var = params[idx]`; if `var` and
`var->IsDefined()` (IMaterialVar slot 17, +0x88) then `shaderInit->LoadTexture(var, texGroup,
flags)` (IShaderInit slot 0). `g_premultiplied` calls `LoadTexture(6, 0)`. Without this the
`$basetexture` ITexture is never created. GModShade-rs now does the same (untested in game).

## In-game results (user-tested)

- Registration, `GetShader()` = `GModShade_Test` without fallback, snapshot + dynamic pass on
  brushes with vertex format `0x1`: confirmed.
- Props (studio models) with vertex format `0x1` or `0x3`: four snapshots (modulation flags
  0..3) are built but the dynamic pass never runs and the prop keeps its old look. With `0x401`
  or `0x403` props reach the dynamic pass and draw. So bit `0x400` is what the model path
  needs; its name is not established (not inferred from SDK memory). Brushes with `0x401` and `0x403`
  also work; `0x400` alone logs "shader asking for a too-narrow vertex format" (position needed).
  `0x401` is now the default.
- Props sometimes drew transparent, sometimes opaque, constant per object: the test shader set no
  blend/depth state. Correction of an earlier note: RVA 0x2b40 in the game shader DLL is
  `g_bloom`'s draw function, not `g_premultiplied`'s; `g_premultiplied`'s is at RVA 0x4e10.
  Its snapshot (verified from the disassembly): shadow slot 31 (0, true), slot 2 (false), slot 22
  vertex format (1, 1, null, 0), slots 23/24 shaders, slot 15 (true), slot 16 (1, 5), slot 42
  (true), slot 43 (4, 5), then take-snapshot. Its dynamic pass: bind `$basetexture`, slot 40 (0),
  draw; it sets no pixel-shader constants. In `CShaderShadowDX8` (shaderapidx9.dll): slot 0
  resets defaults (depth func, depth writes and test on, ...); slot 2 = bit 0 of the flag byte at
  +0x268 (depth writes, by the reset default), slot 15 = bit 6 of it, slot 16 = two factors at
  +0x24/+0x28, slot 31 = bit 0 of +0x518+sampler, slot 42 = bit 3 of +0x269, slot 43 = factors at
  +0x30/+0x34. Method names are inferred from this, not from a header. The test shader now sets
  exactly this state (untested in game).

## Limits of borrowing `g_premultiplied` (user-tested, d5f6a88)

With the stock render state set, transparency is no longer random, but brightness differs per map
load (only on materials using this shader, brushes and props). `mat_hdr_level` was 0, so HDR output
scaling is not the cause. Vertex format `0x405` (adds colour) makes props invisible; `0x401`
supplies no colour. The first hypothesis (the borrowed shader multiplies by vertex colour) was refuted by decoding
the shaders (see the `.vcs` section); the cause is still open. The proof of concept (own
registration, snapshot, dynamic draw, texture, state) is done; the next step is shaders of our own,
which needs the `.vcs` loader format. `GetShader` slot 54 in the stock draw function belongs to
`MaterialSystemHardwareConfig012` (result discarded), not to rendering state.

## `.vcs` shader files (version 6)

Observed in the shaders extracted from the game's VPKs by the user (417 files version 6, 2 version
2, 1 version 5; flags all 0) and checked against the block loader in `shaderapidx9.dll`
(RVA 0x33900, helper tier1 LZMA code at 0x43730/0x43750; file open at 0x34fb0):

- Header, 7 little-endian `u32`: version (6), total combos, dynamic combos, flags, centroid mask,
  record count, source CRC32. Total combos = static combos x dynamic combos.
- Then `record count` records `{static combo id, file offset}`; the last record has id
  `0xFFFFFFFF` and the offset of the end of the file (so the count includes that sentinel).
- Then one `u32` that was 0 in every file inspected (purpose unknown).
- Per static combo, at its offset: a sequence of blocks `{u32 word, payload}`, ended by
  `0xFFFFFFFF`. The loader switches on the top two bits of `word`; the low 30 bits are the
  payload size: `00` goes through another decode routine (RVA 0x36d20, not analysed), `01`
  (`0x40000000`) is LZMA (payload starts with the magic `LZMA`, uncompressed size, compressed
  size, 5 property bytes, raw stream), `10` (`0x80000000`) is **stored uncompressed** (copied
  as is, size must be below 0x20000), `11` is an error. Every shipped file uses `01`.
- A block decompresses (or copies) into a buffer of at most 0x20000 bytes holding a list of
  dynamic combos `{u32 id, u32 size, size bytes of D3D9 shader bytecode}`. The shipped bytecode
  is `vs_2_0`/`ps_2_0` from the D3DX9 compiler with a CTAB constant table.
- When a file cannot be found the engine prints `Couldn't load vertex|pixel shader <name>`.
  Search order: `shaders\vsh|psh\<name>.vcs`, then `shaders\fxc\<name>.vcs`.

The `g_premultiplied` pair (decoded): the vertex shader declares only position and texcoord0,
multiplies position by `cModelViewProj` (c4..c7) and copies the texcoord; the pixel shader is
`texld r0, t0, s0` / `mov oC0, r0`. Neither reads vertex colour, so the earlier vertex-colour
hypothesis is wrong; the brightness variation is more likely blend or sRGB state.

## First run of the project's own shaders (user-tested, a248e2c)

The test shader built from `src/shader_files.rs` loaded and ran: the output colour followed the
constants set from our code (red-orange with scale 1/tint, purple/blue with scale 0.25/offset
0.6), so the `.vcs` writer, the stored-block loading, vertex format `0x401` and
`SetPixelShaderConstant` (api slot 31) all work in game. The surface still drew see-through
although no blending was requested (reset default for blending is off, `IsTranslucent` reads
`$translucent`, not set); e6af898 sets the opaque state explicitly and forces alpha 1: the barrel (models/props_c17/oildrum001.mdl) was then solid. With the explicit state skipped (ffde95f) the surface was see-through again on props and brushes even with alpha forced to 1, so the snapshot state is not clean when `DrawElements` starts.

## Snapshot state must be reset by the shader (static)

The game's base `DrawElements` (RVA 0x70a0) stores its arguments in globals and, when `shadow` is
non-null, calls RVA 0x7670 before the shader's own `OnDrawElements`. That routine calls
`IShaderShadow` slot 0 (reset to defaults; in `CShaderShadowDX8` depth func/test/writes on,
blending off, ...), then applies state from the material's `$flags` var (bit tests found: 15 ->
slots 3(0) and 2(0); 16 -> slots 4(1) and 2(0); 13 -> slot 20(0); 10; 28 -> slot 19(2, ...);
29 -> slot 48(1); names of both flags and slots not established). Confirmed in game (4e845fb, props and
brushes): with the reset the surface is opaque, with `gmodshaders_skip_reset 1` it is see-through
again. A shader that does not do
this inherits the previous snapshot's state, which explains the random transparent/opaque and
brightness behaviour seen with the borrowed shader. GModShade-rs now calls slot 0 first; the
flag-driven part is implemented in `src/flag_state.rs` (unit-tested decision table; confirmed in
game (396efe2) with the `test_ignorez`, `test_nocull` and `test_wireframe` materials: show-through,
visible inside faces and line drawing respectively).

## Colour, alpha and blending (static)

`g_bloom` reads each of its float parameters with `movss xmm0, [var + 0x14]` and passes the value
to `SetPixelShaderConstant`; the integer value is at +0x10, so the vector value starts at +0x14
(that a colour keeps x, y, z in the first three floats is assumed). Blend factors seen in stock
code: `g_premultiplied` snapshot `BlendFunc(1, 5)` and alpha blend `(4, 5)`, `g_bloom` `(1, 1)`;
the project uses `(4, 5)` for `$translucent` and `(1, 1)` for `$additive`, with depth writes off.
`$alpha` has no default in the stock parameter table (the SDK-style shaders set 1.0 in
`InitShaderParams`), so GModShade-rs treats an undefined `$alpha` as 1 and an undefined `$color`
as white, using `IMaterialVar::IsDefined`. User-tested (1363125/53bb313): the raw dump for props shows `$color` = (1,1,1,0) and `$alpha` =
(1,1,1,1) at `+0x14` even though the VMT set `[0.2 1 0.2]` and `0.5` (the flags did arrive:
`$translucent` = 0x200000, `$model` = 0x800), so the layout read is right but the values are
replaced; working explanation: the engine writes the entity's render colour/alpha into `$color`
and `$alpha` for models, and VMT tints use `$color2` (index 11 of the same base table). Now `c0`
= `$color` x `$color2`, `$alpha`. Confirmed in game (2191b91): `$color2` from the VMT tints (green grid), `SetColor` on the entity
changes the prop's colour, `$translucent` with `SetRenderMode(RENDERMODE_TRANSCOLOR)` and
`SetColor(..., 128)` gives half transparency (the alpha only arrives with `SetColor`), and
`$additive` adds light. `$alphatest`: the stock helper in `stdshader_dx9.dll` (around RVA `0x15c60`) calls `IShaderShadow` slot 17
(`EnableAlphaTest`, bit 7 of the byte at `+0x268`) with bit 8 of `$flags`, and, when
`$alphatestreference` (type 7 float, default `"0.0"` in most of the stock table; `"0.7"` in one entry)
is above zero, slot 18 (`AlphaFunc`, a switch over 0..=7 that stores the argument plus one at `+0x3c` and the scaled
reference at `+0x40`) with function 6 and the reference (greater-or-equal in the usual ordering).
Names inferred; implemented in `src/flag_state.rs`; not yet confirmed in game.

## `IFileSystem::LoadModule` (filesystem_stdio.dll, static)

`CFileSystem_Stdio` primary vtable slot 25 (RVA 0x1d6d0) = `LoadModule(name, pathID, bValidatedDllOnly)`: a null path ID
becomes `"EXECUTABLE_PATH"`; a name starting `//` is parsed as `//PATHID/file`; otherwise each search path of the path ID is
tried as `"%s%s"` (search path + name), and if none loads, **the name is tried as given** (so an absolute path works as a
fallback). Hence `LoadShaderDLL` can load a DLL outside `GAMEBIN` by absolute path. Not yet used by the code; untested in game.

## Open / next

1. Extract expected `.vcs` version + header/combo layout from shaderapidx9 (`Shader %s is the wrong version %d, expecting %d`, RVA 0x359ed; loader RVA 0x34dd0).
   Decide: generate `.vcs` (preferred, native) vs inject bytecode.
2. ~~filesystem_stdio.dll LoadModule~~ done, see below.
3. Verify IShaderShadow / IShaderDynamicAPI vtable layouts from RTTI + several stock shaders before any draw code.
4. Lighting API (`IShaderDynamicAPI` light-state/ambient-cube/lightmap slots) from `stdshader_dx9` `VertexLitGeneric`.
5. In-game test: install DLL as `bin/win64/game_shader_dx9.dll`; VMT using shader `GModShade_Test`; `Material(...):GetShader()`.

## Environment limits seen
No nightly toolchain and no Windows target are installable here (static.rust-lang.org blocked); local checks use
stable + `RUSTC_BOOTSTRAP=1` on Linux for the platform-independent `engine` module only.

## Lighting constants (static, from shipped `.vcs` constant tables)

Read from the D3D9 constant tables (CTAB) in `vertexlit_and_unlit_generic_vs20.vcs`:
`cAmbientCubeX/Y/Z` at c21, c23, c25 (2 registers each), `cLightInfo` at c27 (5, 10 or 20
registers by combo), `cModel` at c58 (3 registers, up to 159 with skinning), `cViewProj` at c8,
`cFogParams` c16, `g_nLightCountRegister` is integer register i0. Which of these the engine fills
for a custom shader's draw, and whether the stock `cViewProj` slot differs from the `c4..c7`
`cModelViewProj` our shader uses, is **not yet verified** in game.

### Stock lit draw function (stdshader_dx9.dll, around RVA 0x63800-0x64030)

Calls on the `IShaderDynamicAPI` object, by vtable offset: `+0x278` (slot 79) with a pointer to
a small struct (dword, byte, two more bytes) is a getter that fills it; the same struct's fields
feed `lea edx,[rcx+rax*4]` into slot 40 (`SetVertexShaderIndex`), so it is the light state
(count, ambient, static) used to pick the dynamic combo; `+0x20` (slot 4) and `+0x110`
(slot 34) return ints (likely bone count and light combo); `+0x168` (slot 45) is called with
`edx = 21`; **correction (later analysis of `shaderapidx9.dll`): slot 45 computes fog parameters and
uploads them as one pixel-shader constant, so that call targets pixel shader register 21, not the
vertex ambient cube.** Slot 30 (`+0xf0`) is called with register 52
(`cDetailTexCoordTransform`), so slot 30 is the vertex-shader constant setter beside slot 31
(pixel). `cModel` (c58) is uploaded by shaderapidx9 RVA 0x1f8d0 (bone matrices, 3 vec4 each) when the bone count (`+0x1480`, set at RVA 0x1f020) is above 0; the stock `vertexlit_and_unlit_generic_vs30.vcs` has a SKINNING variant (blendweight v1, blendindices v2 scaled by 765.006 into `a0`, three weighted `c58[a0]` rows, clip via c8..c11). All names are inferred.

### Light state seen in game (build daf36c7)

For a lit-material prop the light-state getter (slot 79) returned `[count:u32, 01, 00, 00, 00]`:
the first dword was 0 in a dark area on every draw and alternated 0/2 between draws in a bright
area; byte 4 was 1 throughout. Slot 4 returned 1 and slot 34 returned 0 on every draw. So the
engine does hold a light state for our draws (an ambient flag and up to 2 lights); whether it
reaches our vertex constants is what stages 7 and 8 of the ladder test.

### Ambient cube upload in shaderapidx9.dll

`CShaderAPIDx8`'s dynamic-API object is the vtable at complete-object offset 896; its slot 31 is
the pixel constant setter (ends in the Direct3D device's slot 109, `SetPixelShaderConstantF`),
slot 30 the vertex one, slot 40 stores the vertex shader index. Slot 46 (RVA 0x20880): if bit 0 of
the dword at `+0x2d3c` is set, upload 6 vec4s from `+0x1288` to vertex registers 21..26 through
slot 30 and clear the bit. The pixel-side twin (RVA 0x1f380) uploads the same six vec4s (or
zeros) to a caller-chosen pixel register. Which engine path calls the vertex commit for a draw,
and under what condition, is not yet established.

## What made the lit shader match the stock one (all confirmed in game, 2026-12)

Each point was read from the game's DLLs first (static analysis) and then confirmed by the in-game result noted.

- **Light constants only reach the device for vertex-lit materials.** `shaderapidx9.dll` RVA
  `0x13270` uploads five vec4 per light starting at vertex register `c27` (only lights marked
  dirty); it is reached from the state-commit function at RVA `0x12d50`, only when the current
  material's virtual `IsVertexLit` (vtable slot 19 of `CMaterial`, `materialsystem.dll`) is true.
  That function is `(params[FLAGS2].int_value >> 1) & 1`, so a shader has to set bit 1 of `$flags2`
  in its own `OnInitShaderParams`, as the stock lit shaders do. Without it our draws read whatever
  the last stock draw left in `c27..c36`, which changes with draw order (so with the view).
- **Light layout** (from the stock one-light vertex shader variant): per light five registers,
  `c(b)` colour and a directional flag (`.w`), `c(b+1)` direction and a spot flag (`.w`),
  `c(b+2)` position, `c(b+3)` spot parameters (`.x` exponent, `.z` and `.w` the cone terms),
  `c(b+4)` attenuation constants. Point, spot and directional lights share one formula selected by
  the flags. The stock `vs_2_0` set has dynamic variants for 0 to 2 lights.
- **The stock vertex shader writes the lighting to a texture coordinate**, not a colour output (a
  colour output is clamped to 0..1).
- **The stock pixel shader has no gamma step**: `IShaderShadow` slot 27 `EnableSRGBWrite(bool)` and
  slot 28 `EnableSRGBRead(sampler, bool)` are turned on in the snapshot (names inferred from the
  slots' behaviour and the interface order); the pixel shader is `texture * tint * lighting`, and its
  final multiply by `c30.x` (`cLightScale` in the shader's constant table) is replaced by our own
  scale in `c1` (default 1.0), because the engine does not set `c30` for our draws and I did not find
  where the stock shaders set it. With the scale at 1.0 the result matched `VertexLitGeneric`.
- **D3D9 quirks found on the way:** `sub` is not accepted in `vs_2_0` (use `add` with a negated
  source); `nrm` must not read the register it writes; a pixel shader instruction reading two constant
  registers was rejected; vertex shader instructions may read only one constant register; a shader
  that fails to be created leaves the draw on the fixed-function pipeline, and the engine reports the
  failure only once per shader.
- **Vertex format**: the lit shaders need `0x403` (position, normal, compressed); with the
  compression flag the normal is a packed `UBYTE4`, decoded in the shader (see the packing notes
  above).


## Tone mapping scale (c30) and the flashlight colour scale

Static analysis (`shaderapidx9.dll`, `stdshader_dx9.dll`, the shipped `.vcs` files). In game (2026-12-22)
the flashlight matched `ref_stock_lit` at `mat_hdr_level` 0, 1 and 2 with this scaling. RVAs are for the build analysed.

- The stock `vertexlit_and_unlit_generic_ps30` flashlight pixel shader (constant table: `cFlashlightColor`
  c28, `cLightScale` c30, `g_DiffuseModulation` c1, `g_FlashlightAttenuationFactors` c22) ends with
  `result = base * lighting * c30.x`, then the fog blend. The lit shaders multiply by `cLightScale` too.
- `shaderapidx9.dll` RVA 0x20350 is the tone mapping scale setter. It asks the hardware config for the
  HDR type (slot 54, which returns `this+0x560` when a capability byte and the DX support level (>= 90) allow it, else 0)
  and uploads pixel constant 30 as `(scale.x, scale.y, scale.z, w)`: for HDR type 0 `x` is 1.0; for 1 and 2 it is the
  engine's tone mapping scale (type 1 also stores 16.0 in a second member). So c30.x follows `mat_hdr_level`.
  Constants stay uploaded between draws, so our pixel shaders read c30.x directly.
- The stock flashlight colour setter (inlined in `stdshader_dx9.dll`, RVA 0x55656 to 0x5574e) uploads
  `cFlashlightColor` (register 28) as `state.color * s` with `w` = the no-lambert flag, where `s` starts at 0.25,
  becomes 2.0 when `IMaterialSystemHardwareConfig` slot 69 (`+0x228`) returns false, and is multiplied by 2.5
  when slot 63 (`+0x1f8`) returns true. `MaterialSystemHardwareConfig012` is fetched from the factory in `Connect`.
  We call the same two slots and use the same arithmetic. In the user's default setup 2.0 * 2.5 = 5
  matched the stock look when tried by hand (`gmodshaders_flashlight_scale 5`, before this change).
- What the two booleans mean is unknown: slot 69 returns the byte at `this+0x8a8`; slot 63 is true when a console
  variable read through a global is 0 and a signed byte at `this+0x5c0` is negative.
