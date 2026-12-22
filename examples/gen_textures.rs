// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! Writes the shipped test textures into `addon/materials/gmodshaders`.
//!
//! Run `cargo run --locked --example gen_textures` after changing `src/texture_files.rs`; the
//! `shipped_texture_is_current` test fails until the file matches.

use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("addon/materials/gmodshaders");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(
        dir.join(gmodshade::texture_files::FILE_NAME),
        gmodshade::texture_files::alpha_test_vtf(),
    )?;
    println!("wrote {}", gmodshade::texture_files::FILE_NAME);
    Ok(())
}
