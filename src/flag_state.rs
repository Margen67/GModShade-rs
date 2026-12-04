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
/// Slot 48: bit 6 of the byte at `+0x269` (alpha to coverage).
pub const SLOT_ALPHA_TO_COVERAGE: usize = 48;

/// One call on the engine's `IShaderShadow`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StateCall {
    /// A slot taking one boolean.
    Bool(usize, bool),
    /// A slot taking one integer.
    Int(usize, i32),
    /// A slot taking two integers.
    IntPair(usize, i32, i32),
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

#[cfg(test)]
mod tests {
    use super::*;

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
                | StateCall::IntPair(slot, _, _) => slot,
            })
            .collect();
        assert_eq!(slots, [3, 2, 4, 2, 20, 1, 19, 48]);
    }

    #[test]
    fn the_sign_bit_is_not_misread() {
        // `$flags` is a signed int in the engine; negative values must still work bitwise.
        assert_eq!(calls_for(i32::MIN), []);
        assert_eq!(calls_for(i32::MIN | NO_CULL).len(), 1);
    }
}
