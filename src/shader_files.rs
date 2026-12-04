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

/// `ps_2_0`: samples `s0` at texcoord 0, scales it by `c0` and adds `c1`.
///
/// ```text
/// dcl t0.xy
/// dcl_2d s0
/// texld r0, t0, s0
/// mul r0, r0, c0
/// add r0, r0, c1
/// mov oC0, r0
/// ```
const TEST_PIXEL_TOKENS: [u32; 23] = [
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
    0x0300_0002,
    0x800F_0000,
    0x80E4_0000,
    0xA0E4_0001,
    0x0200_0001,
    0x800F_0800,
    0x80E4_0000,
    0x0000_FFFF,
];

fn to_bytes(tokens: &[u32]) -> Vec<u8> {
    tokens.iter().flat_map(|t| t.to_le_bytes()).collect()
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
    Ok(vec![
        (format!("{TEST_VERTEX_SHADER}.vcs"), vertex.to_bytes()?),
        (format!("{TEST_PIXEL_SHADER}.vcs"), pixel.to_bytes()?),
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
            assert_ne!(length, 0, "instruction at token {at} has no operands");
            at += 1 + length;
        }
        assert_eq!(at, tokens.len() - 1, "end token must be last");
    }

    #[test]
    fn token_streams_are_well_formed() {
        let files = files().unwrap();
        for (name, expected) in [
            (TEST_VERTEX_SHADER, 0xFFFE_0200),
            (TEST_PIXEL_SHADER, 0xFFFF_0200),
        ] {
            let bytes = &files.iter().find(|(n, _)| n.starts_with(name)).unwrap().1;
            let parsed = ShaderFile::from_bytes(bytes).unwrap();
            let combo = &parsed.static_combos[0].dynamic[0];
            well_formed(&combo.bytecode, expected);
        }
    }
}
