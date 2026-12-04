// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! Writes the shipped `.vcs` shader files into `addon/shaders/fxc`.
//!
//! Run `cargo run --locked --example gen_shaders` after changing `src/shader_files.rs`; the
//! `shipped_shader_files_are_current` test fails until the files match.

use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("addon/shaders/fxc");
    std::fs::create_dir_all(&dir)?;
    for (name, bytes) in gmodshade::shader_files::files()? {
        std::fs::write(dir.join(&name), bytes)?;
        println!("wrote {name}");
    }
    Ok(())
}
