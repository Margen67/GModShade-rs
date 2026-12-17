// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! The engine's flashlight state, as the flashlight pass needs it.
//!
//! The engine hands the shaders a `FlashlightState_t` (152 bytes in the 64-bit game) through
//! `IShaderDynamicAPI`. Only the fields this project reads are named here. Their offsets were
//! read off the stock shaders' own code in `stdshader_dx9.dll` (the routine at RVA 0x27ab0 sets
//! the flashlight's pixel shader constants from them, RVA 0x6d8c0's callers bind the spotlight
//! texture from `+0x48` and `+0x50`, and the routine at RVA 0x26a98 copies the whole 0x98 bytes
//! after calling the getter), and match the field order of the public Source SDK 2013 struct.
//! This module is plain data handling, so it is tested on any platform.

/// Size of the engine's `FlashlightState_t` (the stock shaders copy exactly this much).
pub const STATE_SIZE: usize = 0x98;

/// Offset of the light origin, three floats (the stock constant setter loads `+0`, `+4`, `+8`
/// into pixel shader register 14).
const ORIGIN: usize = 0x00;
/// Offset of the far plane distance (the fourth component of the attenuation register).
const FAR_Z: usize = 0x20;
/// Offsets of the quadratic, linear and constant attenuation terms (the stock setter builds
/// register 13 as `{+0x34, +0x30, +0x2c, +0x20}`).
const QUADRATIC: usize = 0x2C;
const LINEAR: usize = 0x30;
const CONSTANT: usize = 0x34;
/// Offset of the colour, floats red, green and blue (pixel shader register 28 in the stock
/// setter, which scales them).
const COLOR: usize = 0x38;
/// Offset of the spotlight texture's `ITexture *` and, after it, its frame number.
const TEXTURE: usize = 0x48;
const TEXTURE_FRAME: usize = 0x50;

/// The parts of the flashlight state the pass uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flashlight {
    /// World-space position of the light.
    pub origin: [f32; 3],
    /// Far plane distance; the light does not reach beyond it.
    pub far_z: f32,
    /// Constant, linear and quadratic attenuation terms.
    pub attenuation: [f32; 3],
    /// Colour (red, green, blue), already multiplied by the light's intensity.
    pub color: [f32; 3],
    /// The spotlight texture (`ITexture *`), as an address; zero when there is none.
    pub texture: usize,
    /// Frame of the spotlight texture.
    pub frame: i32,
}

fn float(bytes: &[u8], offset: usize) -> Option<f32> {
    let raw = bytes.get(offset..offset + 4)?;
    Some(f32::from_le_bytes(raw.try_into().ok()?))
}

impl Flashlight {
    /// Reads the fields from a copy of the engine's state; `None` when `bytes` is shorter than
    /// [`STATE_SIZE`] or holds a non-finite number where a finite one is needed.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < STATE_SIZE {
            return None;
        }
        let triple = |offset: usize| -> Option<[f32; 3]> {
            Some([
                float(bytes, offset)?,
                float(bytes, offset + 4)?,
                float(bytes, offset + 8)?,
            ])
        };
        let origin = triple(ORIGIN)?;
        let color = triple(COLOR)?;
        let far_z = float(bytes, FAR_Z)?;
        let attenuation = [
            float(bytes, CONSTANT)?,
            float(bytes, LINEAR)?,
            float(bytes, QUADRATIC)?,
        ];
        if !origin
            .iter()
            .chain(&color)
            .chain(&attenuation)
            .chain([&far_z])
            .all(|value| value.is_finite())
        {
            return None;
        }
        let texture = usize::try_from(u64::from_le_bytes(
            bytes.get(TEXTURE..TEXTURE + 8)?.try_into().ok()?,
        ))
        .ok()?;
        let frame = i32::from_le_bytes(
            bytes
                .get(TEXTURE_FRAME..TEXTURE_FRAME + 4)?
                .try_into()
                .ok()?,
        );
        Some(Self {
            origin,
            far_z,
            attenuation,
            color,
            texture,
            frame,
        })
    }

    /// The vertex shader's light position register: origin and 1.
    #[must_use]
    pub const fn position_register(&self) -> [f32; 4] {
        [self.origin[0], self.origin[1], self.origin[2], 1.0]
    }

    /// The pixel shader's attenuation register: constant, linear, quadratic, far plane.
    #[must_use]
    pub const fn attenuation_register(&self) -> [f32; 4] {
        [
            self.attenuation[0],
            self.attenuation[1],
            self.attenuation[2],
            self.far_z,
        ]
    }

    /// The pixel shader's colour register.
    #[must_use]
    pub const fn color_register(&self) -> [f32; 4] {
        [self.color[0], self.color[1], self.color[2], 1.0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> Vec<u8> {
        let mut bytes = vec![0_u8; STATE_SIZE];
        let mut put = |offset: usize, value: f32| {
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        };
        for (offset, value) in [
            (ORIGIN, 10.0),
            (ORIGIN + 4, 20.0),
            (ORIGIN + 8, 30.0),
            (FAR_Z, 750.0),
            (QUADRATIC, 0.003),
            (LINEAR, 0.02),
            (CONSTANT, 1.0),
            (COLOR, 0.5),
            (COLOR + 4, 0.6),
            (COLOR + 8, 0.7),
        ] {
            put(offset, value);
        }
        bytes[TEXTURE..TEXTURE + 8].copy_from_slice(&0x1234_5678_u64.to_le_bytes());
        bytes[TEXTURE_FRAME..TEXTURE_FRAME + 4].copy_from_slice(&3_i32.to_le_bytes());
        bytes
    }

    #[test]
    fn the_fields_are_read_from_their_offsets() {
        let light = Flashlight::parse(&state()).unwrap();
        assert_eq!(light.position_register(), [10.0, 20.0, 30.0, 1.0]);
        assert_eq!(light.attenuation_register(), [1.0, 0.02, 0.003, 750.0]);
        assert_eq!(light.color_register(), [0.5, 0.6, 0.7, 1.0]);
        assert_eq!(light.texture, 0x1234_5678);
        assert_eq!(light.frame, 3);
    }

    #[test]
    fn short_or_garbage_state_is_refused() {
        assert_eq!(Flashlight::parse(&state()[..STATE_SIZE - 1]), None);
        let mut bytes = state();
        bytes[COLOR..COLOR + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(Flashlight::parse(&bytes), None);
    }
}
