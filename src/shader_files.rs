// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! The compiled shaders this project ships, written as Direct3D 9 shader token streams.
//!
//! The instruction encoding is the public D3D9 shader-token format (version token, an
//! instruction token carrying the opcode and the number of operand tokens, destination and
//! source register tokens, `0x0000FFFF` to end). The streams below are hand-assembled; nothing
//! is copied from the game or from the DirectX SDK. They are wrapped into `.vcs` files by
//! [`crate::vcs`] and installed in the addon's `shaders/fxc` folder.

use crate::vcs::{DynamicCombo, ShaderFile, StaticCombo, WriteError};

/// Name of the test vertex shader (the file is `shaders/fxc/<name>.vcs`).
pub const TEST_VERTEX_SHADER: &str = "gmodshade_test_vs20";
/// Name of the test pixel shader.
pub const TEST_PIXEL_SHADER: &str = "gmodshade_test_ps20";
/// Name of the lit vertex shader.
pub const LIT_VERTEX_SHADER: &str = "gmodshade_lit_vs20";
/// Names of the debugging ladder of lit vertex shaders, stage 1 to 4 (the full shader is
/// [`LIT_VERTEX_SHADER`]); each stage computes a little more, to find what Direct3D rejects.
pub const LIT_VERTEX_STAGES: [&str; 21] = [
    "gmodshade_lit1_vs20",
    "gmodshade_lit2_vs20",
    "gmodshade_lit3_vs20",
    "gmodshade_lit4_vs20",
    "gmodshade_lit5_vs20",
    "gmodshade_lit6_vs20",
    "gmodshade_lit7_vs20",
    "gmodshade_lit8_vs20",
    "gmodshade_lit9_vs20",
    "gmodshade_lit10_vs20",
    "gmodshade_lit11_vs20",
    "gmodshade_lit12_vs20",
    "gmodshade_lit13_vs20",
    "gmodshade_lit14_vs20",
    "gmodshade_lit15_vs20",
    "gmodshade_lit16_vs20",
    "gmodshade_lit17_vs20",
    "gmodshade_lit18_vs20",
    "gmodshade_lit19_vs20",
    "gmodshade_lit20_vs20",
    "gmodshade_lit21_vs20",
];
/// The stage number of each entry of [`LIT_VERTEX_STAGES`].
///
/// This is the argument of `lit_vertex_tokens`. The `$gmodshade_lit` value that selects entry `i`
/// is `i + 2` (so 1 is the full shader, 2 to 9 the ladder stages 1 to 8, and 10 to 17 the
/// diagnostics 10 to 19). The array has the same length as [`LIT_VERTEX_STAGES`], by its type.
pub const LIT_STAGE_NUMBERS: [u32; LIT_VERTEX_STAGES.len()] = [
    1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22,
];
/// Name of the lit pixel shader.
pub const LIT_PIXEL_SHADER: &str = "gmodshade_lit_ps20";
/// Name of the pixel shader that follows the stock structure: lighting from texture coordinate 1
/// (not clamped like a colour), multiplied by the engine's `cLightScale` (`c30.x`), no gamma step.
pub const LIT_SCALED_PIXEL_SHADER: &str = "gmodshade_lit_scaled_ps20";
/// Name of the diagnostic pixel shader that shows `c30.xyz / 2` as the colour.
pub const LIT_SCALE_SHOW_PIXEL_SHADER: &str = "gmodshade_lit_scaleshow_ps20";
/// Name of the `vs_3_0` copy of the test vertex shader (the shader model 3.0 experiment).
pub const TEST_VERTEX_SHADER_30: &str = "gmodshade_test_vs30";
/// Name of the `ps_3_0` copy of the test pixel shader.
pub const TEST_PIXEL_SHADER_30: &str = "gmodshade_test_ps30";
/// Name of the `vs_3_0` diagnostic that loops `i0` times (the engine's light count register) and
/// shows the count as a colour (`$gmodshade_lit 23`).
pub const COUNT_VERTEX_SHADER_30: &str = "gmodshade_count_vs30";
/// Name of the pixel shader that outputs the colour of [`COUNT_VERTEX_SHADER_30`].
pub const COUNT_PIXEL_SHADER_30: &str = "gmodshade_count_ps30";
/// Name of the `vs_3_0` lit vertex shader: one shader for every light count (`rep i0`).
pub const LIT_VERTEX_SHADER_30: &str = "gmodshade_lit_vs30";
/// Name of the `ps_3_0` lit pixel shader.
pub const LIT_PIXEL_SHADER_30: &str = "gmodshade_lit_scaled_ps30";
/// Name of the `vs_3_0` flashlight pass vertex shader.
pub const FLASHLIGHT_VERTEX_SHADER_30: &str = "gmodshade_flash_vs30";
/// Name of the `ps_3_0` flashlight pass pixel shader.
pub const FLASHLIGHT_PIXEL_SHADER_30: &str = "gmodshade_flash_ps30";
/// Name of the flashlight pass vertex shader.
pub const FLASHLIGHT_VERTEX_SHADER: &str = "gmodshade_flash_vs20";
/// Name of the flashlight pass pixel shader.
pub const FLASHLIGHT_PIXEL_SHADER: &str = "gmodshade_flash_ps20";

/// Small encoder for the public D3D9 shader-token format, so the lit shaders read as assembly.
mod asm {
    /// A register token: `kind` is the register type (0 temp, 1 input, 2 constant, 3 texture,
    /// 4 position output, 5 colour output, 6 texcoord output, 8 pixel colour output).
    const fn reg(kind: u32, number: u32, middle: u32) -> u32 {
        0x8000_0000 | ((kind & 7) << 28) | ((kind >> 3) << 11) | (number & 0x7FF) | (middle << 16)
    }
    /// Destination register with a write mask (`0xF` = xyzw).
    pub(super) const fn dst(kind: u32, number: u32, mask: u32) -> u32 {
        reg(kind, number, mask)
    }
    /// Source register with the identity swizzle.
    pub(super) const fn src(kind: u32, number: u32) -> u32 {
        reg(kind, number, 0xE4)
    }
    /// Source register with one component replicated (`0..=3` for x, y, z, w).
    pub(super) const fn src_c(kind: u32, number: u32, component: u32) -> u32 {
        reg(kind, number, component * 0x55)
    }
    /// A source register token with the negate modifier (`-src`), as the HLSL compiler writes
    /// subtraction: the shipped shaders contain `add` with a negated source and no `sub`.
    pub(super) const fn neg(token: u32) -> u32 {
        token | 0x0100_0000
    }
    /// An instruction token: `opcode` with `operands` operand tokens.
    pub(super) const fn op(opcode: u32, operands: u32) -> u32 {
        opcode | (operands << 24)
    }
    pub(super) const MOV: u32 = 1;
    pub(super) const ADD: u32 = 2;
    pub(super) const MAD: u32 = 4;
    pub(super) const MUL: u32 = 5;
    pub(super) const RCP: u32 = 6;
    pub(super) const RSQ: u32 = 7;
    pub(super) const DP3: u32 = 8;
    pub(super) const DP4: u32 = 9;
    pub(super) const MIN: u32 = 0x0A;
    pub(super) const MAX: u32 = 0x0B;
    pub(super) const SLT: u32 = 0x0C;
    pub(super) const ABS: u32 = 0x23;
    pub(super) const NRM: u32 = 0x24;
    pub(super) const TEXLD: u32 = 0x42;
    pub(super) const CMP: u32 = 0x58;
    pub(super) const DEF: u32 = 0x51;
    pub(super) const TEMP: u32 = 0;
    pub(super) const INPUT: u32 = 1;
    pub(super) const CONST: u32 = 2;
    pub(super) const TEXTURE: u32 = 3;
    pub(super) const POSITION_OUT: u32 = 4;
    pub(super) const COLOR_OUT: u32 = 5;
    pub(super) const TEXCOORD_OUT: u32 = 6;
    pub(super) const PIXEL_OUT: u32 = 8;
}

/// First of the three rows of the model-to-world matrix (`cModel`, register 58 in the stock
/// vertex shaders' constant tables).
const MODEL_MATRIX: u32 = 58;
/// `cAmbientCubeX` (two registers: +X then -X, then Y, then Z; register 21 in the stock
/// tables).
const AMBIENT_CUBE: u32 = 21;

/// The version token, the input declarations (position v0, normal v1, texcoord 0 v2) and the
/// constants `c0` to `c2` for the normal decode, and the position and texcoord outputs shared by
/// every lit vertex shader.
fn vertex_prologue() -> Vec<u32> {
    use asm::{CONST, DEF, INPUT, MOV, POSITION_OUT, TEXCOORD_OUT, dst, op, src};
    // The register token of a `dcl` carries the write mask in the swizzle field.
    let mut t = vec![
        0xFFFE_0200,
        // dcl_position v0, dcl_normal v1, dcl_texcoord0 v2
        op(0x1F, 2),
        0x8000_0000,
        dst(INPUT, 0, 0xF),
        op(0x1F, 2),
        0x8000_0003,
        dst(INPUT, 1, 0xF),
        op(0x1F, 2),
        0x8000_0005,
        dst(INPUT, 2, 0xF),
    ];
    // `def` instructions come straight after the declarations, before any real instruction, as
    // the shader compiler orders them.
    // c0 = (0, 1, 0, 0), c1 = (-128, -64, 1/63, 1), c2 = (-2, 1, 0, 0), c20 = (0.0001, ...)
    for (register, values) in [
        (0, [0.0_f32, 1.0, 0.0, 0.0]),
        (1, [-128.0, -64.0, 1.0 / 63.0, 1.0]),
        (2, [-2.0, 1.0, 0.0, 0.0]),
        (TINY, [0.0001, 0.0, 0.0, 0.0]),
    ] {
        t.extend([op(DEF, 5), dst(CONST, register, 0xF)]);
        t.extend(values.map(f32::to_bits));
    }
    // oPos = v0 * (c4..c7)
    for (row, mask) in [(4, 1), (5, 2), (6, 4), (7, 8)] {
        t.extend([
            op(9, 3),
            dst(POSITION_OUT, 0, mask),
            src(INPUT, 0),
            src(CONST, row),
        ]);
    }
    // oT0.xy = v2
    t.extend([op(MOV, 2), dst(TEXCOORD_OUT, 0, 3), src(INPUT, 2)]);
    t
}

/// `vs_2_0`: position as in the test shader, texcoord 0 passed through, and the engine's
/// ambient cube evaluated in the vertex normal's world-space direction, written to colour 0.
///
/// The cube is evaluated as the weights `n.x^2, n.y^2, n.z^2` times the colour of whichever
/// face (+ or -) the normal points to on each axis. `stage` 1 to 8 return truncated debugging
/// variants (see [`LIT_VERTEX_STAGES`]); 9 is the full shader, 10 the full shader with the matrix transposed (diagnostic).
/// Appends the instructions that rotate the vertex normal (`v1`) by the model matrix into `r0`.
///
/// Normally each row of the matrix is dotted with the normal; with `transposed` the registers
/// are treated as columns instead (`n.x * c58 + n.y * c59 + n.z * c60`), a diagnostic variant.
fn push_world_normal(t: &mut Vec<u32>, transposed: bool) {
    use asm::{CONST, DP3, MAD, MUL, TEMP, dst, op, src, src_c};
    if transposed {
        t.extend([
            op(MUL, 3),
            dst(TEMP, 0, 0xF),
            src(CONST, MODEL_MATRIX),
            src_c(TEMP, DECODED_NORMAL, 0),
        ]);
        for row in 1..3 {
            t.extend([
                op(MAD, 4),
                dst(TEMP, 0, 0xF),
                src(CONST, MODEL_MATRIX + row),
                src_c(TEMP, DECODED_NORMAL, row),
                src(TEMP, 0),
            ]);
        }
    } else {
        for row in 0..3 {
            t.extend([
                op(DP3, 3),
                dst(TEMP, 0, 1 << row),
                src(TEMP, DECODED_NORMAL),
                src(CONST, MODEL_MATRIX + row),
            ]);
        }
    }
}

/// Temporary that receives the decoded vertex normal.
const DECODED_NORMAL: u32 = 5;

/// Appends `def` instructions and the decode of the engine's compressed vertex normal into
/// `r5` (model space, unit length).
///
/// With the compression flag (`0x400`) in the vertex format the engine declares the normal as
/// four unsigned bytes (`UBYTE4`, delivered as 0 to 255 floats). Byte x and byte y each hold a
/// sign bit (bit 7), a second sign bit (bit 6) and a 6-bit magnitude; with `|x|` and `|y|` as
/// magnitudes over 63, `z = 1 - |x| - |y|`, the vector is normalised and the signs applied
/// (z takes the first sign bit of byte x). The arithmetic was read off the stock lit vertex
/// shaders' compressed combos; the constants are ours, defined in the shader.
fn push_decode_normal(t: &mut Vec<u32>) {
    use asm::{ABS, ADD, CONST, INPUT, MAD, MUL, NRM, SLT, TEMP, dst, neg, op, src, src_c};
    let zero = src_c(CONST, 0, 0);
    t.extend([
        // r1.xy = byte - 128; r3.xy = 1 where that is negative (first sign flags)
        op(ADD, 3),
        dst(TEMP, 1, 3),
        src(INPUT, 1),
        src_c(CONST, 1, 0),
        op(ABS, 2),
        dst(TEMP, 2, 3),
        src(TEMP, 1),
        op(SLT, 3),
        dst(TEMP, 3, 3),
        src(TEMP, 1),
        zero,
        // r2.xy = |r1| - flag - 64, folded again: r4.xy = magnitude, r2.xy = second flags
        op(ADD, 3),
        dst(TEMP, 2, 3),
        src(TEMP, 2),
        neg(src(TEMP, 3)),
        op(ADD, 3),
        dst(TEMP, 2, 3),
        src(TEMP, 2),
        src_c(CONST, 1, 1),
        op(ABS, 2),
        dst(TEMP, 4, 3),
        src(TEMP, 2),
        op(SLT, 3),
        dst(TEMP, 2, 3),
        src(TEMP, 2),
        zero,
        op(ADD, 3),
        dst(TEMP, 4, 3),
        src(TEMP, 4),
        neg(src(TEMP, 2)),
        // r6.w = z sign from the first flag of byte x: 1 - 2 * flag
        op(MAD, 4),
        dst(TEMP, 6, 8),
        src_c(TEMP, 3, 0),
        src_c(CONST, 2, 0),
        src_c(CONST, 2, 1),
        // r4.w = 1 - mx/63; r4.z = r4.w - my/63; r4.xy = m/63
        op(MAD, 4),
        dst(TEMP, 4, 8),
        src_c(TEMP, 4, 0),
        neg(src_c(CONST, 1, 2)),
        src_c(CONST, 1, 3),
        op(MAD, 4),
        dst(TEMP, 4, 4),
        src_c(TEMP, 4, 1),
        neg(src_c(CONST, 1, 2)),
        src_c(TEMP, 4, 3),
        op(MUL, 3),
        dst(TEMP, 4, 3),
        src(TEMP, 4),
        src_c(CONST, 1, 2),
        // r6.xy = x/y signs from the second flags: 1 - 2 * flag
        op(MAD, 4),
        dst(TEMP, 6, 3),
        src(TEMP, 2),
        src_c(CONST, 2, 0),
        src_c(CONST, 2, 1),
        // r5 = normalize(r4) with the signs applied
        op(NRM, 2),
        dst(TEMP, DECODED_NORMAL, 7),
        src(TEMP, 4),
        op(MUL, 3),
        dst(TEMP, DECODED_NORMAL, 3),
        src(TEMP, 6),
        src(TEMP, DECODED_NORMAL),
        op(MUL, 3),
        dst(TEMP, DECODED_NORMAL, 4),
        src_c(TEMP, 6, 3),
        src_c(TEMP, DECODED_NORMAL, 2),
        op(asm::MOV, 2),
        dst(TEMP, DECODED_NORMAL, 8),
        src_c(CONST, 0, 0),
    ]);
}

/// Ends a vertex shader that writes `source` to colour 0 (the debugging ladder's exits).
fn finish_with(mut tokens: Vec<u32>, source: u32) -> Vec<u32> {
    tokens.extend([
        asm::op(asm::MOV, 2),
        asm::dst(asm::COLOR_OUT, 0, 0xF),
        source,
        0x0000_FFFF,
    ]);
    tokens
}

/// Stages that show one input or constant register unmodified: 1 (c21, the ambient cube's first
/// register), 7 (c27, the first light register), 8 (c22), 11 (the raw vertex normal v1) and 12 to
/// 14 (c58..c60, the model matrix rows).
fn raw_register_stage(stage: u32) -> Option<u32> {
    use asm::{CONST, INPUT, src};
    match stage {
        1 => Some(src(CONST, AMBIENT_CUBE)),
        7 => Some(src(CONST, 27)),
        8 => Some(src(CONST, AMBIENT_CUBE + 1)),
        11 => Some(src(INPUT, 1)),
        12..=14 => Some(src(CONST, MODEL_MATRIX + stage - 12)),
        _ => None,
    }
}

fn lit_vertex_tokens(stage: u32, lights: u32) -> Vec<u32> {
    use asm::{ADD, CONST, MOV, MUL, SLT, TEMP, dst, neg, op, src, src_c};
    let mut t = vertex_prologue();
    if let Some(source) = raw_register_stage(stage) {
        return finish_with(t, source);
    }
    push_decode_normal(&mut t);
    if stage == 15 {
        // Diagnostic stage 15: the decoded model-space normal to colour 0.
        return finish_with(t, src(TEMP, DECODED_NORMAL));
    }
    if stage == 18 {
        // Diagnostic stage 18: only the first world-normal row (`dp3` of the decoded normal with
        // c58), the other components zero.
        t.extend([
            op(asm::DP3, 3),
            dst(TEMP, 0, 1),
            src(TEMP, DECODED_NORMAL),
            src(CONST, MODEL_MATRIX),
            op(MOV, 2),
            dst(TEMP, 0, 0xE),
            src_c(CONST, 0, 0),
        ]);
        return finish_with(t, src(TEMP, 0));
    }
    push_world_normal(&mut t, stage == 10);
    if stage == 19 {
        // Diagnostic stage 19: all three rows, no normalisation.
        t.extend([op(MOV, 2), dst(TEMP, 0, 8), src_c(TEMP, 0, 0)]);
        return finish_with(t, src(TEMP, 0));
    }
    // Complete r0 (w is unused) so that no instruction reads an unwritten component.
    t.extend([op(MOV, 2), dst(TEMP, 0, 8), src_c(TEMP, 0, 0)]);
    // `nrm` must not write the register it reads (the decode's `nrm` uses two registers and is
    // accepted), so normalise into r7 and copy back.
    t.extend([
        op(asm::NRM, 2),
        dst(TEMP, 7, 7),
        src(TEMP, 0),
        op(MOV, 2),
        dst(TEMP, 0, 7),
        src(TEMP, 7),
    ]);
    if stage == 2 {
        // Ladder stage 2: the world normal to colour 0.
        return finish_with(t, src(TEMP, 0));
    }
    // r1 = n * n
    t.extend([op(MUL, 3), dst(TEMP, 1, 0xF), src(TEMP, 0), src(TEMP, 0)]);
    if stage == 3 {
        // Ladder stage 3: n * n to colour 0.
        return finish_with(t, src(TEMP, 1));
    }
    // r2 = (n < 0) per component, using r2 = n + (-n) as zero (no `sub`: see `asm::neg`)
    t.extend([
        op(ADD, 3),
        dst(TEMP, 2, 0xF),
        src(TEMP, 0),
        neg(src(TEMP, 0)),
    ]);
    if stage == 4 {
        // Ladder stage 4: the zero vector from `sub` to colour 0.
        return finish_with(t, src(TEMP, 2));
    }
    t.extend([op(SLT, 3), dst(TEMP, 2, 0xF), src(TEMP, 0), src(TEMP, 2)]);
    if stage == 5 {
        // Ladder stage 5: the "is negative" mask to colour 0.
        return finish_with(t, src(TEMP, 2));
    }
    if stage == 22 {
        // Diagnostic stage 22: the local lights only (no ambient cube).
        t.extend([op(MOV, 2), dst(TEMP, 4, 0xF), src_c(CONST, 0, 0)]);
    } else {
        push_ambient_cube(&mut t, if stage == 6 { 1 } else { 3 });
    }
    push_lights(&mut t, lights);
    finish_lit(t, stage)
}

/// r4 = sum over `axes` of `n_axis^2 * lerp(positive face, negative face, r2.axis)`: the ambient
/// cube lighting, from r0 (world normal), r1 (n * n) and r2 (the "is negative" mask).
fn push_ambient_cube(t: &mut Vec<u32>, axes: u32) {
    use asm::{ADD, CONST, MAD, MOV, MUL, TEMP, dst, neg, op, src, src_c};
    for axis in 0..axes {
        let positive = AMBIENT_CUBE + axis * 2;
        t.extend([op(MOV, 2), dst(TEMP, 3, 0xF), src(CONST, positive + 1)]);
        t.extend([
            op(ADD, 3),
            dst(TEMP, 3, 0xF),
            src(TEMP, 3),
            neg(src(CONST, positive)),
        ]);
        t.extend([
            op(MAD, 4),
            dst(TEMP, 3, 0xF),
            src_c(TEMP, 2, axis),
            src(TEMP, 3),
            src(CONST, positive),
        ]);
        if axis == 0 {
            t.extend([
                op(MUL, 3),
                dst(TEMP, 4, 0xF),
                src(TEMP, 3),
                src_c(TEMP, 1, 0),
            ]);
        } else {
            t.extend([
                op(MAD, 4),
                dst(TEMP, 4, 0xF),
                src(TEMP, 3),
                src_c(TEMP, 1, axis),
                src(TEMP, 4),
            ]);
        }
    }
}

/// The first register of the engine's light constants (`cLightInfo`), five registers a light.
const LIGHT_INFO: u32 = 27;
/// Registers per light: colour and directional flag, direction and spot flag, position, spot
/// parameters, attenuation.
const LIGHT_STRIDE: u32 = 5;
/// The most lights the lit shader evaluates (the stock `vs_2_0` variants stop at two).
pub const MAX_LIGHTS: u32 = 2;
/// The constant holding a tiny positive number, defined by the shader (for the spot `pow`).
const TINY: u32 = 20;
/// The constant holding the light array stride, for the `vs_3_0` loop counter.
const LIGHT_STEP: u32 = 19;

/// Adds `lights` local lights to r4, from the engine's light constants, using the same formula as
/// the stock one-light variant (read from the shipped `.vcs`): point, spot and directional lights
/// share it, selected by flags in the constants. Reads r0 (world normal) and writes r1 to r3 and
/// r8 to r11. A vertex shader instruction may read only one constant register, so every step
/// has at most one.
fn push_lights(t: &mut Vec<u32>, lights: u32) {
    if lights == 0 {
        return;
    }
    push_world_position(t);
    for light in 0..lights.min(MAX_LIGHTS) {
        push_one_light(t, LIGHT_INFO + light * LIGHT_STRIDE);
    }
}

/// r8 = the world position of the vertex (w = 1).
fn push_world_position(t: &mut Vec<u32>) {
    push_world_position_into(t, 8);
}

/// Writes the world position of the vertex (w = 1) to temporary `register`.
fn push_world_position_into(t: &mut Vec<u32>, register: u32) {
    use asm::{CONST, INPUT, MOV, TEMP, dst, op, src, src_c};
    const DP4: u32 = 9;
    for row in 0..3 {
        t.extend([
            op(DP4, 3),
            dst(TEMP, register, 1 << row),
            src(INPUT, 0),
            src(CONST, MODEL_MATRIX + row),
        ]);
    }
    t.extend([op(MOV, 2), dst(TEMP, register, 8), src_c(CONST, 0, 1)]);
}

/// Adds the light whose five registers start at `b` to r4 (see [`push_lights`]).
fn push_one_light(t: &mut Vec<u32>, b: u32) {
    use asm::{ADD, MUL, TEMP, dst, neg, op, src, src_c};
    const RSQ: u32 = 7;
    t.extend([
        // r9 = light position - vertex; r10.x = distance squared, r10.y = 1 / distance
        op(ADD, 3),
        dst(TEMP, 9, 0xF),
        src(asm::CONST, b + 2),
        neg(src(TEMP, 8)),
        op(asm::DP3, 3),
        dst(TEMP, 10, 1),
        src(TEMP, 9),
        src(TEMP, 9),
        op(RSQ, 2),
        dst(TEMP, 10, 2),
        src_c(TEMP, 10, 0),
        // r11 = unit vector to the light
        op(MUL, 3),
        dst(TEMP, 11, 0xF),
        src(TEMP, 9),
        src_c(TEMP, 10, 1),
    ]);
    push_spot(t, b);
    push_attenuation(t, b);
    push_light_sum(t, b);
}

/// Light `b`: r2.x = the spot factor `min(max((cos - c.z) * c.w, tiny) ^ c.x, 1)`, from r11.
fn push_spot(t: &mut Vec<u32>, b: u32) {
    use asm::{ADD, CONST, MUL, TEMP, dst, neg, op, src, src_c};
    const MAX: u32 = 0x0B;
    const MIN: u32 = 0x0A;
    const POW: u32 = 0x20;
    t.extend([
        op(asm::DP3, 3),
        dst(TEMP, 1, 1),
        src(CONST, b + 1),
        neg(src(TEMP, 11)),
        op(ADD, 3),
        dst(TEMP, 1, 1),
        src_c(TEMP, 1, 0),
        neg(src_c(CONST, b + 3, 2)),
        op(MUL, 3),
        dst(TEMP, 1, 1),
        src_c(TEMP, 1, 0),
        src_c(CONST, b + 3, 3),
        op(MAX, 3),
        dst(TEMP, 1, 1),
        src_c(TEMP, 1, 0),
        src_c(CONST, TINY, 0),
        op(POW, 3),
        dst(TEMP, 2, 1),
        src_c(TEMP, 1, 0),
        src_c(CONST, b + 3, 0),
        op(MIN, 3),
        dst(TEMP, 2, 1),
        src_c(TEMP, 2, 0),
        src_c(CONST, 0, 1),
    ]);
}

/// Light `b`: r2.z = the attenuation, from r10 (distance squared, 1 / distance) and r2.x (spot).
fn push_attenuation(t: &mut Vec<u32>, b: u32) {
    use asm::{ADD, CONST, MAD, MUL, TEMP, dst, neg, op, src_c};
    const RCP: u32 = 6;
    t.extend([
        // r1.x = distance, r1.y = c.x + c.y * d + c.z * d^2, r1.z = 1 / r1.y
        op(MUL, 3),
        dst(TEMP, 1, 1),
        src_c(TEMP, 10, 0),
        src_c(TEMP, 10, 1),
        op(MUL, 3),
        dst(TEMP, 1, 2),
        src_c(TEMP, 1, 0),
        src_c(CONST, b + 4, 1),
        op(MAD, 4),
        dst(TEMP, 1, 2),
        src_c(TEMP, 10, 0),
        src_c(CONST, b + 4, 2),
        src_c(TEMP, 1, 1),
        op(ADD, 3),
        dst(TEMP, 1, 2),
        src_c(TEMP, 1, 1),
        src_c(CONST, b + 4, 0),
        op(RCP, 2),
        dst(TEMP, 1, 4),
        src_c(TEMP, 1, 1),
        // r2.y = attenuation with the spot term when the spot flag (c(b+1).w) is set
        op(ADD, 3),
        dst(TEMP, 2, 2),
        src_c(TEMP, 2, 0),
        neg(src_c(CONST, 0, 1)),
        op(MUL, 3),
        dst(TEMP, 2, 2),
        src_c(TEMP, 2, 1),
        src_c(CONST, b + 1, 3),
        op(MAD, 4),
        dst(TEMP, 2, 2),
        src_c(TEMP, 1, 2),
        src_c(TEMP, 2, 1),
        src_c(TEMP, 1, 2),
        // r2.z = no attenuation when the directional flag (c(b).w) is set
        op(ADD, 3),
        dst(TEMP, 2, 4),
        neg(src_c(TEMP, 2, 1)),
        src_c(CONST, 0, 1),
        op(MAD, 4),
        dst(TEMP, 2, 4),
        src_c(CONST, b, 3),
        src_c(TEMP, 2, 2),
        src_c(TEMP, 2, 1),
    ]);
}

/// Light `b`: adds `max(n . l, 0) * attenuation * colour` to r4 (r0 world normal, r2.z
/// attenuation, r11 unit vector to the light).
fn push_light_sum(t: &mut Vec<u32>, b: u32) {
    use asm::{ADD, CONST, MAD, MUL, TEMP, dst, neg, op, src, src_c};
    const MAX: u32 = 0x0B;
    t.extend([
        // r3 = direction to the light: -direction for a directional light
        op(ADD, 3),
        dst(TEMP, 3, 0xF),
        neg(src(TEMP, 11)),
        neg(src(CONST, b + 1)),
        op(MAD, 4),
        dst(TEMP, 3, 0xF),
        src_c(CONST, b, 3),
        src(TEMP, 3),
        src(TEMP, 11),
        op(asm::DP3, 3),
        dst(TEMP, 3, 1),
        src(TEMP, 0),
        src(TEMP, 3),
        op(MAX, 3),
        dst(TEMP, 3, 1),
        src_c(TEMP, 3, 0),
        src_c(CONST, 0, 0),
        op(MUL, 3),
        dst(TEMP, 3, 2),
        src_c(TEMP, 3, 0),
        src_c(TEMP, 2, 2),
        op(MAD, 4),
        dst(TEMP, 4, 0xF),
        src(CONST, b),
        src_c(TEMP, 3, 1),
        src(TEMP, 4),
    ]);
}

/// The end of the full shader: the lighting sum in r4 goes to the output (colour 0, or texture
/// coordinate 1 for stages 20 and 21, as in the stock shader where it is not limited to 0..1).
fn finish_lit(mut t: Vec<u32>, stage: u32) -> Vec<u32> {
    use asm::{COLOR_OUT, MOV, TEMP, dst, op, src};
    // oD0 = r4 (every component of every temporary has been written). Diagnostic stages 16
    // and 17 run everything above but show the decoded model-space normal (r5) or the world
    // normal (r0) instead, to tell an early exit apart from the decode itself.
    let shown = match stage {
        16 => DECODED_NORMAL,
        17 => 0,
        _ => 4,
    };
    // Stages 20 and 21 write the lighting to texture coordinate 1, as the stock shader does
    // (its lighting is not limited to 0..1 like a colour output).
    let output = if stage >= 20 {
        dst(asm::TEXCOORD_OUT, 1, 0xF)
    } else {
        dst(COLOR_OUT, 0, 0xF)
    };
    t.extend([op(MOV, 2), output, src(TEMP, shown)]);
    t.push(0x0000_FFFF);
    t
}

/// `ps_2_0`: texture times `c0` times the interpolated lighting colour.
/// Register 1 of the scaled pixel shader: the light scale, set from the module on every draw.
const LIGHT_SCALE_CONSTANT: u32 = 1;

/// Register 30: `cLightScale` for the engine's shaders (the scaled shader reads what the engine
/// puts there); the gamma shader defines it itself as 1/2.2.
const GAMMA_CONSTANT: u32 = 30;

fn lit_pixel_tokens() -> Vec<u32> {
    use asm::{CONST, DEF, INPUT, MOV, MUL, PIXEL_OUT, TEMP, TEXTURE, dst, op, src, src_c};
    let mut t = vec![
        0xFFFF_0200,
        op(0x1F, 2),
        0x8000_0000,
        dst(INPUT, 0, 0xF),
        op(0x1F, 2),
        0x8000_0000,
        dst(TEXTURE, 0, 3),
        op(0x1F, 2),
        0x9000_0000,
        0xA00F_0800,
        // def c30 = 1/2.2: the engine's lighting is linear, the texture is sampled as stored
        // (gamma), so the lighting is gamma-encoded before it multiplies the texture.
        op(DEF, 5),
        dst(CONST, GAMMA_CONSTANT, 0xF),
    ];
    t.extend([1.0_f32 / 2.2; 4].map(f32::to_bits));
    t.extend([
        op(0x42, 3),
        dst(TEMP, 0, 0xF),
        src(TEXTURE, 0),
        0xA0E4_0800,
        op(MUL, 3),
        dst(TEMP, 0, 0xF),
        src(TEMP, 0),
        src(CONST, 0),
    ]);
    // r1.xyz = pow(v0.xyz, 1/2.2), one component at a time (pow takes a replicated scalar)
    for component in 0..3 {
        t.extend([
            op(0x20, 3),
            dst(TEMP, 1, 1 << component),
            src_c(INPUT, 0, component),
            src_c(CONST, GAMMA_CONSTANT, 0),
        ]);
    }
    t.extend([
        op(MUL, 3),
        dst(TEMP, 0, 7),
        src(TEMP, 0),
        src(TEMP, 1),
        op(MOV, 2),
        dst(PIXEL_OUT, 0, 0xF),
        src(TEMP, 0),
        0x0000_FFFF,
    ]);
    t
}

/// The pixel shader of the stock structure: `texture * tint * lighting(t1) * scale`, with the
/// scale from register 1 (the stock shader reads the engine's `c30.x`, which is not set for us).
fn lit_scaled_pixel_tokens() -> Vec<u32> {
    use asm::{CONST, MOV, MUL, PIXEL_OUT, TEMP, TEXTURE, dst, op, src, src_c};
    vec![
        0xFFFF_0200,
        op(0x1F, 2),
        0x8000_0000,
        dst(TEXTURE, 0, 3),
        op(0x1F, 2),
        0x8000_0000,
        dst(TEXTURE, 1, 7),
        op(0x1F, 2),
        0x9000_0000,
        0xA00F_0800,
        op(0x42, 3),
        dst(TEMP, 0, 0xF),
        src(TEXTURE, 0),
        0xA0E4_0800,
        op(MUL, 3),
        dst(TEMP, 0, 0xF),
        src(TEMP, 0),
        src(CONST, 0),
        op(MUL, 3),
        dst(TEMP, 0, 7),
        src(TEMP, 0),
        src(TEXTURE, 1),
        op(MUL, 3),
        dst(TEMP, 0, 7),
        src(TEMP, 0),
        src_c(CONST, LIGHT_SCALE_CONSTANT, 0),
        op(MOV, 2),
        dst(PIXEL_OUT, 0, 0xF),
        src(TEMP, 0),
        0x0000_FFFF,
    ]
}

/// Diagnostic pixel shader: the engine's `c30` (`cLightScale`) halved, as the colour.
fn lit_scale_show_pixel_tokens() -> Vec<u32> {
    use asm::{CONST, DEF, MOV, MUL, PIXEL_OUT, TEMP, dst, op, src};
    let mut t = vec![0xFFFF_0200, op(DEF, 5), dst(CONST, 31, 0xF)];
    t.extend([0.5_f32, 0.5, 0.5, 1.0].map(f32::to_bits));
    t.extend([
        op(MOV, 2),
        dst(TEMP, 1, 0xF),
        src(CONST, 31),
        op(MUL, 3),
        dst(TEMP, 0, 7),
        src(CONST, GAMMA_CONSTANT),
        src(TEMP, 1),
        op(MOV, 2),
        dst(TEMP, 0, 8),
        asm::src_c(CONST, 31, 3),
        op(MOV, 2),
        dst(PIXEL_OUT, 0, 0xF),
        src(TEMP, 0),
        0x0000_FFFF,
    ]);
    t
}

/// `vs_2_0`: transforms position by `c4..c7` (`cModelViewProj`, set by the engine) and passes
/// texcoord 0 through.
///
/// ```text
/// dcl_position v0
/// dcl_texcoord0 v1
/// dp4 oPos.x, v0, c4
/// dp4 oPos.y, v0, c5
/// dp4 oPos.z, v0, c6
/// dp4 oPos.w, v0, c7
/// mov oT0.xy, v1
/// ```
const TEST_VERTEX_TOKENS: [u32; 27] = [
    0xFFFE_0200,
    0x0200_001F,
    0x8000_0000,
    0x900F_0000,
    0x0200_001F,
    0x8000_0005,
    0x900F_0001,
    0x0300_0009,
    0xC001_0000,
    0x90E4_0000,
    0xA0E4_0004,
    0x0300_0009,
    0xC002_0000,
    0x90E4_0000,
    0xA0E4_0005,
    0x0300_0009,
    0xC004_0000,
    0x90E4_0000,
    0xA0E4_0006,
    0x0300_0009,
    0xC008_0000,
    0x90E4_0000,
    0xA0E4_0007,
    0x0200_0001,
    0xE003_0000,
    0x90E4_0001,
    0x0000_FFFF,
];

/// `ps_2_0`: samples `s0` at texcoord 0 and multiplies by `c0` (`$color` and `$alpha`).
///
/// ```text
/// dcl t0.xy
/// dcl_2d s0
/// texld r0, t0, s0
/// mul r0, r0, c0
/// mov oC0, r0
/// ```
const TEST_PIXEL_TOKENS: [u32; 19] = [
    0xFFFF_0200,
    0x0200_001F,
    0x8000_0000,
    0xB003_0000,
    0x0200_001F,
    0x9000_0000,
    0xA00F_0800,
    0x0300_0042,
    0x800F_0000,
    0xB0E4_0000,
    0xA0E4_0800,
    0x0300_0005,
    0x800F_0000,
    0x80E4_0000,
    0xA0E4_0000,
    0x0200_0001,
    0x800F_0800,
    0x80E4_0000,
    0x0000_FFFF,
];

/// `vs_3_0` copy of [`TEST_VERTEX_TOKENS`]. Shader model 3.0 declares its outputs too, and
/// writes them through output registers (type 6) instead of the 2.0 position/texcoord ones.
///
/// ```text
/// dcl_position v0
/// dcl_texcoord0 v1
/// dcl_position o0
/// dcl_texcoord0 o1
/// dp4 o0.x, v0, c4
/// dp4 o0.y, v0, c5
/// dp4 o0.z, v0, c6
/// dp4 o0.w, v0, c7
/// mov o1, v1
/// ```
fn test_vertex_tokens_30() -> Vec<u32> {
    use asm::{CONST, DP4, INPUT, MOV, TEXCOORD_OUT, dst, op, src};
    let dcl = |usage: u32, register: u32| [op(0x1F, 2), 0x8000_0000 | usage, register];
    let mut t = vec![0xFFFE_0300];
    t.extend(dcl(0, 0x900F_0000));
    t.extend(dcl(5, 0x900F_0001));
    t.extend(dcl(0, dst(TEXCOORD_OUT, 0, 0xF)));
    t.extend(dcl(5, dst(TEXCOORD_OUT, 1, 0xF)));
    for row in 0..4 {
        t.extend([
            op(DP4, 3),
            dst(TEXCOORD_OUT, 0, 1 << row),
            src(INPUT, 0),
            src(CONST, 4 + row),
        ]);
    }
    t.extend([
        op(MOV, 2),
        dst(TEXCOORD_OUT, 1, 0xF),
        src(INPUT, 1),
        0x0000_FFFF,
    ]);
    t
}

/// `ps_3_0` copy of [`TEST_PIXEL_TOKENS`]: the texture coordinate arrives in an input register.
///
/// ```text
/// dcl_texcoord0 v0
/// dcl_2d s0
/// texld r0, v0, s0
/// mul r0, r0, c0
/// mov oC0, r0
/// ```
const TEST_PIXEL_TOKENS_30: [u32; 19] = [
    0xFFFF_0300,
    0x0200_001F,
    0x8000_0005,
    0x900F_0000,
    0x0200_001F,
    0x9000_0000,
    0xA00F_0800,
    0x0300_0042,
    0x800F_0000,
    0x90E4_0000,
    0xA0E4_0800,
    0x0300_0005,
    0x800F_0000,
    0x80E4_0000,
    0xA0E4_0000,
    0x0200_0001,
    0x800F_0800,
    0x80E4_0000,
    0x0000_FFFF,
];

/// `vs_3_0` diagnostic: `rep i0` adds a quarter to the red channel per iteration, so the colour
/// is `(i0 / 4, 0, 1, 1)`; blue means `i0` is 0.
///
/// ```text
/// def c20, 0.25, 0, 0, 0
/// def c21, 0, 0, 1, 1
/// dcl_position v0
/// dcl_position o0
/// dcl_color0 o1
/// mov r0, c21
/// rep i0
///   add r0.x, r0.x, c20.x
/// endrep
/// dp4 o0.x, v0, c4  (and y, z, w with c5 to c7)
/// mov o1, r0
/// ```
fn count_vertex_tokens_30() -> Vec<u32> {
    use asm::{ADD, CONST, DEF, DP4, INPUT, MOV, TEMP, TEXCOORD_OUT, dst, op, src, src_c};
    let dcl = |usage: u32, register: u32| [op(0x1F, 2), 0x8000_0000 | usage, register];
    let mut t = vec![0xFFFE_0300];
    for (register, values) in [(20, [0.25_f32, 0.0, 0.0, 0.0]), (21, [0.0, 0.0, 1.0, 1.0])] {
        t.extend([op(DEF, 5), dst(CONST, register, 0xF)]);
        t.extend(values.map(f32::to_bits));
    }
    t.extend(dcl(0, dst(INPUT, 0, 0xF)));
    t.extend(dcl(0, dst(TEXCOORD_OUT, 0, 0xF)));
    t.extend(dcl(10, dst(TEXCOORD_OUT, 1, 0xF)));
    t.extend([op(MOV, 2), dst(TEMP, 0, 0xF), src(CONST, 21)]);
    // rep i0: an integer constant register (type 7)
    t.extend([op(0x26, 1), 0xF0E4_0000]);
    t.extend([
        op(ADD, 3),
        dst(TEMP, 0, 1),
        src_c(TEMP, 0, 0),
        src_c(CONST, 20, 0),
    ]);
    t.push(0x0000_0027);
    for row in 0..4 {
        t.extend([
            op(DP4, 3),
            dst(TEXCOORD_OUT, 0, 1 << row),
            src(INPUT, 0),
            src(CONST, 4 + row),
        ]);
    }
    t.extend([
        op(MOV, 2),
        dst(TEXCOORD_OUT, 1, 0xF),
        src(TEMP, 0),
        0x0000_FFFF,
    ]);
    t
}

/// `ps_3_0`: outputs the interpolated colour.
const COUNT_PIXEL_TOKENS_30: [u32; 8] = [
    0xFFFF_0300,
    0x0200_001F,
    0x8000_000A,
    0x900F_0000,
    0x0200_0001,
    0x800F_0800,
    0x90E4_0000,
    0x0000_FFFF,
];

/// A register token reading one of the five registers of a light, in the form the stock
/// shaders use for the light array.
const fn is_light_register(token: u32) -> bool {
    use asm::CONST;
    let kind = ((token >> 28) & 7) | (((token >> 11) & 3) << 3);
    let number = token & 0x7FF;
    token & 0x8000_0000 != 0
        && kind == CONST
        && number >= LIGHT_INFO
        && number < LIGHT_INFO + LIGHT_STRIDE
}

/// Rewrites the source operands that read light registers `c27` to `c31` so that they are
/// indexed by `a0.x`, as the stock `vs_3_0` does: the register token gets the relative flag
/// (bit 13) and is followed by the address register token (`a0.x`), which also counts toward
/// the instruction's length.
fn relative_light_registers(body: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(body.len() + 16);
    let mut at = 0;
    while let Some(&opcode) = body.get(at) {
        let length = ((opcode >> 24) & 0xF) as usize;
        let operands = body.get(at + 1..=at + length).unwrap_or_default();
        let indexed = operands.iter().filter(|&&t| is_light_register(t)).count();
        // The length field is 4 bits wide: at most 15 tokens.
        out.push((opcode & 0xF0FF_FFFF) | (((length + indexed) as u32) << 24));
        for &token in operands {
            if is_light_register(token) {
                out.extend([token | 0x2000, 0xB000_0000]);
            } else {
                out.push(token);
            }
        }
        at += 1 + length;
    }
    out
}

/// `vs_3_0` lit vertex shader, written the way the stock one is: a single shader that loops over
/// the lights, `rep i0` (the engine's light count register, `g_nLightCountRegister`), indexing
/// the light array `c27..` with `a0`. Everything else is the 2.0 lighting maths: decode the
/// vertex normal, rotate it by the model matrix, add the ambient cube, then the lights.
///
/// Shader model 3.0 declares its outputs, so the interpolants are `o1` (texture coordinate) and
/// `o2` (the lighting, unclamped, as the 2.0 shader sends it).
fn lit_vertex_tokens_30() -> Vec<u32> {
    use asm::{
        ADD, CONST, DEF, DP4, INPUT, MOV, NRM, SLT, TEMP, TEXCOORD_OUT, dst, neg, op, src, src_c,
    };
    let dcl = |usage: u32, register: u32| [op(0x1F, 2), usage, register];
    let mut t = vec![0xFFFE_0300];
    for (register, values) in [
        (0, [0.0_f32, 1.0, 0.0, 0.0]),
        (1, [-128.0, -64.0, 1.0 / 63.0, 1.0]),
        (2, [-2.0, 1.0, 0.0, 0.0]),
        (LIGHT_STEP, [5.0, 0.0, 0.0, 0.0]),
        (TINY, [0.0001, 0.0, 0.0, 0.0]),
    ] {
        t.extend([op(DEF, 5), dst(CONST, register, 0xF)]);
        t.extend(values.map(f32::to_bits));
    }
    t.extend(dcl(0x8000_0000, dst(INPUT, 0, 0xF)));
    t.extend(dcl(0x8000_0003, dst(INPUT, 1, 0xF)));
    t.extend(dcl(0x8000_0005, dst(INPUT, 2, 0xF)));
    t.extend(dcl(0x8000_0000, dst(TEXCOORD_OUT, 0, 0xF)));
    t.extend(dcl(0x8000_0005, dst(TEXCOORD_OUT, 1, 3)));
    t.extend(dcl(0x8001_0005, dst(TEXCOORD_OUT, 2, 0xF)));
    for row in 0..4 {
        t.extend([
            op(DP4, 3),
            dst(TEXCOORD_OUT, 0, 1 << row),
            src(INPUT, 0),
            src(CONST, 4 + row),
        ]);
    }
    t.extend([op(MOV, 2), dst(TEXCOORD_OUT, 1, 3), src(INPUT, 2)]);
    push_decode_normal(&mut t);
    push_world_normal(&mut t, false);
    t.extend([
        op(MOV, 2),
        dst(TEMP, 0, 8),
        src_c(TEMP, 0, 0),
        op(NRM, 2),
        dst(TEMP, 7, 7),
        src(TEMP, 0),
        op(MOV, 2),
        dst(TEMP, 0, 7),
        src(TEMP, 7),
        // r1 = n * n; r2 = (n < 0)
        op(asm::MUL, 3),
        dst(TEMP, 1, 0xF),
        src(TEMP, 0),
        src(TEMP, 0),
        op(ADD, 3),
        dst(TEMP, 2, 0xF),
        src(TEMP, 0),
        neg(src(TEMP, 0)),
        op(SLT, 3),
        dst(TEMP, 2, 0xF),
        src(TEMP, 0),
        src(TEMP, 2),
    ]);
    push_ambient_cube(&mut t, 3);
    push_world_position(&mut t);
    // r12.x = the offset of the current light in the array, in registers
    t.extend([op(MOV, 2), dst(TEMP, 12, 1), src_c(CONST, 0, 0)]);
    t.extend([op(0x26, 1), 0xF0E4_0000]);
    // mova a0.x, r12.x
    t.extend([op(0x2E, 2), 0xB001_0000, src_c(TEMP, 12, 0)]);
    let mut body = Vec::new();
    push_one_light(&mut body, LIGHT_INFO);
    t.extend(relative_light_registers(&body));
    t.extend([
        op(ADD, 3),
        dst(TEMP, 12, 1),
        src_c(TEMP, 12, 0),
        src_c(CONST, LIGHT_STEP, 0),
        0x0000_0027,
        op(MOV, 2),
        dst(TEXCOORD_OUT, 2, 0xF),
        src(TEMP, 4),
        0x0000_FFFF,
    ]);
    t
}

/// `ps_3_0` lit pixel shader: the texture times `c0` times the interpolated lighting times the
/// light scale in `c1`, as the 2.0 pixel shader does.
fn lit_pixel_tokens_30() -> Vec<u32> {
    use asm::{CONST, INPUT, MOV, MUL, PIXEL_OUT, TEMP, dst, op, src, src_c};
    vec![
        0xFFFF_0300,
        op(0x1F, 2),
        0x8000_0005,
        dst(INPUT, 0, 0xF),
        op(0x1F, 2),
        0x8001_0005,
        dst(INPUT, 1, 0xF),
        op(0x1F, 2),
        0x9000_0000,
        0xA00F_0800,
        op(0x42, 3),
        dst(TEMP, 0, 0xF),
        src(INPUT, 0),
        0xA0E4_0800,
        op(MUL, 3),
        dst(TEMP, 0, 0xF),
        src(TEMP, 0),
        src(CONST, 0),
        op(MUL, 3),
        dst(TEMP, 0, 7),
        src(TEMP, 0),
        src(INPUT, 1),
        op(MUL, 3),
        dst(TEMP, 0, 7),
        src(TEMP, 0),
        src_c(CONST, LIGHT_SCALE_CONSTANT, 0),
        op(MOV, 2),
        dst(PIXEL_OUT, 0, 0xF),
        src(TEMP, 0),
        0x0000_FFFF,
    ]
}

/// First vertex shader constant of the flashlight pass.
///
/// The light's position (`xyz`) comes first, then the four rows of the world-to-texture matrix. The stock flashlight vertex shaders use the same
/// registers (48 and 49 to 52, read from their constant tables).
pub const FLASHLIGHT_VERTEX_CONSTANT: u32 = 48;
/// Pixel shader constant of the flashlight's attenuation: constant, linear and quadratic terms
/// and the far plane, as the stock flashlight pixel shaders read it (`g_FlashlightAttenuation`).
pub const FLASHLIGHT_ATTENUATION_CONSTANT: u32 = 13;
/// Pixel shader constant of the flashlight's colour (`cFlashlightColor` in the stock shaders).
pub const FLASHLIGHT_COLOR_CONSTANT: u32 = 28;

/// `vs_2_0` of the flashlight pass: position and texcoord 0 as the lit shader, the world-space
/// normal in texcoord 2, the vector from the vertex to the light in texcoord 3 and the
/// projective texture coordinates (world position times the world-to-texture matrix) in
/// texcoord 1.
fn flashlight_vertex_tokens() -> Vec<u32> {
    use asm::{ADD, CONST, DP4, INPUT, MOV, TEMP, TEXCOORD_OUT, dst, neg, op, src, src_c};
    let mut t = vertex_prologue();
    push_decode_normal(&mut t);
    push_world_normal(&mut t, false);
    t.extend([op(MOV, 2), dst(TEXCOORD_OUT, 2, 7), src(TEMP, 0)]);
    // r7 = world position (model matrix rows c58..c60 applied to v0, w = 1)
    for row in 0..3 {
        t.extend([
            op(DP4, 3),
            dst(TEMP, 7, 1 << row),
            src(INPUT, 0),
            src(CONST, MODEL_MATRIX + row),
        ]);
    }
    t.extend([op(MOV, 2), dst(TEMP, 7, 8), src_c(CONST, 0, 1)]);
    // oT3.xyz = light position - world position
    t.extend([
        op(ADD, 3),
        dst(TEXCOORD_OUT, 3, 7),
        src(CONST, FLASHLIGHT_VERTEX_CONSTANT),
        neg(src(TEMP, 7)),
    ]);
    // oT1 = r7 * world-to-texture
    for row in 0..4 {
        t.extend([
            op(DP4, 3),
            dst(TEXCOORD_OUT, 1, 1 << row),
            src(TEMP, 7),
            src(CONST, FLASHLIGHT_VERTEX_CONSTANT + 1 + row),
        ]);
    }
    t.push(0x0000_FFFF);
    t
}

/// `vs_3_0` of the flashlight pass: the same outputs as the 2.0 shader, declared. Texture
/// coordinate 0 is `o1`, the projective coordinates (1) `o2`, the normal (2) `o3` and the
/// vector to the light (3) `o4`.
fn flashlight_vertex_tokens_30() -> Vec<u32> {
    use asm::{ADD, CONST, DEF, DP4, INPUT, MOV, TEMP, TEXCOORD_OUT, dst, neg, op, src};
    let dcl = |usage: u32, register: u32| [op(0x1F, 2), usage, register];
    let mut t = vec![0xFFFE_0300];
    for (register, values) in [
        (0, [0.0_f32, 1.0, 0.0, 0.0]),
        (1, [-128.0, -64.0, 1.0 / 63.0, 1.0]),
        (2, [-2.0, 1.0, 0.0, 0.0]),
    ] {
        t.extend([op(DEF, 5), dst(CONST, register, 0xF)]);
        t.extend(values.map(f32::to_bits));
    }
    t.extend(dcl(0x8000_0000, dst(INPUT, 0, 0xF)));
    t.extend(dcl(0x8000_0003, dst(INPUT, 1, 0xF)));
    t.extend(dcl(0x8000_0005, dst(INPUT, 2, 0xF)));
    t.extend(dcl(0x8000_0000, dst(TEXCOORD_OUT, 0, 0xF)));
    t.extend(dcl(0x8000_0005, dst(TEXCOORD_OUT, 1, 3)));
    t.extend(dcl(0x8001_0005, dst(TEXCOORD_OUT, 2, 0xF)));
    t.extend(dcl(0x8002_0005, dst(TEXCOORD_OUT, 3, 7)));
    t.extend(dcl(0x8003_0005, dst(TEXCOORD_OUT, 4, 7)));
    for row in 0..4 {
        t.extend([
            op(DP4, 3),
            dst(TEXCOORD_OUT, 0, 1 << row),
            src(INPUT, 0),
            src(CONST, 4 + row),
        ]);
    }
    t.extend([op(MOV, 2), dst(TEXCOORD_OUT, 1, 3), src(INPUT, 2)]);
    push_decode_normal(&mut t);
    push_world_normal(&mut t, false);
    t.extend([op(MOV, 2), dst(TEXCOORD_OUT, 3, 7), src(TEMP, 0)]);
    push_world_position_into(&mut t, 7);
    t.extend([
        op(ADD, 3),
        dst(TEXCOORD_OUT, 4, 7),
        src(CONST, FLASHLIGHT_VERTEX_CONSTANT),
        neg(src(TEMP, 7)),
    ]);
    for row in 0..4 {
        t.extend([
            op(DP4, 3),
            dst(TEXCOORD_OUT, 2, 1 << row),
            src(TEMP, 7),
            src(CONST, FLASHLIGHT_VERTEX_CONSTANT + 1 + row),
        ]);
    }
    t.push(0x0000_FFFF);
    t
}

/// `ps_2_0` of the flashlight pass: `texture * tint * (cookie * colour * N.L * attenuation)`,
/// with the cookie sampled projectively and the contribution cut off behind the projector and
/// beyond the far plane. The alpha is the texture's times the tint's, for alpha testing.
fn flashlight_pixel_tokens() -> Vec<u32> {
    flashlight_pixel_model(false)
}

/// `ps_3_0` of the flashlight pass: the same maths, with the interpolants declared by their
/// semantic and read from input registers.
fn flashlight_pixel_tokens_30() -> Vec<u32> {
    flashlight_pixel_model(true)
}

/// Builds the flashlight pixel shader for shader model 2.0 or 3.0. The two differ in how the
/// interpolants arrive (texture registers `t#` against declared input registers `v#`); the
/// lighting maths does not depend on the model.
fn flashlight_pixel_model(sm3: bool) -> Vec<u32> {
    use asm::{CONST, DEF, DP3, INPUT, MAX, NRM, TEMP, TEXLD, TEXTURE, dst, op, src, src_c};
    // Sampler 0 is the flashlight cookie, sampler 1 the base texture.
    let sampler = |n: u32| 0xA00F_0800 | n;
    let sampler_source = |n: u32| 0xA0E4_0800 | n;
    let tex = if sm3 { INPUT } else { TEXTURE };
    // texcoord n arrives with `mask` components in 2.0 and as a full register in 3.0
    let declare = |n: u32, mask: u32| {
        if sm3 {
            [op(0x1F, 2), 0x8000_0005 | (n << 16), dst(INPUT, n, 0xF)]
        } else {
            [op(0x1F, 2), 0x8000_0000, dst(TEXTURE, n, mask)]
        }
    };
    let mut t = vec![if sm3 { 0xFFFF_0300 } else { 0xFFFF_0200 }];
    t.extend(declare(0, 3));
    t.extend(declare(1, 0xF));
    t.extend(declare(2, 7));
    t.extend(declare(3, 7));
    t.extend([
        op(0x1F, 2),
        0x9000_0000,
        sampler(0),
        op(0x1F, 2),
        0x9000_0000,
        sampler(1),
        // c20 = (0, 1, 0, 0)
        op(DEF, 5),
        dst(CONST, 20, 0xF),
    ]);
    t.extend([0.0_f32, 1.0, 0.0, 0.0].map(f32::to_bits));
    // c21 = (2.5, 0, 0, 0): the far fall-off spans the last 40% of the range
    t.extend([op(DEF, 5), dst(CONST, 21, 0xF)]);
    t.extend([2.5_f32, 0.0, 0.0, 0.0].map(f32::to_bits));
    let project = op(TEXLD, 3) | (1 << 16);
    t.extend([
        // r0 = base texture, r1 = cookie (projective)
        op(TEXLD, 3),
        dst(TEMP, 0, 0xF),
        src(tex, 0),
        sampler_source(1),
        project,
        dst(TEMP, 1, 0xF),
        src(tex, 1),
        sampler_source(0),
        // r2 = normal, r3 = direction to the light, r4.x = max(N.L, 0)
        op(NRM, 2),
        dst(TEMP, 2, 7),
        src(tex, 2),
        op(NRM, 2),
        dst(TEMP, 3, 7),
        src(tex, 3),
        op(DP3, 3),
        dst(TEMP, 4, 1),
        src(TEMP, 2),
        src(TEMP, 3),
        op(MAX, 3),
        dst(TEMP, 4, 1),
        src(TEMP, 4),
        src_c(CONST, 20, 0),
    ]);
    t.extend(flashlight_attenuation_tokens(tex));
    t.extend(flashlight_output_tokens());
    t
}

/// Distance, attenuation and the two masks of the flashlight pixel shader: leaves
/// `N.L * attenuation * masks` in `r4.x`.
fn flashlight_attenuation_tokens(tex: u32) -> Vec<u32> {
    use asm::{
        ADD, CMP, CONST, DP3, MAD, MAX, MIN, MOV, MUL, RCP, RSQ, TEMP, dst, neg, op, src, src_c,
    };
    vec![
        // r5.x = d^2, r7.x = d
        op(DP3, 3),
        dst(TEMP, 5, 1),
        src(tex, 3),
        src(tex, 3),
        op(RSQ, 2),
        dst(TEMP, 6, 1),
        src_c(TEMP, 5, 0),
        op(RCP, 2),
        dst(TEMP, 7, 1),
        src_c(TEMP, 6, 0),
        // r8.x = saturate(constant + linear / d + quadratic / d^2), as the stock shader does
        op(MUL, 3),
        dst(TEMP, 8, 1),
        src_c(TEMP, 6, 0),
        src_c(CONST, FLASHLIGHT_ATTENUATION_CONSTANT, 1),
        op(MUL, 3),
        dst(TEMP, 5, 1),
        src_c(TEMP, 6, 0),
        src_c(TEMP, 6, 0),
        op(MAD, 4),
        dst(TEMP, 8, 1),
        src_c(TEMP, 5, 0),
        src_c(CONST, FLASHLIGHT_ATTENUATION_CONSTANT, 2),
        src_c(TEMP, 8, 0),
        op(ADD, 3),
        dst(TEMP, 8, 1),
        src_c(TEMP, 8, 0),
        src_c(CONST, FLASHLIGHT_ATTENUATION_CONSTANT, 0),
        op(MIN, 3),
        dst(TEMP, 8, 1),
        src_c(TEMP, 8, 0),
        src_c(CONST, 20, 1),
        // r10.x = the end fall-off, saturate((farZ - d) * 2.5 / farZ)
        op(RCP, 2),
        dst(TEMP, 5, 1),
        src_c(CONST, FLASHLIGHT_ATTENUATION_CONSTANT, 3),
        op(ADD, 3),
        dst(TEMP, 10, 1),
        src_c(CONST, FLASHLIGHT_ATTENUATION_CONSTANT, 3),
        neg(src_c(TEMP, 7, 0)),
        op(MUL, 3),
        dst(TEMP, 10, 1),
        src_c(TEMP, 10, 0),
        src_c(TEMP, 5, 0),
        op(MUL, 3),
        dst(TEMP, 10, 1),
        src_c(TEMP, 10, 0),
        src_c(CONST, 21, 0),
        op(MAX, 3),
        dst(TEMP, 10, 1),
        src_c(TEMP, 10, 0),
        src_c(CONST, 20, 0),
        op(MIN, 3),
        dst(TEMP, 10, 1),
        src_c(TEMP, 10, 0),
        src_c(CONST, 20, 1),
        // r11.x = 1 in front of the projector
        op(MOV, 2),
        dst(TEMP, 9, 0xF),
        src(CONST, 20),
        op(CMP, 4),
        dst(TEMP, 11, 1),
        src_c(tex, 1, 3),
        src_c(TEMP, 9, 1),
        src_c(TEMP, 9, 0),
        // r4.x = N.L * attenuation * masks
        op(MUL, 3),
        dst(TEMP, 4, 1),
        src_c(TEMP, 4, 0),
        src_c(TEMP, 8, 0),
        op(MUL, 3),
        dst(TEMP, 4, 1),
        src_c(TEMP, 4, 0),
        src_c(TEMP, 10, 0),
        op(MUL, 3),
        dst(TEMP, 4, 1),
        src_c(TEMP, 4, 0),
        src_c(TEMP, 11, 0),
    ]
}

/// The end of the flashlight pixel shader: the cookie, colour and `r4.x` combined with the base
/// texture and the tint.
fn flashlight_output_tokens() -> Vec<u32> {
    use asm::{CONST, MOV, MUL, PIXEL_OUT, TEMP, dst, op, src, src_c};
    vec![
        // r1.xyz = cookie * colour * r4.x; r0.xyz = base * tint * r1
        op(MUL, 3),
        dst(TEMP, 1, 7),
        src(TEMP, 1),
        src(CONST, FLASHLIGHT_COLOR_CONSTANT),
        op(MUL, 3),
        dst(TEMP, 1, 7),
        src(TEMP, 1),
        src_c(TEMP, 4, 0),
        op(MUL, 3),
        dst(TEMP, 0, 0xF),
        src(TEMP, 0),
        src(CONST, 0),
        op(MUL, 3),
        dst(TEMP, 0, 7),
        src(TEMP, 0),
        src(TEMP, 1),
        op(MOV, 2),
        dst(PIXEL_OUT, 0, 0xF),
        src(TEMP, 0),
        0x0000_FFFF,
    ]
}

fn to_bytes(tokens: &[u32]) -> Vec<u8> {
    tokens.iter().flat_map(|t| t.to_le_bytes()).collect()
}

/// The file of one lit vertex stage. Stages 20 and 22 evaluate local lights and carry one dynamic
/// combo per light count (0 to [`MAX_LIGHTS`]), chosen at draw time; the others have one.
fn stage_file(stage: u32) -> ShaderFile {
    if stage != 20 && stage != 22 {
        return single(to_bytes(&lit_vertex_tokens(stage, 0)));
    }
    ShaderFile {
        centroid_mask: 0,
        source_crc: 0,
        static_combos: vec![StaticCombo {
            id: 0,
            dynamic: (0..=MAX_LIGHTS)
                .map(|lights| DynamicCombo {
                    id: lights,
                    bytecode: to_bytes(&lit_vertex_tokens(stage, lights)),
                })
                .collect(),
        }],
    }
}

fn single(bytecode: Vec<u8>) -> ShaderFile {
    ShaderFile {
        centroid_mask: 0,
        source_crc: 0,
        static_combos: vec![StaticCombo {
            id: 0,
            dynamic: vec![DynamicCombo { id: 0, bytecode }],
        }],
    }
}

/// The shader files to install, as `(file name, contents)`.
///
/// # Errors
///
/// Never in practice: the streams are small constants that always fit in a block.
pub fn files() -> Result<Vec<(String, Vec<u8>)>, WriteError> {
    let vertex = single(to_bytes(&TEST_VERTEX_TOKENS));
    let pixel = single(to_bytes(&TEST_PIXEL_TOKENS));
    let lit_vertex = single(to_bytes(&lit_vertex_tokens(9, 0)));
    let lit_pixel = single(to_bytes(&lit_pixel_tokens()));
    let mut files = vec![
        (format!("{TEST_VERTEX_SHADER}.vcs"), vertex.to_bytes()?),
        (format!("{TEST_PIXEL_SHADER}.vcs"), pixel.to_bytes()?),
        (
            format!("{TEST_VERTEX_SHADER_30}.vcs"),
            single(to_bytes(&test_vertex_tokens_30())).to_bytes()?,
        ),
        (
            format!("{COUNT_VERTEX_SHADER_30}.vcs"),
            single(to_bytes(&count_vertex_tokens_30())).to_bytes()?,
        ),
        (
            format!("{COUNT_PIXEL_SHADER_30}.vcs"),
            single(to_bytes(&COUNT_PIXEL_TOKENS_30)).to_bytes()?,
        ),
        (
            format!("{LIT_VERTEX_SHADER_30}.vcs"),
            single(to_bytes(&lit_vertex_tokens_30())).to_bytes()?,
        ),
        (
            format!("{LIT_PIXEL_SHADER_30}.vcs"),
            single(to_bytes(&lit_pixel_tokens_30())).to_bytes()?,
        ),
        (
            format!("{FLASHLIGHT_VERTEX_SHADER_30}.vcs"),
            single(to_bytes(&flashlight_vertex_tokens_30())).to_bytes()?,
        ),
        (
            format!("{FLASHLIGHT_PIXEL_SHADER_30}.vcs"),
            single(to_bytes(&flashlight_pixel_tokens_30())).to_bytes()?,
        ),
        (
            format!("{TEST_PIXEL_SHADER_30}.vcs"),
            single(to_bytes(&TEST_PIXEL_TOKENS_30)).to_bytes()?,
        ),
        (format!("{LIT_VERTEX_SHADER}.vcs"), lit_vertex.to_bytes()?),
        (format!("{LIT_PIXEL_SHADER}.vcs"), lit_pixel.to_bytes()?),
        (
            format!("{LIT_SCALED_PIXEL_SHADER}.vcs"),
            single(to_bytes(&lit_scaled_pixel_tokens())).to_bytes()?,
        ),
        (
            format!("{LIT_SCALE_SHOW_PIXEL_SHADER}.vcs"),
            single(to_bytes(&lit_scale_show_pixel_tokens())).to_bytes()?,
        ),
    ];
    files.push((
        format!("{FLASHLIGHT_VERTEX_SHADER}.vcs"),
        single(to_bytes(&flashlight_vertex_tokens())).to_bytes()?,
    ));
    files.push((
        format!("{FLASHLIGHT_PIXEL_SHADER}.vcs"),
        single(to_bytes(&flashlight_pixel_tokens())).to_bytes()?,
    ));
    for (stage, name) in LIT_STAGE_NUMBERS.into_iter().zip(LIT_VERTEX_STAGES) {
        files.push((format!("{name}.vcs"), stage_file(stage).to_bytes()?));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Walks a token stream and checks the instruction lengths add up to the end token.
    fn well_formed(bytes: &[u8], version: u32) {
        let tokens: Vec<u32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect();
        assert_eq!(tokens[0], version);
        let mut at = 1;
        while tokens[at] != 0x0000_FFFF {
            let length = ((tokens[at] >> 24) & 0xF) as usize;
            // `endrep`, `endloop`, `else`, `endif` and `ret` take no operands.
            let bare = matches!(tokens[at] & 0xFFFF, 0x1C | 0x1D | 0x27 | 0x2A | 0x2B);
            assert!(
                length != 0 || bare,
                "instruction at token {at} has no operands"
            );
            at += 1 + length;
        }
        assert_eq!(at, tokens.len() - 1, "end token must be last");
    }

    /// The encoder must reproduce the register tokens of the hand-written streams that are
    /// known to work in game.
    #[test]
    fn encoder_matches_known_tokens() {
        use super::asm::{
            CONST, INPUT, PIXEL_OUT, POSITION_OUT, TEXCOORD_OUT, TEXTURE, dst, op, src,
        };
        assert_eq!(dst(POSITION_OUT, 0, 1), 0xC001_0000);
        assert_eq!(dst(TEXCOORD_OUT, 0, 3), 0xE003_0000);
        assert_eq!(dst(INPUT, 0, 0xF), 0x900F_0000);
        assert_eq!(src(INPUT, 1), 0x90E4_0001);
        assert_eq!(src(CONST, 4), 0xA0E4_0004);
        assert_eq!(dst(PIXEL_OUT, 0, 0xF), 0x800F_0800);
        assert_eq!(dst(TEXTURE, 0, 3), 0xB003_0000);
        assert_eq!(op(9, 3), 0x0300_0009);
    }

    /// Every named lit vertex shader must actually be generated (a missing one fails in game
    /// with "Couldn't load vertex shader").
    #[test]
    fn every_named_shader_is_generated() {
        let files = files().expect("shader files build");
        for name in LIT_VERTEX_STAGES {
            assert!(
                files.iter().any(|(file, _)| *file == format!("{name}.vcs")),
                "{name} is not generated"
            );
        }
    }

    #[test]
    fn token_streams_are_well_formed() {
        let files = files().unwrap();
        for (name, expected) in [
            (TEST_VERTEX_SHADER, 0xFFFE_0200),
            (TEST_PIXEL_SHADER, 0xFFFF_0200),
            (TEST_VERTEX_SHADER_30, 0xFFFE_0300),
            (TEST_PIXEL_SHADER_30, 0xFFFF_0300),
            (FLASHLIGHT_VERTEX_SHADER_30, 0xFFFE_0300),
            (FLASHLIGHT_PIXEL_SHADER_30, 0xFFFF_0300),
            (LIT_VERTEX_SHADER_30, 0xFFFE_0300),
            (LIT_PIXEL_SHADER_30, 0xFFFF_0300),
            (COUNT_VERTEX_SHADER_30, 0xFFFE_0300),
            (COUNT_PIXEL_SHADER_30, 0xFFFF_0300),
            (LIT_VERTEX_SHADER, 0xFFFE_0200),
            (LIT_PIXEL_SHADER, 0xFFFF_0200),
            (LIT_SCALED_PIXEL_SHADER, 0xFFFF_0200),
            (LIT_SCALE_SHOW_PIXEL_SHADER, 0xFFFF_0200),
            (FLASHLIGHT_VERTEX_SHADER, 0xFFFE_0200),
            (FLASHLIGHT_PIXEL_SHADER, 0xFFFF_0200),
        ] {
            let bytes = &files.iter().find(|(n, _)| n.starts_with(name)).unwrap().1;
            let parsed = ShaderFile::from_bytes(bytes).unwrap();
            let combo = &parsed.static_combos[0].dynamic[0];
            well_formed(&combo.bytecode, expected);
        }
    }
}
