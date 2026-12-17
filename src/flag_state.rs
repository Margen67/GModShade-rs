// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! The snapshot state the engine's stock shaders derive from a material's `$flags` value.
//!
//! The game's shader base class (`game_shader_generic_garrysmod.dll`, routine at RVA 0x7670,
//! reached from its `DrawElements`) resets the shadow state and then, for each of the flag bits
//! below, makes the listed `IShaderShadow` calls. The bit positions, the slot numbers and the
//! arguments are what that routine does; the bit *names* are inferred from the behaviour (depth
//! off for the ignore-Z bit and so on) and from the public flag list, and the slot names are
//! inferred from the field each slot writes in `CShaderShadowDX8` (`shaderapidx9.dll`).
//! See `docs/reverse-engineering/shader-registration.md`.
//!
//! This module only decides *which* calls to make; `api` makes them.

/// `$ignorez`: bit 15.
pub const IGNORE_Z: i32 = 1 << 15;
/// `$decal`: bit 16.
pub const DECAL: i32 = 1 << 16;
/// `$nocull`: bit 13.
pub const NO_CULL: i32 = 1 << 13;
/// `$znearer`: bit 10.
pub const Z_NEARER: i32 = 1 << 10;
/// `$wireframe`: bit 28.
pub const WIREFRAME: i32 = 1 << 28;
/// Allow alpha to coverage: bit 29.
pub const ALPHA_TO_COVERAGE: i32 = 1 << 29;

/// `$alphatest`: bit 8. The stock helper calls `EnableAlphaTest` with exactly this bit.
pub const ALPHA_TEST: i32 = 1 << 8;
/// `$additive`: bit 7.
pub const ADDITIVE: i32 = 1 << 7;
/// `$translucent`: bit 21 (also what the game's own `IsTranslucent` tests).
pub const TRANSLUCENT: i32 = 1 << 21;

/// Blend factor `one`, as the engine's `BlendFunc` slot takes it.
///
/// Values from the stock shaders: `g_premultiplied` passes `(1, 5)` for blending and `(4, 5)` for alpha blending, `g_bloom`
/// passes `(1, 1)`; they are consistent with the usual ordering zero, one, dest colour,
/// inverse dest colour, source alpha, inverse source alpha.
pub const BLEND_ONE: i32 = 1;
/// Source alpha (see [`BLEND_ONE`]).
pub const BLEND_SRC_ALPHA: i32 = 4;
/// One minus source alpha (see [`BLEND_ONE`]).
pub const BLEND_INV_SRC_ALPHA: i32 = 5;

/// `IShaderShadow` slot 15: blending on/off (bit 6 of the byte at `+0x268`).
pub const SLOT_BLENDING: usize = 15;
/// Slot 16: blend function `(source, destination)`.
pub const SLOT_BLEND_FUNC: usize = 16;

/// `IShaderShadow` slot 1: stores a depth comparison selector (0..=7).
pub const SLOT_DEPTH_FUNC: usize = 1;
/// Slot 2: bit 0 of the flag byte at `+0x268` (depth writes).
pub const SLOT_DEPTH_WRITES: usize = 2;
/// Slot 3: dword at `+0x64` (depth test).
pub const SLOT_DEPTH_TEST: usize = 3;
/// Slot 4: two-bit field (bits 1..=2) of the byte at `+0x268` (polygon offset mode).
pub const SLOT_POLYGON_OFFSET: usize = 4;
/// Slot 19: `(face, mode)`; with `(2, 1)` it stores 3 at `+0x6c` (polygon fill mode).
pub const SLOT_POLYGON_MODE: usize = 19;
/// Slot 20: bit 3 of the byte at `+0x268` (culling).
pub const SLOT_CULLING: usize = 20;
/// Slot 17: bit 7 of the byte at `+0x268` (alpha test on or off).
pub const SLOT_ALPHA_TEST: usize = 17;
/// Slot 18: the alpha function and reference.
///
/// The function (0..=7) is stored plus one at `+0x3c`, so it is the D3D comparison enum minus
/// one; the reference is multiplied by a constant and stored as an integer at `+0x40`.
pub const SLOT_ALPHA_FUNC: usize = 18;
/// The alpha function the stock helper passes with `$alphatestreference`.
///
/// 6 is greater-or-equal in the usual ordering (never, less, equal, less-or-equal, greater, not
/// equal, greater-or-equal, always).
pub const ALPHA_FUNC_GREATER_EQUAL: i32 = 6;
/// Slot 48: bit 6 of the byte at `+0x269` (alpha to coverage).
pub const SLOT_ALPHA_TO_COVERAGE: usize = 48;

/// One call on the engine's `IShaderShadow`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StateCall {
    /// A slot taking one boolean.
    Bool(usize, bool),
    /// A slot taking one integer.
    Int(usize, i32),
    /// A slot taking two integers.
    IntPair(usize, i32, i32),
    /// A slot taking an integer and a float.
    IntFloat(usize, i32, f32),
}

/// The calls to make, in the stock routine's order, after the state has been reset.
#[must_use]
pub fn calls_for(flags: i32) -> Vec<StateCall> {
    let mut calls = Vec::new();
    if flags & IGNORE_Z != 0 {
        calls.push(StateCall::Bool(SLOT_DEPTH_TEST, false));
        calls.push(StateCall::Bool(SLOT_DEPTH_WRITES, false));
    }
    if flags & DECAL != 0 {
        calls.push(StateCall::Int(SLOT_POLYGON_OFFSET, 1));
        calls.push(StateCall::Bool(SLOT_DEPTH_WRITES, false));
    }
    if flags & NO_CULL != 0 {
        calls.push(StateCall::Bool(SLOT_CULLING, false));
    }
    if flags & Z_NEARER != 0 {
        calls.push(StateCall::Int(SLOT_DEPTH_FUNC, 1));
    }
    if flags & WIREFRAME != 0 {
        calls.push(StateCall::IntPair(SLOT_POLYGON_MODE, 2, 1));
    }
    if flags & ALPHA_TO_COVERAGE != 0 {
        calls.push(StateCall::Bool(SLOT_ALPHA_TO_COVERAGE, true));
    }
    calls
}

/// The alpha test state for `$alphatest`, as the stock helper sets it.
///
/// The test is switched on from the flag, and the function is set to greater-or-equal only when
/// `$alphatestreference` is above zero (otherwise the reset state's function stays). Nothing
/// without the flag.
#[must_use]
pub fn alpha_test_calls_for(flags: i32, reference: f32) -> Vec<StateCall> {
    if flags & ALPHA_TEST == 0 {
        return Vec::new();
    }
    let mut calls = vec![StateCall::Bool(SLOT_ALPHA_TEST, true)];
    if reference > 0.0 {
        calls.push(StateCall::IntFloat(
            SLOT_ALPHA_FUNC,
            ALPHA_FUNC_GREATER_EQUAL,
            reference,
        ));
    }
    calls
}

/// The blending state for `$translucent` and `$additive` materials.
///
/// As the stock shaders set it (blend on, depth writes off); nothing for opaque materials.
/// Additive takes precedence, as an additive material is translucent by nature.
#[must_use]
pub fn blend_calls_for(flags: i32) -> Vec<StateCall> {
    let factors = if flags & ADDITIVE != 0 {
        (BLEND_ONE, BLEND_ONE)
    } else if flags & TRANSLUCENT != 0 {
        (BLEND_SRC_ALPHA, BLEND_INV_SRC_ALPHA)
    } else {
        return Vec::new();
    };
    vec![
        StateCall::Bool(SLOT_DEPTH_WRITES, false),
        StateCall::Bool(SLOT_BLENDING, true),
        StateCall::IntPair(SLOT_BLEND_FUNC, factors.0, factors.1),
    ]
}

/// `IShaderShadow::DepthFunc` selector for "equal" (selector 2 maps to `D3DCMP_EQUAL`, read from
/// the jump table of the slot-1 routine in `shaderapidx9.dll`).
const DEPTH_FUNC_EQUAL: i32 = 2;

/// The state of a flashlight pass: add the light onto what the first pass drew at exactly the
/// same depth, without writing depth.
#[must_use]
pub fn flashlight_calls() -> Vec<StateCall> {
    vec![
        StateCall::Bool(SLOT_DEPTH_WRITES, false),
        StateCall::Int(SLOT_DEPTH_FUNC, DEPTH_FUNC_EQUAL),
        StateCall::Bool(SLOT_BLENDING, true),
        StateCall::IntPair(SLOT_BLEND_FUNC, BLEND_ONE, BLEND_ONE),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flashlight_pass_adds_at_equal_depth() {
        assert_eq!(
            flashlight_calls(),
            [
                StateCall::Bool(2, false),
                StateCall::Int(1, 2),
                StateCall::Bool(15, true),
                StateCall::IntPair(16, BLEND_ONE, BLEND_ONE),
            ]
        );
    }

    #[test]
    fn no_flags_means_no_calls() {
        assert_eq!(calls_for(0), []);
        // Bits the stock routine does not look at (translucent, model, ...) change nothing.
        assert_eq!(calls_for((1 << 21) | (1 << 11) | 1), []);
    }

    #[test]
    fn each_flag_makes_the_stock_calls() {
        assert_eq!(
            calls_for(IGNORE_Z),
            [StateCall::Bool(3, false), StateCall::Bool(2, false)]
        );
        assert_eq!(
            calls_for(DECAL),
            [StateCall::Int(4, 1), StateCall::Bool(2, false)]
        );
        assert_eq!(calls_for(NO_CULL), [StateCall::Bool(20, false)]);
        assert_eq!(calls_for(Z_NEARER), [StateCall::Int(1, 1)]);
        assert_eq!(calls_for(WIREFRAME), [StateCall::IntPair(19, 2, 1)]);
        assert_eq!(calls_for(ALPHA_TO_COVERAGE), [StateCall::Bool(48, true)]);
    }

    #[test]
    fn combined_flags_keep_the_stock_order() {
        let all = IGNORE_Z | DECAL | NO_CULL | Z_NEARER | WIREFRAME | ALPHA_TO_COVERAGE;
        let slots: Vec<usize> = calls_for(all)
            .iter()
            .map(|call| match *call {
                StateCall::Bool(slot, _)
                | StateCall::Int(slot, _)
                | StateCall::IntPair(slot, _, _)
                | StateCall::IntFloat(slot, _, _) => slot,
            })
            .collect();
        assert_eq!(slots, [3, 2, 4, 2, 20, 1, 19, 48]);
    }

    #[test]
    fn blending_follows_translucent_and_additive() {
        assert_eq!(blend_calls_for(0), []);
        assert_eq!(blend_calls_for(IGNORE_Z | DECAL), []);
        assert_eq!(
            blend_calls_for(TRANSLUCENT),
            [
                StateCall::Bool(2, false),
                StateCall::Bool(15, true),
                StateCall::IntPair(16, 4, 5)
            ]
        );
        assert_eq!(
            blend_calls_for(ADDITIVE | TRANSLUCENT)[2],
            StateCall::IntPair(16, 1, 1)
        );
    }

    #[test]
    fn alpha_test_follows_the_flag_and_the_reference() {
        assert_eq!(alpha_test_calls_for(0, 0.5), []);
        assert_eq!(alpha_test_calls_for(i32::MIN | NO_CULL, 0.5), []);
        assert_eq!(
            alpha_test_calls_for(ALPHA_TEST, 0.0),
            [StateCall::Bool(17, true)]
        );
        assert_eq!(
            alpha_test_calls_for(ALPHA_TEST | NO_CULL, 0.25),
            [StateCall::Bool(17, true), StateCall::IntFloat(18, 6, 0.25)]
        );
        // A negative or NaN reference is treated as unset.
        assert_eq!(alpha_test_calls_for(ALPHA_TEST, -1.0).len(), 1);
        assert_eq!(alpha_test_calls_for(ALPHA_TEST, f32::NAN).len(), 1);
    }

    #[test]
    fn the_sign_bit_is_not_misread() {
        // `$flags` is a signed int in the engine; negative values must still work bitwise.
        assert_eq!(calls_for(i32::MIN), []);
        assert_eq!(calls_for(i32::MIN | NO_CULL).len(), 1);
    }
}
