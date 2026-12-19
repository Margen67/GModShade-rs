# Shader model 3.0: what the stock shaders do (static analysis)

Source: the stock `vertexlit_and_unlit_generic_vs30.vcs` and `_ps30.vcs` shipped with GMod, decoded with a small disassembler. Nothing here was run in game except where marked.

## Confirmed in game

* The engine loads our `vs_3_0`/`ps_3_0` token streams from `.vcs` files (`gmodshade_test_vs30`, `gmodshade_test_ps30`) and the unlit shader draws. The file format is the same version 6 as for 2.0.

## Differences the stock 3.0 shaders show (not yet used by our lit shaders)

* **Declared outputs.** `vs_3_0` declares every output (`dcl_position o0`, `dcl_texcoord0 o1`, ...) and writes `o#` registers; there are no `oPos`/`oT#`/`oD#` registers. The pixel shader reads them as `v#` inputs with matching `dcl`s. Our test pair does this.
* **One lighting shader instead of one per light count.** The stock `vs30` lighting combo runs `rep i0 ... endrep` and indexes the light constants with `mova a0`, so a single compiled shader handles any light count. The constant table names the integer register `g_nLightCountRegister` (register set 1, index 0, so `i0`) and the light array `cLightInfo` (`c27`, 20 registers: four lights of five registers). Our 2.0 shaders instead carry one unrolled combo per count and pick it with `SetVertexShaderIndex`.
* **Lighting stays per vertex** in the stock `vs30`; its pixel shader (`ps30`) only samples and combines.

## Open question that blocks a faithful lit port

Who writes `i0`? Our shaders never set an integer constant. `CShaderAPIDx8` has a method that forwards to `IDirect3DDevice9::SetVertexShaderConstantI` (shaderapidx9 RVA 0x1ea40, vtable slot 85 of the object at offset 896; identity from its body only), but I found no caller in `stdshader_dx9.dll`, so the engine itself probably sets `i0` when it commits the lights. This is unverified. Diagnostic written (`gmodshaders_debug_materials 1`, material `test_lit_count`, `$gmodshade_lit 23`, **not run in game**): a diagnostic `vs_3_0` shader that loops `rep i0` and shows the iteration count as a colour, which tells us whether the engine fills `i0` for our draws.

Until that is known the lit and flashlight shaders stay `vs_2_0`/`ps_2_0` rather than being converted token by token.

## Lit shader port (written, not run in game)

`i0` is set by the engine: `test_lit_count` showed blue in the dark (`i0` = 0) and magenta in bright light (red saturated, so `i0` >= 4), without us setting anything. The `vs_3_0` lit shader (`gmodshade_lit_vs30`) therefore loops `rep i0`, with the light registers `c27..c31` indexed by `a0` (stride 5, a float counter converted with `mova`), exactly as the stock shader does. The per-light maths is the 2.0 one; only the loop, the declarations and the register indexing are 3.0-specific. The matching `ps_3_0` is `gmodshade_lit_scaled_ps30`. One compiled shader replaces the three light-count variants.

## Flashlight port (written, not run in game)

`gmodshade_flash_vs30`/`ps30` declare the four interpolants (texture coordinates 0 to 3) and read them from input registers. The lighting maths (cookie sample, N.L, `const + linear/d + quad/d^2` attenuation, end fall-off, behind-projector mask) does not depend on the shader model, so the instruction sequence is the same as the 2.0 pixel shader; only the register file the interpolants come from differs.
