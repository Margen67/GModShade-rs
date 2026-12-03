// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! Finding the code that references a piece of data, by decoding instructions.

use iced_x86::{Decoder, DecoderOptions, Instruction};

use crate::engine::image::Image;
use crate::engine::unwind::FunctionTable;

/// RVAs of every NUL-delimited occurrence of `needle` as a whole C string in a non-code
/// section: the byte before must be NUL (so `"xShaderDLL004"` does not match) and the byte
/// after must be NUL.
#[must_use]
pub fn find_cstrings(image: &Image<'_>, needle: &[u8]) -> Vec<u32> {
    let mut found = Vec::new();
    for hit in memchr::memmem::find_iter(image.bytes(), needle) {
        let Ok(rva) = u32::try_from(hit) else { continue };
        if image.is_code(rva) || image.section_at(rva).is_none() {
            continue;
        }
        let before_ok = hit == 0 || image.bytes().get(hit - 1) == Some(&0);
        let after_ok = image.bytes().get(hit + needle.len()) == Some(&0);
        if before_ok && after_ok {
            found.push(rva);
        }
    }
    found
}

/// RVAs of every instruction that has a RIP-relative memory operand addressing `target`
/// (an RVA). Only code inside functions known to the unwind tables is decoded, so bytes
/// of data embedded in code cannot produce false matches.
#[must_use]
pub fn find_rip_references(
    image: &Image<'_>,
    functions: &FunctionTable<'_>,
    target: u32,
) -> Vec<u32> {
    let target_address = image.base() + u64::from(target);
    let mut found = Vec::new();
    let mut instruction = Instruction::default();
    for chunk in functions.chunks() {
        let Some(code) = image.slice(chunk.begin, (chunk.end - chunk.begin) as usize) else {
            continue;
        };
        let ip = image.base() + u64::from(chunk.begin);
        let mut decoder = Decoder::with_ip(64, code, ip, DecoderOptions::NONE);
        while decoder.can_decode() {
            decoder.decode_out(&mut instruction);
            if !instruction.is_invalid()
                && instruction.is_ip_rel_memory_operand()
                && instruction.ip_rel_memory_address() == target_address
            {
                if let Some(rva) = image.rva_of(instruction.ip()) {
                    found.push(rva);
                }
            }
        }
    }
    found
}
