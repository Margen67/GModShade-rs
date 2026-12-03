// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! MSVC x64 run-time type information: finding a class's virtual function tables by name.
//!
//! Layout used (all offsets are RVAs relative to the image base, which is how x64 MSVC
//! stores them):
//!
//! * `TypeDescriptor`: `+0` vtable pointer, `+8` spare, `+16` decorated name (`.?AVName@@`).
//! * `CompleteObjectLocator`: `+0` signature (1), `+4` offset of the subobject within the
//!   complete object, `+8` constructor displacement, `+12` RVA of the type descriptor,
//!   `+16` RVA of the class hierarchy descriptor, `+20` RVA of this locator itself.
//! * The pointer to the locator is stored in the 8 bytes *before* the first virtual function
//!   pointer of every vtable.

use crate::engine::image::Image;

/// One virtual function table of a class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VTable {
    /// RVA of the first virtual function pointer.
    pub rva: u32,
    /// RVA of the complete object locator.
    pub locator: u32,
    /// Offset of the subobject this table belongs to inside the complete object: 0 for the
    /// primary table, non-zero for tables of secondary bases.
    pub subobject_offset: u32,
}

/// What the complete object locator that precedes a vtable says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Locator<'a> {
    /// RVA of the locator.
    pub rva: u32,
    /// Offset of the subobject inside the complete object.
    pub subobject_offset: u32,
    /// RVA of the type descriptor.
    pub type_descriptor: u32,
    /// The decorated class name, e.g. `.?AVCShaderSystem@@`.
    pub name: &'a [u8],
}

const LOCATOR_SIGNATURE_X64: u32 = 1;
const TYPE_DESCRIPTOR_NAME_OFFSET: u32 = 16;
const MAX_NAME: usize = 256;

/// Reads the locator that precedes the vtable at `vtable_rva`, validating its signature and
/// self-reference.
#[must_use]
pub fn locator_of<'a>(image: &Image<'a>, vtable_rva: u32) -> Option<Locator<'a>> {
    let locator_slot = vtable_rva.checked_sub(8)?;
    let locator = image.rva_of(image.u64_at(locator_slot)?)?;
    if image.u32_at(locator)? != LOCATOR_SIGNATURE_X64 || image.u32_at(locator + 20)? != locator {
        return None;
    }
    let type_descriptor = image.u32_at(locator + 12)?;
    let name = image.cstr_at(
        type_descriptor.checked_add(TYPE_DESCRIPTOR_NAME_OFFSET)?,
        MAX_NAME,
    )?;
    Some(Locator {
        rva: locator,
        subobject_offset: image.u32_at(locator + 4)?,
        type_descriptor,
        name,
    })
}

/// Finds every vtable of the class with the decorated name `class_name`
/// (for example `b".?AVCShaderSystem@@"`), sorted by address.
#[must_use]
pub fn find_vtables(image: &Image<'_>, class_name: &[u8]) -> Vec<VTable> {
    let mut with_nul = class_name.to_vec();
    with_nul.push(0);

    // Type descriptors of that exact name.
    let descriptors: Vec<u32> = memchr::memmem::find_iter(image.bytes(), &with_nul)
        .filter_map(|hit| {
            u32::try_from(hit)
                .ok()?
                .checked_sub(TYPE_DESCRIPTOR_NAME_OFFSET)
        })
        .collect();

    let mut tables = Vec::new();
    for descriptor in descriptors {
        // Locators that point at the descriptor (the RVA is stored at locator + 12).
        for hit in memchr::memmem::find_iter(image.bytes(), &descriptor.to_le_bytes()) {
            let Some(locator) = u32::try_from(hit).ok().and_then(|h| h.checked_sub(12)) else {
                continue;
            };
            if image.is_code(locator)
                || image.u32_at(locator) != Some(LOCATOR_SIGNATURE_X64)
                || image.u32_at(locator + 20) != Some(locator)
            {
                continue;
            }
            let subobject_offset = image.u32_at(locator + 4).unwrap_or(0);
            let locator_address = (image.base() + u64::from(locator)).to_le_bytes();
            // The vtable follows the 8-byte pointer to its locator.
            for slot in memchr::memmem::find_iter(image.bytes(), &locator_address) {
                let Some(slot) = u32::try_from(slot).ok().filter(|s| s % 8 == 0) else {
                    continue;
                };
                if !image.is_code(slot) && image.section_at(slot).is_some() {
                    tables.push(VTable {
                        rva: slot + 8,
                        locator,
                        subobject_offset,
                    });
                }
            }
        }
    }
    tables.sort_unstable_by_key(|t| t.rva);
    tables.dedup();
    tables
}

/// The RVAs of the functions in a vtable: consecutive pointers into executable sections,
/// up to `limit`.
#[must_use]
pub fn slots(image: &Image<'_>, vtable: u32, limit: usize) -> Vec<u32> {
    (0..limit)
        .map_while(|i| {
            let at = vtable.checked_add(u32::try_from(i * 8).ok()?)?;
            let function = image.rva_of(image.u64_at(at)?)?;
            image.is_code(function).then_some(function)
        })
        .collect()
}
