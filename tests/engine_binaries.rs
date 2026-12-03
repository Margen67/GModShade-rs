// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! Checks the engine-analysis code against the real engine DLLs.
//!
//! These need proprietary binaries, so they are skipped unless `GMODSHADE_GMOD_BIN` points at
//! a directory holding `materialsystem.dll` (the game's `bin/win64`). Run with
//! `GMODSHADE_GMOD_BIN=... cargo test --test engine_binaries`.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "test code: a panic is a failure"
)]

use std::path::PathBuf;

use gmodshade::engine::image::Image;
use gmodshade::engine::shader_system::{self, SHADER_SYSTEM_CLASS};
use gmodshade::engine::unwind::FunctionTable;
use gmodshade::engine::{rtti, xref};
use iced_x86 as _;
use memchr as _;
use object::pe::{ImageDosHeader, ImageNtHeaders64};
use object::read::pe::{ImageNtHeaders, ImageOptionalHeader};

/// Lays a PE file out as the loader would (headers, then each section at its RVA).
fn map_file(file: &[u8]) -> Vec<u8> {
    let dos = ImageDosHeader::parse(file).expect("dos");
    let mut offset = dos.nt_headers_offset().into();
    let (nt, _) = ImageNtHeaders64::parse(file, &mut offset).expect("nt");
    let sections = nt.sections(file, offset).expect("sections");
    let size = nt.optional_header().size_of_image() as usize;
    let mut out = vec![0; size];
    let headers = nt.optional_header().size_of_headers() as usize;
    out[..headers].copy_from_slice(&file[..headers]);
    for s in sections.iter() {
        let (start, len) = s.pe_file_range();
        let dest = s.virtual_address.get(object::LittleEndian) as usize;
        let len = (len as usize).min(s.virtual_size.get(object::LittleEndian) as usize);
        out[dest..dest + len].copy_from_slice(&file[start as usize..start as usize + len]);
    }
    out
}

fn load(name: &str) -> Option<(Vec<u8>, u64)> {
    let dir = PathBuf::from(std::env::var_os("GMODSHADE_GMOD_BIN")?);
    let file = std::fs::read(dir.join(name)).ok()?;
    let dos = ImageDosHeader::parse(&*file).ok()?;
    let mut offset = dos.nt_headers_offset().into();
    let (nt, _) = ImageNtHeaders64::parse(&*file, &mut offset).ok()?;
    let base = nt.optional_header().image_base();
    Some((map_file(&file), base))
}

#[test]
fn resolves_load_shader_dll_in_materialsystem() {
    let Some((data, base)) = load("materialsystem.dll") else {
        eprintln!("skipped: GMODSHADE_GMOD_BIN not set");
        return;
    };
    let image = Image::new(&data, base).expect("image");
    let functions = FunctionTable::new(&image);
    assert!(functions.chunks().len() > 1000);

    let tables = rtti::find_vtables(&image, SHADER_SYSTEM_CLASS);
    assert_eq!(
        tables
            .iter()
            .map(|t| t.subobject_offset)
            .collect::<Vec<_>>(),
        [0, 8]
    );

    // The ShaderSystem002 interface is the secondary subobject of the global object.
    let secondary = tables[1].rva;
    let object = (0..image.bytes().len() as u32)
        .step_by(8)
        .find(|&rva| {
            image.u64_at(rva) == Some(base + u64::from(secondary))
                && image
                    .section_at(rva)
                    .is_some_and(gmodshade::engine::image::Section::is_writable)
        })
        .expect("global object");
    let resolved =
        shader_system::resolve(&image, &functions, base + u64::from(object)).expect("resolve");
    assert_eq!(resolved.object, base + u64::from(object) - 8);
    assert_eq!(resolved.slot, 21);
    assert!(
        image
            .rva_of(resolved.function)
            .is_some_and(|rva| image.is_code(rva))
    );
}

#[test]
fn unwind_chain_maps_chunk_to_function_start() {
    let Some((data, base)) = load("materialsystem.dll") else {
        return;
    };
    let image = Image::new(&data, base).expect("image");
    let functions = FunctionTable::new(&image);
    let strings = xref::find_cstrings(&image, b"ShaderDLL004");
    let first = *strings.first().expect("the ShaderDLL004 string");
    let refs = xref::find_rip_references(&image, &functions, first);
    assert!(refs.iter().any(|&r| functions.function_start(r).is_some()));
}
