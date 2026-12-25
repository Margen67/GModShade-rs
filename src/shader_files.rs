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
    /// Source register with an explicit swizzle byte (two bits per component, x first).
    pub(super) const fn swizzle(kind: u32, number: u32, swizzle: u32) -> u32 {
        reg(kind, number, swizzle)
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
    #[cfg(test)]
    pub(super) const TEXTURE: u32 = 3;
    pub(super) const TEXCOORD_OUT: u32 = 6;
    pub(super) const PIXEL_OUT: u32 = 8;
}

/// First of the three rows of the model-to-world matrix (`cModel`, register 58 in the stock
/// vertex shaders' constant tables).
const MODEL_MATRIX: u32 = 58;
/// First temporary of the three blended model matrix rows of the skinned vertex shaders
/// (`r20` to `r22`); `r23` and `r24` are scratch.
const SKIN_ROWS: u32 = 20;
/// Scratch temporary of the skinning prologue (`r23.xyz` holds the three blend weights, `r24`
/// the bone indices).
const SKIN_SCRATCH: u32 = 23;
/// Vertex shader constant the skinned shaders define: `x` = 765.006 (three registers per matrix
/// times the 255.002 that turns a normalised byte back into an integer), `y` = 1/32768 (the
/// scale of the compressed blend weights).
const SKIN_INDEX_SCALE: u32 = 18;
/// Input registers of the blend weights and bone indices in the skinned shaders.
const BLEND_WEIGHT_INPUT: u32 = 3;
const BLEND_INDEX_INPUT: u32 = 4;
/// First of the four rows of the view-projection matrix (`cViewProj`, register 8 in the stock
/// vertex shaders' constant tables).
const VIEW_PROJ: u32 = 8;

/// Vertex shader constant whose `x` the engine sets to the flex weight scale (`cFlexScale`,
/// register 3 in the stock vertex shaders' constant tables).
const FLEX_SCALE: u32 = 3;
/// Input registers of the flex deltas (`POSITION1` and `NORMAL1`).
const FLEX_POSITION_INPUT: u32 = 5;
const FLEX_NORMAL_INPUT: u32 = 6;
/// Temporary that holds the flexed model-space position (w = 1).
const FLEXED_POSITION: u32 = 19;

/// Which dynamic combo of a vertex shader to build.
#[derive(Clone, Copy)]
struct Combo {
    /// The mesh has compressed normals and blend weights (stock `COMPRESSED_VERTS`).
    compressed: bool,
    /// The mesh has bone weights and is skinned in the shader (stock `SKINNING`).
    skinned: bool,
}

impl Combo {
    /// The four combos in the order of their dynamic ids, `compressed + 2 * skinned` (what the
    /// module passes to `SetVertexShaderIndex`).
    const ALL: [Self; 4] = [
        Self {
            compressed: false,
            skinned: false,
        },
        Self {
            compressed: true,
            skinned: false,
        },
        Self {
            compressed: false,
            skinned: true,
        },
        Self {
            compressed: true,
            skinned: true,
        },
    ];
}

/// Declares the flex delta inputs: `POSITION1`, and `NORMAL1` for shaders that use the normal.
/// Like every declaration it must precede the first arithmetic instruction.
fn push_flex_declarations(t: &mut Vec<u32>, normal: bool) {
    use asm::{INPUT, dst, op};
    t.extend([
        op(0x1F, 2),
        0x8001_0000,
        dst(INPUT, FLEX_POSITION_INPUT, 0xF),
    ]);
    if normal {
        t.extend([op(0x1F, 2), 0x8001_0003, dst(INPUT, FLEX_NORMAL_INPUT, 0xF)]);
    }
}

/// Writes the flexed model-space position to `r19`, as the stock vertex shaders do in every
/// combo: `v0 + POSITION1 * cFlexScale.x`.
fn push_flexed_position(t: &mut Vec<u32>) {
    use asm::{CONST, INPUT, MAD, MOV, TEMP, dst, op, src, src_c};
    t.extend([
        op(MOV, 2),
        dst(TEMP, FLEXED_POSITION, 0xF),
        src(INPUT, 0),
        op(MAD, 4),
        dst(TEMP, FLEXED_POSITION, 7),
        src(INPUT, FLEX_POSITION_INPUT),
        src_c(CONST, FLEX_SCALE, 0),
        src(TEMP, FLEXED_POSITION),
    ]);
}

/// Writes the flexed model-space normal to `r5`: the normal
/// (decoded if compressed) plus `NORMAL1 * cFlexScale.x`.
fn push_flexed_normal(t: &mut Vec<u32>, compressed: bool) {
    use asm::{CONST, INPUT, MAD, MOV, TEMP, dst, op, src, src_c};
    if compressed {
        push_decode_normal(t);
    } else {
        t.extend([op(MOV, 2), dst(TEMP, DECODED_NORMAL, 7), src(INPUT, 1)]);
    }
    t.extend([
        op(MAD, 4),
        dst(TEMP, DECODED_NORMAL, 7),
        src(INPUT, FLEX_NORMAL_INPUT),
        src_c(CONST, FLEX_SCALE, 0),
        src(TEMP, DECODED_NORMAL),
    ]);
}

/// The source operand for row `row` of the model-to-world matrix: the engine's `cModel` for an
/// ordinary draw, the blended bone matrix for a skinned one.
const fn model_row(skinned: bool, row: u32) -> u32 {
    if skinned {
        asm::src(asm::TEMP, SKIN_ROWS + row)
    } else {
        asm::src(asm::CONST, MODEL_MATRIX + row)
    }
}

/// Declares what the skinned vertex shaders add: the blend weights and bone indices as inputs,
/// and the index scale constant.
fn push_skin_declarations(t: &mut Vec<u32>) {
    use asm::{CONST, DEF, INPUT, dst, op};
    t.extend([op(DEF, 5), dst(CONST, SKIN_INDEX_SCALE, 0xF)]);
    t.extend([765.006_f32, 1.0 / 32768.0, 0.0, 0.0].map(f32::to_bits));
    // dcl_blendweight0 v3, dcl_blendindices0 v4
    t.extend([
        op(0x1F, 2),
        0x8000_0001,
        dst(INPUT, BLEND_WEIGHT_INPUT, 0xF),
    ]);
    t.extend([op(0x1F, 2), 0x8000_0002, dst(INPUT, BLEND_INDEX_INPUT, 0xF)]);
}

/// Appends the blend of up to three bone matrices into `r20` to `r22`, in the form of the stock
/// skinned shaders (read from `vertexlit_and_unlit_generic_vs30.vcs`). Compressed vertices:
///
/// ```text
/// add r23.xy, c0.y, v3            (compressed weights: (short + 1) / 32768)
/// mul r23.xy, r23, c18.y
/// add r23.z, r23.y, r23.x
/// add r23.z, -r23.z, c0.y
/// mul r24.yzw, c18.x, v4.xzyx
/// mova a0.xyz, r24.yzww
/// mul r20, c58[a0.y], r23.y       (and rows c59, c60 into r21, r22)
/// mad r20, c58[a0.x], r23.x, r20
/// mad r20, c58[a0.z], r23.z, r20
/// ```
///
/// The bone matrices are three registers each, starting at `cModel` (`c58`). The indices arrive
/// as the bytes of a colour (blue first), hence the swizzle. Uncompressed vertices carry the two
/// weights as they are (`mov r23.xy, v3` replaces the first two instructions).
fn push_skin_matrix(t: &mut Vec<u32>, compressed: bool) {
    use asm::{ADD, CONST, INPUT, MAD, MUL, TEMP, dst, neg, op, src, src_c};
    const MOVA: u32 = 0x2E;
    let weight = |component| src_c(TEMP, SKIN_SCRATCH, component);
    if compressed {
        t.extend([
            op(ADD, 3),
            dst(TEMP, SKIN_SCRATCH, 3),
            src_c(CONST, 0, 1),
            src(INPUT, BLEND_WEIGHT_INPUT),
            op(MUL, 3),
            dst(TEMP, SKIN_SCRATCH, 3),
            src(TEMP, SKIN_SCRATCH),
            src_c(CONST, SKIN_INDEX_SCALE, 1),
        ]);
    } else {
        t.extend([
            op(asm::MOV, 2),
            dst(TEMP, SKIN_SCRATCH, 3),
            src(INPUT, BLEND_WEIGHT_INPUT),
        ]);
    }
    t.extend([
        op(ADD, 3),
        dst(TEMP, SKIN_SCRATCH, 4),
        weight(1),
        weight(0),
        op(ADD, 3),
        dst(TEMP, SKIN_SCRATCH, 4),
        neg(weight(2)),
        src_c(CONST, 0, 1),
        // r24.yzw = c18.x * v4.xzyx
        op(MUL, 3),
        dst(TEMP, SKIN_SCRATCH + 1, 0xE),
        src_c(CONST, SKIN_INDEX_SCALE, 0),
        // swizzle x z y x
        asm::swizzle(INPUT, BLEND_INDEX_INPUT, 0x18),
        // mova a0.xyz, r24.yzww
        op(MOVA, 2),
        0xB007_0000,
        asm::swizzle(TEMP, SKIN_SCRATCH + 1, 0xF9),
    ]);
    // The address register component each matrix is read through, and its weight.
    // a0.y goes with weight y, a0.x with weight x, a0.z with the remainder.
    let relative = |row: u32, component: u32| -> [u32; 2] {
        [
            src(CONST, MODEL_MATRIX + row) | 0x2000,
            0xB000_0000 | (component * 0x55) << 16,
        ]
    };
    for row in 0..3 {
        let out = SKIN_ROWS + row;
        t.extend([op(MUL, 4), dst(TEMP, out, 0xF)]);
        t.extend(relative(row, 1));
        t.push(weight(1));
        t.extend([op(MAD, 5), dst(TEMP, out, 0xF)]);
        t.extend(relative(row, 0));
        t.extend([weight(0), src(TEMP, out)]);
        t.extend([op(MAD, 5), dst(TEMP, out, 0xF)]);
        t.extend(relative(row, 2));
        t.extend([weight(2), src(TEMP, out)]);
    }
}

/// Appends `dp4 o0.xyzw, r<world>, cViewProj`: the clip position of a world-space position,
/// which the skinned shaders use instead of the engine's model-view-projection (the model
/// matrix is the bones' job there, as in the stock shaders).
fn push_clip_from_world(t: &mut Vec<u32>, world: u32) {
    use asm::{CONST, DP4, TEMP, TEXCOORD_OUT, dst, op, src};
    for row in 0..4 {
        t.extend([
            op(DP4, 3),
            dst(TEXCOORD_OUT, 0, 1 << row),
            src(TEMP, world),
            src(CONST, VIEW_PROJ + row),
        ]);
    }
}

/// `cAmbientCubeX` (two registers: +X then -X, then Y, then Z; register 21 in the stock
/// tables).
const AMBIENT_CUBE: u32 = 21;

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
fn push_world_normal(t: &mut Vec<u32>, transposed: bool, skinned: bool) {
    use asm::{DP3, MAD, MUL, TEMP, dst, op, src, src_c};
    if transposed {
        t.extend([
            op(MUL, 3),
            dst(TEMP, 0, 0xF),
            model_row(skinned, 0),
            src_c(TEMP, DECODED_NORMAL, 0),
        ]);
        for row in 1..3 {
            t.extend([
                op(MAD, 4),
                dst(TEMP, 0, 0xF),
                model_row(skinned, row),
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
                model_row(skinned, row),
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
/// The constant holding a tiny positive number, defined by the shader (for the spot `pow`).
const TINY: u32 = 20;
/// The constant holding the light array stride, for the `vs_3_0` loop counter.
const LIGHT_STEP: u32 = 19;

/// r8 = the world position of the vertex (w = 1).
fn push_world_position(t: &mut Vec<u32>, skinned: bool) {
    push_world_position_into(t, 8, skinned);
}

/// Writes the world position of the vertex (w = 1) to temporary `register`.
fn push_world_position_into(t: &mut Vec<u32>, register: u32, skinned: bool) {
    use asm::{CONST, MOV, TEMP, dst, op, src, src_c};
    const DP4: u32 = 9;
    for row in 0..3 {
        t.extend([
            op(DP4, 3),
            dst(TEMP, register, 1 << row),
            src(TEMP, FLEXED_POSITION),
            model_row(skinned, row),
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

/// `ps_2_0`: texture times `c0` times the interpolated lighting colour.
/// Register 1 of the scaled pixel shader: the light scale, set from the module on every draw.
/// Pixel shader constant that holds the engine's tone mapping scale in `x` (`cLightScale` in
/// the stock shaders). The engine uploads it whenever the scale changes (1.0 without HDR); the
/// stock lit and flashlight pixel shaders multiply their colour by it.
const TONE_MAPPING_SCALE_CONSTANT: u32 = 30;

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
fn test_vertex_tokens_30(combo: Combo) -> Vec<u32> {
    use asm::{CONST, DP4, INPUT, MOV, TEMP, TEXCOORD_OUT, dst, op, src};
    let Combo {
        compressed,
        skinned,
    } = combo;
    let dcl = |usage: u32, register: u32| [op(0x1F, 2), 0x8000_0000 | usage, register];
    let mut t = vec![0xFFFE_0300];
    if skinned {
        // The skinned path reads the constants c0.y (one) that the engine would otherwise supply.
        t.extend([op(asm::DEF, 5), dst(CONST, 0, 0xF)]);
        t.extend([0.0_f32, 1.0, 0.0, 0.0].map(f32::to_bits));
    }
    t.extend(dcl(0, 0x900F_0000));
    t.extend(dcl(5, 0x900F_0001));
    t.extend(dcl(0, dst(TEXCOORD_OUT, 0, 0xF)));
    t.extend(dcl(5, dst(TEXCOORD_OUT, 1, 0xF)));
    push_flex_declarations(&mut t, false);
    if skinned {
        push_skin_declarations(&mut t);
    }
    push_flexed_position(&mut t);
    if skinned {
        push_skin_matrix(&mut t, compressed);
        push_world_position_into(&mut t, 0, true);
        push_clip_from_world(&mut t, 0);
    } else {
        for row in 0..4 {
            t.extend([
                op(DP4, 3),
                dst(TEXCOORD_OUT, 0, 1 << row),
                src(TEMP, FLEXED_POSITION),
                src(CONST, 4 + row),
            ]);
        }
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
fn lit_vertex_tokens_30(combo: Combo) -> Vec<u32> {
    use asm::{
        ADD, CONST, DEF, DP4, INPUT, MOV, NRM, SLT, TEMP, TEXCOORD_OUT, dst, neg, op, src, src_c,
    };
    let Combo {
        compressed,
        skinned,
    } = combo;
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
    push_flex_declarations(&mut t, true);
    if skinned {
        push_skin_declarations(&mut t);
    }
    push_flexed_position(&mut t);
    if skinned {
        push_skin_matrix(&mut t, compressed);
    } else {
        for row in 0..4 {
            t.extend([
                op(DP4, 3),
                dst(TEXCOORD_OUT, 0, 1 << row),
                src(TEMP, FLEXED_POSITION),
                src(CONST, 4 + row),
            ]);
        }
    }
    t.extend([op(MOV, 2), dst(TEXCOORD_OUT, 1, 3), src(INPUT, 2)]);
    push_flexed_normal(&mut t, compressed);
    push_world_normal(&mut t, false, skinned);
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
    push_world_position(&mut t, skinned);
    if skinned {
        push_clip_from_world(&mut t, 8);
    }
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
/// tone mapping scale (`c30.x`).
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
        src_c(CONST, TONE_MAPPING_SCALE_CONSTANT, 0),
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

/// `vs_3_0` of the flashlight pass: the same outputs as the 2.0 shader, declared. Texture
/// coordinate 0 is `o1`, the projective coordinates (1) `o2`, the normal (2) `o3` and the
/// vector to the light (3) `o4`.
fn flashlight_vertex_tokens_30(combo: Combo) -> Vec<u32> {
    use asm::{ADD, CONST, DEF, DP4, INPUT, MOV, TEMP, TEXCOORD_OUT, dst, neg, op, src};
    let Combo {
        compressed,
        skinned,
    } = combo;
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
    push_flex_declarations(&mut t, true);
    if skinned {
        push_skin_declarations(&mut t);
    }
    push_flexed_position(&mut t);
    if skinned {
        push_skin_matrix(&mut t, compressed);
    } else {
        for row in 0..4 {
            t.extend([
                op(DP4, 3),
                dst(TEXCOORD_OUT, 0, 1 << row),
                src(TEMP, FLEXED_POSITION),
                src(CONST, 4 + row),
            ]);
        }
    }
    t.extend([op(MOV, 2), dst(TEXCOORD_OUT, 1, 3), src(INPUT, 2)]);
    push_flexed_normal(&mut t, compressed);
    push_world_normal(&mut t, false, skinned);
    t.extend([op(MOV, 2), dst(TEXCOORD_OUT, 3, 7), src(TEMP, 0)]);
    push_world_position_into(&mut t, 7, skinned);
    if skinned {
        push_clip_from_world(&mut t, 7);
    }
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

/// `ps_3_0` of the flashlight pass: the same maths, with the interpolants declared by their
/// semantic and read from input registers.
fn flashlight_pixel_tokens_30() -> Vec<u32> {
    flashlight_pixel_model()
}

/// Builds the flashlight pixel shader for shader model 2.0 or 3.0. The two differ in how the
/// interpolants arrive (texture registers `t#` against declared input registers `v#`); the
/// lighting maths does not depend on the model.
fn flashlight_pixel_model() -> Vec<u32> {
    use asm::{CONST, DEF, DP3, INPUT, MAX, NRM, TEMP, TEXLD, dst, op, src, src_c};
    // Sampler 0 is the flashlight cookie, sampler 1 the base texture.
    let sampler = |n: u32| 0xA00F_0800 | n;
    let sampler_source = |n: u32| 0xA0E4_0800 | n;
    let tex = INPUT;
    // texcoord n arrives as a full register
    let declare = |n: u32| [op(0x1F, 2), 0x8000_0005 | (n << 16), dst(INPUT, n, 0xF)];
    let mut t = vec![0xFFFF_0300];
    for n in 0..4 {
        t.extend(declare(n));
    }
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
        // the stock shaders end with the tone mapping scale
        op(MUL, 3),
        dst(TEMP, 0, 7),
        src(TEMP, 0),
        src_c(CONST, TONE_MAPPING_SCALE_CONSTANT, 0),
        op(MOV, 2),
        dst(PIXEL_OUT, 0, 0xF),
        src(TEMP, 0),
        0x0000_FFFF,
    ]
}

fn to_bytes(tokens: &[u32]) -> Vec<u8> {
    tokens.iter().flat_map(|t| t.to_le_bytes()).collect()
}

/// A vertex shader file with the four dynamic combos of [`Combo::ALL`] (the module picks with
/// `SetVertexShaderIndex`, see `shader::vertex_index`).
fn vertex_file(build: impl Fn(Combo) -> Vec<u32>) -> ShaderFile {
    ShaderFile {
        centroid_mask: 0,
        source_crc: 0,
        static_combos: vec![StaticCombo {
            id: 0,
            dynamic: Combo::ALL
                .iter()
                .zip(0..)
                .map(|(&combo, id)| DynamicCombo {
                    id,
                    bytecode: to_bytes(&build(combo)),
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
    Ok(vec![
        (
            format!("{TEST_VERTEX_SHADER_30}.vcs"),
            vertex_file(test_vertex_tokens_30).to_bytes()?,
        ),
        (
            format!("{TEST_PIXEL_SHADER_30}.vcs"),
            single(to_bytes(&TEST_PIXEL_TOKENS_30)).to_bytes()?,
        ),
        (
            format!("{COUNT_VERTEX_SHADER_30}.vcs"),
            vertex_file(|_| count_vertex_tokens_30()).to_bytes()?,
        ),
        (
            format!("{COUNT_PIXEL_SHADER_30}.vcs"),
            single(to_bytes(&COUNT_PIXEL_TOKENS_30)).to_bytes()?,
        ),
        (
            format!("{LIT_VERTEX_SHADER_30}.vcs"),
            vertex_file(lit_vertex_tokens_30).to_bytes()?,
        ),
        (
            format!("{LIT_PIXEL_SHADER_30}.vcs"),
            single(to_bytes(&lit_pixel_tokens_30())).to_bytes()?,
        ),
        (
            format!("{FLASHLIGHT_VERTEX_SHADER_30}.vcs"),
            vertex_file(flashlight_vertex_tokens_30).to_bytes()?,
        ),
        (
            format!("{FLASHLIGHT_PIXEL_SHADER_30}.vcs"),
            single(to_bytes(&flashlight_pixel_tokens_30())).to_bytes()?,
        ),
    ])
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
    /// D3D9 wants every `dcl` and `def` ahead of the first arithmetic instruction.
    #[test]
    fn declarations_precede_instructions() {
        const DCL: u32 = 0x1F;
        for (name, bytes) in files().unwrap() {
            for combo in &ShaderFile::from_bytes(&bytes).unwrap().static_combos {
                for dynamic in &combo.dynamic {
                    let tokens = dynamic.bytecode.as_chunks::<4>().0;
                    let mut at = 1;
                    let mut arithmetic = false;
                    loop {
                        let token = u32::from_le_bytes(tokens[at]);
                        if token == 0x0000_FFFF {
                            break;
                        }
                        if matches!(token & 0xFFFF, DCL | asm::DEF) {
                            assert!(!arithmetic, "{name} combo {}", dynamic.id);
                        } else {
                            arithmetic = true;
                        }
                        at += 1 + ((token >> 24) & 0xF) as usize;
                    }
                }
            }
        }
    }

    #[test]
    fn encoder_matches_known_tokens() {
        use super::asm::{CONST, INPUT, PIXEL_OUT, TEXCOORD_OUT, TEXTURE, dst, op, src};
        assert_eq!(dst(4, 0, 1), 0xC001_0000);
        assert_eq!(dst(TEXCOORD_OUT, 0, 3), 0xE003_0000);
        assert_eq!(dst(INPUT, 0, 0xF), 0x900F_0000);
        assert_eq!(src(INPUT, 1), 0x90E4_0001);
        assert_eq!(src(CONST, 4), 0xA0E4_0004);
        assert_eq!(dst(PIXEL_OUT, 0, 0xF), 0x800F_0800);
        assert_eq!(dst(TEXTURE, 0, 3), 0xB003_0000);
        assert_eq!(op(9, 3), 0x0300_0009);
    }

    #[test]
    fn token_streams_are_well_formed() {
        let files = files().unwrap();
        for (name, expected) in [
            (TEST_VERTEX_SHADER_30, 0xFFFE_0300),
            (TEST_PIXEL_SHADER_30, 0xFFFF_0300),
            (FLASHLIGHT_VERTEX_SHADER_30, 0xFFFE_0300),
            (FLASHLIGHT_PIXEL_SHADER_30, 0xFFFF_0300),
            (LIT_VERTEX_SHADER_30, 0xFFFE_0300),
            (LIT_PIXEL_SHADER_30, 0xFFFF_0300),
            (COUNT_VERTEX_SHADER_30, 0xFFFE_0300),
            (COUNT_PIXEL_SHADER_30, 0xFFFF_0300),
        ] {
            let bytes = &files.iter().find(|(n, _)| n.starts_with(name)).unwrap().1;
            let parsed = ShaderFile::from_bytes(bytes).unwrap();
            let combo = &parsed.static_combos[0].dynamic[0];
            well_formed(&combo.bytecode, expected);
        }
    }
}
