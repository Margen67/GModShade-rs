// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! The x64 unwind tables (`.pdata`): the authoritative list of where functions are.
//!
//! The MSVC optimiser splits functions into several non-adjacent *chunks*; every chunk has
//! its own `RUNTIME_FUNCTION`, and all but the first are chained to their parent through
//! their `UNWIND_INFO`. Following those chains gives the exact owner of any instruction,
//! which is what lets a string reference be attributed to a virtual function reliably.

use crate::engine::image::Image;

/// One `RUNTIME_FUNCTION`: a chunk of code `[begin, end)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chunk {
    /// First RVA of the chunk.
    pub begin: u32,
    /// RVA one past the chunk's last byte.
    pub end: u32,
    /// RVA of the chunk's `UNWIND_INFO`.
    pub unwind: u32,
}

const UNW_FLAG_CHAININFO: u8 = 4;
/// Longest chain followed; real chains are one or two links.
const MAX_CHAIN: usize = 16;

/// What a chunk is chained to.
enum Parent {
    /// The chunk starts its function.
    None,
    /// The chunk continues the function that starts at (or continues in) this chunk.
    Chained(Chunk),
}

/// All chunks of an image, sorted by address.
#[derive(Debug)]
pub struct FunctionTable<'a> {
    image: &'a Image<'a>,
    chunks: Vec<Chunk>,
}

impl<'a> FunctionTable<'a> {
    /// Reads the image's exception directory. Entries that do not describe code inside the
    /// image are dropped.
    #[must_use]
    pub fn new(image: &'a Image<'a>) -> Self {
        let mut chunks: Vec<Chunk> = image
            .exception_directory()
            .unwrap_or_default()
            .as_chunks::<12>()
            .0
            .iter()
            .filter_map(|entry| {
                let word = |i: usize| -> Option<u32> {
                    Some(u32::from_le_bytes(
                        entry.get(i * 4..i * 4 + 4)?.try_into().ok()?,
                    ))
                };
                let chunk = Chunk {
                    begin: word(0)?,
                    end: word(1)?,
                    unwind: word(2)?,
                };
                (chunk.begin < chunk.end && image.is_code(chunk.begin)).then_some(chunk)
            })
            .collect();
        chunks.sort_unstable_by_key(|c| c.begin);
        Self { image, chunks }
    }

    /// All chunks.
    #[must_use]
    pub fn chunks(&self) -> &[Chunk] {
        &self.chunks
    }

    /// The chunk containing `rva`.
    #[must_use]
    pub fn chunk_at(&self, rva: u32) -> Option<Chunk> {
        let idx = self
            .chunks
            .partition_point(|c| c.begin <= rva)
            .checked_sub(1)?;
        let chunk = *self.chunks.get(idx)?;
        (rva < chunk.end).then_some(chunk)
    }

    /// The first chunk of the function that contains `rva`: follows the unwind chain from
    /// the chunk at `rva` to the chunk that is not chained to a parent.
    ///
    /// Returns `None` if `rva` is not in a known chunk or the chain is malformed.
    #[must_use]
    pub fn function_start(&self, rva: u32) -> Option<u32> {
        let mut chunk = self.chunk_at(rva)?;
        for _ in 0..MAX_CHAIN {
            match self.parent(chunk)? {
                Parent::Chained(parent) => chunk = parent,
                Parent::None => return Some(chunk.begin),
            }
        }
        None
    }

    /// The parent a chunk is chained to, or `None` if its unwind info cannot be read.
    fn parent(&self, chunk: Chunk) -> Option<Parent> {
        // A set low bit means "the real RUNTIME_FUNCTION is elsewhere"; not produced by MSVC.
        if chunk.unwind & 1 != 0 {
            return None;
        }
        let header = self.image.slice(chunk.unwind, 4)?;
        let flags = *header.first()? >> 3;
        if flags & UNW_FLAG_CHAININFO == 0 {
            return Some(Parent::None);
        }
        let code_count = usize::from(*header.get(2)?);
        // The unwind codes are padded to an even count; the chained entry follows them.
        let chain_at = usize::try_from(chunk.unwind).ok()? + 4 + code_count.div_ceil(2) * 4;
        let entry = self.image.slice(u32::try_from(chain_at).ok()?, 12)?;
        let begin = u32::from_le_bytes(entry.get(0..4)?.try_into().ok()?);
        self.chunk_at(begin).map(Parent::Chained)
    }
}
