// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! The shipped test texture for `$alphatest`, written as a Valve Texture Format (VTF) file.
//!
//! The layout is the public VTF 7.2 header (as documented on the Valve Developer Community wiki;
//! it has not been checked against a VTF the game ships, only against the tests below, so a
//! material showing the engine's error texture would point here first). One mip level, one frame,
//! uncompressed BGRA8888.

/// Width and height of the texture, in pixels.
pub const SIZE: usize = 128;

/// `IMAGE_FORMAT_BGRA8888`.
const FORMAT_BGRA8888: u32 = 12;
/// `TEXTUREFLAGS_NOMIP | TEXTUREFLAGS_NOLOD | TEXTUREFLAGS_EIGHTBITALPHA`: one level only, so the
/// alpha edge stays sharp, and the flag that tells the engine the alpha channel is used (without
/// it the D3D9 material system may drop the alpha when it loads the texture).
const FLAGS: u32 = 0x100 | 0x200 | 0x2000;
/// The VTF 7.2 header size, in bytes.
const HEADER_SIZE: usize = 80;
/// Where `file_name` is installed in the addon, relative to `materials/`.
pub const FILE_NAME: &str = "alphatest_test.vtf";

/// The alpha of the pixel at `(x, y)`: a horizontal gradient across the top half (0 at the left
/// edge to 255 at the right edge), and a hard-edged disc in the bottom half.
#[must_use]
pub fn alpha_at(x: usize, y: usize) -> u8 {
    if y < SIZE / 2 {
        u8::try_from(x * 255 / (SIZE - 1)).unwrap_or(255)
    } else {
        // Centre of the bottom half and a radius that leaves a margin.
        let (dx, dy) = (x.abs_diff(SIZE / 2), y.abs_diff(SIZE / 2 + SIZE / 4));
        if dx * dx + dy * dy <= (SIZE / 4 - 4) * (SIZE / 4 - 4) {
            255
        } else {
            0
        }
    }
}

/// The colour (blue, green, red) of the pixel at `(x, y)`: orange above, blue below, so the two
/// halves can be told apart whatever the alpha does.
#[must_use]
pub fn colour_at(_x: usize, y: usize) -> [u8; 3] {
    if y < SIZE / 2 {
        [40, 140, 220]
    } else {
        [220, 120, 60]
    }
}

/// The whole VTF file.
#[must_use]
pub fn alpha_test_vtf() -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_SIZE + SIZE * SIZE * 4);
    out.extend_from_slice(b"VTF\0");
    out.extend_from_slice(&7_u32.to_le_bytes());
    out.extend_from_slice(&2_u32.to_le_bytes());
    out.extend_from_slice(&u32::try_from(HEADER_SIZE).unwrap_or(80).to_le_bytes());
    let side = u16::try_from(SIZE).unwrap_or(128);
    out.extend_from_slice(&side.to_le_bytes()); // width
    out.extend_from_slice(&side.to_le_bytes()); // height
    out.extend_from_slice(&FLAGS.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes()); // frames
    out.extend_from_slice(&0_u16.to_le_bytes()); // first frame
    out.extend_from_slice(&[0; 4]); // padding
    for reflectivity in [0.5_f32; 3] {
        out.extend_from_slice(&reflectivity.to_le_bytes());
    }
    out.extend_from_slice(&[0; 4]); // padding
    out.extend_from_slice(&1.0_f32.to_le_bytes()); // bump map scale
    out.extend_from_slice(&FORMAT_BGRA8888.to_le_bytes());
    out.push(1); // mip count
    out.extend_from_slice(&u32::MAX.to_le_bytes()); // no low-resolution image (format -1)
    out.extend_from_slice(&[0, 0]); // low-resolution width, height
    out.extend_from_slice(&1_u16.to_le_bytes()); // depth
    out.resize(HEADER_SIZE, 0);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let [blue, green, red] = colour_at(x, y);
            out.extend_from_slice(&[blue, green, red, alpha_at(x, y)]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn header_fields_are_where_the_format_puts_them() {
        let vtf = alpha_test_vtf();
        assert_eq!(&vtf[..4], b"VTF\0");
        assert_eq!((word(&vtf, 4), word(&vtf, 8)), (7, 2));
        assert_eq!(word(&vtf, 12) as usize, HEADER_SIZE);
        assert_eq!(u16::from_le_bytes([vtf[16], vtf[17]]) as usize, SIZE);
        assert_eq!(u16::from_le_bytes([vtf[18], vtf[19]]) as usize, SIZE);
        assert_eq!(word(&vtf, 20), FLAGS);
        assert_eq!(word(&vtf, 52), FORMAT_BGRA8888);
        assert_eq!(vtf[56], 1);
        assert_eq!(word(&vtf, 57), u32::MAX);
        assert_eq!(vtf.len(), HEADER_SIZE + SIZE * SIZE * 4);
    }

    #[test]
    fn alpha_has_a_gradient_and_a_disc() {
        assert_eq!(alpha_at(0, 0), 0);
        assert_eq!(alpha_at(SIZE - 1, 10), 255);
        let middle = alpha_at(SIZE / 2, 10);
        assert!((120..=136).contains(&middle), "{middle}");
        assert_eq!(alpha_at(SIZE / 2, SIZE / 2 + SIZE / 4), 255);
        assert_eq!(alpha_at(0, SIZE - 1), 0);
        assert_eq!(alpha_at(SIZE - 1, SIZE / 2 + SIZE / 4), 0);
    }

    #[test]
    fn pixels_are_stored_blue_green_red_alpha() {
        let vtf = alpha_test_vtf();
        let at = HEADER_SIZE + (10 * SIZE + 5) * 4;
        assert_eq!(&vtf[at..at + 3], &colour_at(5, 10));
        assert_eq!(vtf[at + 3], alpha_at(5, 10));
    }
}
