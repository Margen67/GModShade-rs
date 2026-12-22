// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! The committed `.vcs` files must be exactly what `src/shader_files.rs` generates.

use std::path::Path;

#[test]
fn shipped_shader_files_are_current() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("addon/shaders/fxc");
    for (name, expected) in gmodshade::shader_files::files().unwrap() {
        let on_disk =
            std::fs::read(dir.join(&name)).expect("run `cargo run --example gen_shaders`");
        assert!(
            on_disk == expected,
            "{name} is stale; run `cargo run --example gen_shaders`"
        );
    }
}

#[test]
fn shipped_texture_is_current() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("addon/materials/gmodshaders")
        .join(gmodshade::texture_files::FILE_NAME);
    let on_disk = std::fs::read(path).expect("run `cargo run --example gen_textures`");
    assert!(
        on_disk == gmodshade::texture_files::alpha_test_vtf(),
        "the texture is stale; run `cargo run --example gen_textures`"
    );
}
