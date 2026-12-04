// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! Reading and writing Source engine `.vcs` compiled shader files, version 6.
//!
//! The layout is documented in `docs/reverse-engineering/shader-registration.md`; it was read
//! from the engine's own loader and from shader files shipped with the game. This module only
//! writes *stored* (uncompressed) blocks, which the loader accepts, and refuses to read
//! compressed ones, so it needs no compression library.
//!
//! Layout, all little endian:
//!
//! * header, seven `u32`: version (6), total combos, dynamic combos, flags, centroid mask,
//!   record count, source CRC32;
//! * `record count` records `{static combo id, file offset}`, the last one an end marker with id
//!   `0xFFFF_FFFF` and the offset of the end of the file;
//! * one `u32` that every shipped file sets to 0;
//! * per static combo, blocks `{u32 word, payload}` ended by `0xFFFF_FFFF`. The top two bits of
//!   the word select the encoding and the rest is the payload size. A decoded block holds
//!   dynamic combos `{u32 id, u32 size, size bytes of D3D9 shader bytecode}`.

use std::fmt;

/// The only file version this module reads and writes.
pub const VERSION: u32 = 6;
/// Decoded blocks must stay below this many bytes (the engine's buffer size).
pub const MAX_BLOCK_SIZE: usize = 0x2_0000;

const HEADER_BYTES: usize = 7 * 4;
const END_MARKER: u32 = u32::MAX;
const ENCODING_MASK: u32 = 0xC000_0000;
const SIZE_MASK: u32 = 0x3FFF_FFFF;
const ENCODING_STORED: u32 = 0x8000_0000;

/// One dynamic combo: its id and its D3D9 shader bytecode.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DynamicCombo {
    /// The combo index the engine selects with `SetVertexShaderIndex`/`SetPixelShaderIndex`.
    pub id: u32,
    /// The compiled D3D9 shader (version token first, `0x0000FFFF` last).
    pub bytecode: Vec<u8>,
}

/// One static combo and the dynamic combos compiled for it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StaticCombo {
    /// The static index passed to `SetVertexShader`/`SetPixelShader`.
    pub id: u32,
    /// The dynamic combos of this static combo.
    pub dynamic: Vec<DynamicCombo>,
}

/// A whole shader file.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ShaderFile {
    /// The centroid mask of the shader's interpolators (0 for none).
    pub centroid_mask: u32,
    /// The CRC32 of the shader's source, stored for tools; the value is not checked here.
    pub source_crc: u32,
    /// The static combos, each with the same number of dynamic combos.
    pub static_combos: Vec<StaticCombo>,
}

/// Why a file could not be written.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WriteError {
    /// There are no static combos, or one has no dynamic combos.
    Empty,
    /// Static combos do not all have the same number of dynamic combos.
    Uneven,
    /// A dynamic combo (with its 8 byte header) does not fit in one block.
    TooLarge,
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "a shader file needs at least one static and one dynamic combo",
            Self::Uneven => "static combos must have the same number of dynamic combos",
            Self::TooLarge => "a dynamic combo is too large for one block",
        })
    }
}

impl std::error::Error for WriteError {}

/// Why a file could not be read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadError {
    /// The data ended early or an offset points outside it.
    Truncated,
    /// The version is not 6.
    Version(u32),
    /// The record table is inconsistent (no end marker, or offsets out of order).
    Records,
    /// A block uses an encoding other than stored; the payload is the encoding bits.
    Encoding(u32),
    /// The contents of a block are not a list of dynamic combos.
    Combos,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => f.write_str("the file is truncated"),
            Self::Version(v) => write!(f, "unsupported shader file version {v}"),
            Self::Records => f.write_str("the static combo records are inconsistent"),
            Self::Encoding(bits) => {
                write!(
                    f,
                    "block encoding {bits:#x} is not supported (only stored blocks)"
                )
            }
            Self::Combos => f.write_str("a block does not hold a valid dynamic combo list"),
        }
    }
}

impl std::error::Error for ReadError {}

fn push(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn word(data: &[u8], offset: usize) -> Result<u32, ReadError> {
    let end = offset.checked_add(4).ok_or(ReadError::Truncated)?;
    let bytes: [u8; 4] = data
        .get(offset..end)
        .and_then(|slice| slice.try_into().ok())
        .ok_or(ReadError::Truncated)?;
    Ok(u32::from_le_bytes(bytes))
}

/// Fits `value` in a `u32`: sizes written here are bounded by [`MAX_BLOCK_SIZE`] or by the
/// number of combos, so a failure is a caller bug turned into an error.
fn narrow(value: usize) -> Result<u32, WriteError> {
    u32::try_from(value).map_err(|_| WriteError::TooLarge)
}

impl ShaderFile {
    /// Serializes the file with stored (uncompressed) blocks.
    ///
    /// # Errors
    ///
    /// Fails when the combo structure is empty or uneven, or a combo is too large for a block.
    pub fn to_bytes(&self) -> Result<Vec<u8>, WriteError> {
        let dynamic_count = self.static_combos.first().map_or(0, |s| s.dynamic.len());
        if dynamic_count == 0 {
            return Err(WriteError::Empty);
        }
        if self
            .static_combos
            .iter()
            .any(|s| s.dynamic.len() != dynamic_count)
        {
            return Err(WriteError::Uneven);
        }
        let mut bodies = Vec::new();
        for combo in &self.static_combos {
            bodies.push(encode_static(combo)?);
        }
        let records = self.static_combos.len() + 1;
        let first_offset = HEADER_BYTES + records * 8 + 4;
        let mut out = Vec::with_capacity(first_offset);
        push(&mut out, VERSION);
        push(&mut out, narrow(self.static_combos.len() * dynamic_count)?);
        push(&mut out, narrow(dynamic_count)?);
        push(&mut out, 0);
        push(&mut out, self.centroid_mask);
        push(&mut out, narrow(records)?);
        push(&mut out, self.source_crc);
        let mut offset = first_offset;
        for (combo, body) in self.static_combos.iter().zip(&bodies) {
            push(&mut out, combo.id);
            push(&mut out, narrow(offset)?);
            offset += body.len();
        }
        push(&mut out, END_MARKER);
        push(&mut out, narrow(offset)?);
        push(&mut out, 0);
        for body in bodies {
            out.extend_from_slice(&body);
        }
        Ok(out)
    }

    /// Parses a file whose blocks are all stored.
    ///
    /// # Errors
    ///
    /// Fails for other versions, damaged tables or offsets, and compressed blocks.
    pub fn from_bytes(data: &[u8]) -> Result<Self, ReadError> {
        let version = word(data, 0)?;
        if version != VERSION {
            return Err(ReadError::Version(version));
        }
        let centroid_mask = word(data, 16)?;
        let record_count = word(data, 20)? as usize;
        let source_crc = word(data, 24)?;
        if record_count == 0 || record_count > data.len() / 8 {
            return Err(ReadError::Records);
        }
        let mut records = Vec::with_capacity(record_count);
        for index in 0..record_count {
            let at = HEADER_BYTES + index * 8;
            records.push((word(data, at)?, word(data, at + 4)? as usize));
        }
        let &(last_id, end) = records.last().ok_or(ReadError::Records)?;
        if last_id != END_MARKER || end > data.len() {
            return Err(ReadError::Records);
        }
        let mut static_combos = Vec::with_capacity(record_count - 1);
        for (&(id, start), &(_, stop)) in records.iter().zip(records.iter().skip(1)) {
            let body = data.get(start..stop).ok_or(ReadError::Records)?;
            static_combos.push(StaticCombo {
                id,
                dynamic: decode_static(body)?,
            });
        }
        Ok(Self {
            centroid_mask,
            source_crc,
            static_combos,
        })
    }
}

/// Encodes one static combo as stored blocks followed by the end marker.
fn encode_static(combo: &StaticCombo) -> Result<Vec<u8>, WriteError> {
    let mut out = Vec::new();
    let mut block = Vec::new();
    for dynamic in &combo.dynamic {
        let size = narrow(dynamic.bytecode.len())?;
        if dynamic.bytecode.len() + 8 >= MAX_BLOCK_SIZE {
            return Err(WriteError::TooLarge);
        }
        if block.len() + 8 + dynamic.bytecode.len() >= MAX_BLOCK_SIZE {
            flush(&mut out, &mut block)?;
        }
        push(&mut block, dynamic.id);
        push(&mut block, size);
        block.extend_from_slice(&dynamic.bytecode);
    }
    flush(&mut out, &mut block)?;
    push(&mut out, END_MARKER);
    Ok(out)
}

fn flush(out: &mut Vec<u8>, block: &mut Vec<u8>) -> Result<(), WriteError> {
    if !block.is_empty() {
        push(out, ENCODING_STORED | narrow(block.len())?);
        out.append(block);
    }
    Ok(())
}

/// Decodes the blocks of one static combo (up to, and including, its end marker).
fn decode_static(data: &[u8]) -> Result<Vec<DynamicCombo>, ReadError> {
    let mut combos = Vec::new();
    let mut at = 0;
    loop {
        let header = word(data, at)?;
        at += 4;
        if header == END_MARKER {
            return Ok(combos);
        }
        let encoding = header & ENCODING_MASK;
        if encoding != ENCODING_STORED {
            return Err(ReadError::Encoding(encoding));
        }
        let size = (header & SIZE_MASK) as usize;
        let end = at.checked_add(size).ok_or(ReadError::Truncated)?;
        let payload = data.get(at..end).ok_or(ReadError::Truncated)?;
        at = end;
        let mut inner = 0;
        while inner < payload.len() {
            let id = word(payload, inner)?;
            let length = word(payload, inner + 4)? as usize;
            let start = inner + 8;
            let stop = start.checked_add(length).ok_or(ReadError::Combos)?;
            let bytecode = payload.get(start..stop).ok_or(ReadError::Combos)?;
            combos.push(DynamicCombo {
                id,
                bytecode: bytecode.to_vec(),
            });
            inner = stop;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn combo(id: u32, len: usize) -> DynamicCombo {
        DynamicCombo {
            id,
            bytecode: (0..len).map(|i| u8::try_from(i % 251).unwrap()).collect(),
        }
    }

    fn file(statics: u32, dynamics: u32, len: usize) -> ShaderFile {
        ShaderFile {
            centroid_mask: 0,
            source_crc: 0xDEAD_BEEF,
            static_combos: (0..statics)
                .map(|s| StaticCombo {
                    id: s,
                    dynamic: (0..dynamics).map(|d| combo(d, len + d as usize)).collect(),
                })
                .collect(),
        }
    }

    #[test]
    fn layout_of_the_smallest_file() {
        let bytes = file(1, 1, 4).to_bytes().unwrap();
        let words: Vec<u32> = bytes[..44]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect();
        // version, total, dynamic, flags, centroid, records, crc
        assert_eq!(words[..7], [6, 1, 1, 0, 0, 2, 0xDEAD_BEEF]);
        // {0, first block}, {end marker, end of file}, zero word
        assert_eq!(words[7], 0);
        assert_eq!(words[8], 0x30);
        assert_eq!(words[9], u32::MAX);
        assert_eq!(words[10] as usize, bytes.len());
        // stored block of 8 + 4 bytes
        assert_eq!(
            u32::from_le_bytes(bytes[0x30..0x34].try_into().unwrap()),
            0x8000_000C
        );
        assert_eq!(bytes[bytes.len() - 4..], u32::MAX.to_le_bytes());
    }

    #[test]
    fn round_trips() {
        for (s, d, len) in [(1, 1, 4), (2, 8, 100), (3, 2, 5000)] {
            let original = file(s, d, len);
            let parsed = ShaderFile::from_bytes(&original.to_bytes().unwrap()).unwrap();
            assert_eq!(parsed, original);
        }
    }

    #[test]
    fn large_combos_are_split_into_several_blocks() {
        let original = file(1, 5, 60_000);
        let bytes = original.to_bytes().unwrap();
        assert_eq!(ShaderFile::from_bytes(&bytes).unwrap(), original);
        let blocks = bytes
            .windows(4)
            .filter(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]) >> 30 == 2)
            .count();
        assert!(blocks >= 3);
    }

    #[test]
    fn rejects_unwritable_files() {
        assert_eq!(ShaderFile::default().to_bytes(), Err(WriteError::Empty));
        let mut uneven = file(2, 2, 4);
        uneven.static_combos[1].dynamic.truncate(1);
        assert_eq!(uneven.to_bytes(), Err(WriteError::Uneven));
        assert_eq!(
            file(1, 1, MAX_BLOCK_SIZE).to_bytes(),
            Err(WriteError::TooLarge)
        );
    }

    #[test]
    fn rejects_damaged_files() {
        let bytes = file(1, 2, 16).to_bytes().unwrap();
        for cut in [0, 3, 20, 40, bytes.len() - 1] {
            assert!(
                ShaderFile::from_bytes(&bytes[..cut]).is_err(),
                "cut at {cut}"
            );
        }
        let mut wrong = bytes.clone();
        wrong[0] = 5;
        assert_eq!(ShaderFile::from_bytes(&wrong), Err(ReadError::Version(5)));
        let mut compressed = bytes;
        let first = u32::from_le_bytes(compressed[0x30..0x34].try_into().unwrap());
        compressed[0x30..0x34].copy_from_slice(&((first & SIZE_MASK) | 0x4000_0000).to_le_bytes());
        assert_eq!(
            ShaderFile::from_bytes(&compressed),
            Err(ReadError::Encoding(0x4000_0000))
        );
    }
}
