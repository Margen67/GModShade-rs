// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! The debugging switches, as console variables.
//!
//! The console variables are created by the addon's Lua (`gmodshaders_<name>`, see
//! `addon/lua/autorun/gmodshade_rs.lua`), which writes their values to a small text file in the
//! game's `data` folder whenever one changes. The module reads that file (see
//! [`crate::runtime_settings`]). Reaching the engine's own console variable system from here would
//! need engine interfaces that have not been analysed, so this goes through a file instead.
//!
//! The file has one `name=value` per line. This module is the parser and the defaults; it does
//! no I/O of its own, so it is tested on any platform.

use std::path::{Path, PathBuf};

/// The file the Lua writes, relative to the game's `garrysmod/data` folder.
pub const FILE_NAME: &str = "gmodshade-rs_settings.txt";

#[allow(clippy::struct_excessive_bools)] // independent on/off switches
/// Every switch; the defaults are the behaviour without any debugging aid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Multiplier on the lighting in the lit pixel shader (`gmodshaders_light_scale`).
    pub light_scale: f32,
    /// Multiplier on the flashlight colour in the flashlight pixel shader
    /// (`gmodshaders_flashlight_scale`).
    pub flashlight_scale: f32,
    /// Do not turn on sRGB read and write for the lit shaders (`gmodshaders_skip_srgb`).
    pub skip_srgb: bool,
    /// Do not read the flashlight cookie (sampler 0) as sRGB (`gmodshaders_skip_cookie_srgb`).
    pub skip_cookie_srgb: bool,
    /// Do not mark lit materials as vertex lit (`gmodshaders_skip_vertex_lit`).
    pub skip_vertex_lit: bool,
    /// Do not commit the ambient cube (`gmodshaders_skip_ambient_cube`).
    pub skip_ambient_cube: bool,
    /// Do not reset the snapshot state first (`gmodshaders_skip_reset`).
    pub skip_reset: bool,
    /// Override of the vertex format flags (`gmodshaders_vertex_format`, hexadecimal).
    pub vertex_format: Option<i32>,
    /// Use the test vertex shader for lit materials (`gmodshaders_lit_vs_test`).
    pub lit_vs_test: bool,
    /// Use the test pixel shader for lit materials (`gmodshaders_lit_ps_test`).
    pub lit_ps_test: bool,
    /// Enable the lighting debugging materials, `$gmodshade_lit` 2 to 19, 21 and 22
    /// (`gmodshaders_debug_materials`).
    pub debug_materials: bool,
    /// Shader model of the unlit test shader: 30 (default, `vs_3_0`/`ps_3_0`) or 20
    /// (`gmodshaders_shader_model`).
    pub shader_model: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            light_scale: 1.0,
            flashlight_scale: 1.0,
            skip_srgb: false,
            skip_cookie_srgb: false,
            skip_vertex_lit: false,
            skip_ambient_cube: false,
            skip_reset: false,
            vertex_format: None,
            lit_vs_test: false,
            lit_ps_test: false,
            debug_materials: false,
            shader_model: 30,
        }
    }
}

fn flag(value: &str) -> bool {
    let value = value.trim();
    value.eq_ignore_ascii_case("true") || value.parse::<i64>().is_ok_and(|number| number != 0)
}

impl Settings {
    /// Reads the file's text; unknown names and unparsable values are ignored (the default
    /// stays).
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for line in text.lines() {
            let Some((name, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match name.trim() {
                "light_scale" => {
                    if let Some(scale) = value.parse::<f32>().ok().filter(|scale| scale.is_finite())
                    {
                        settings.light_scale = scale;
                    }
                }
                "flashlight_scale" => {
                    if let Some(scale) = value.parse::<f32>().ok().filter(|scale| scale.is_finite())
                    {
                        settings.flashlight_scale = scale;
                    }
                }
                "skip_srgb" => settings.skip_srgb = flag(value),
                "skip_cookie_srgb" => settings.skip_cookie_srgb = flag(value),
                "skip_vertex_lit" => settings.skip_vertex_lit = flag(value),
                "skip_ambient_cube" => settings.skip_ambient_cube = flag(value),
                "skip_reset" => settings.skip_reset = flag(value),
                "vertex_format" => {
                    settings.vertex_format =
                        i32::from_str_radix(value.trim_start_matches("0x"), 16).ok();
                }
                "lit_vs_test" => settings.lit_vs_test = flag(value),
                "lit_ps_test" => settings.lit_ps_test = flag(value),
                "debug_materials" => settings.debug_materials = flag(value),
                "shader_model" => {
                    if let Ok(model @ (20 | 30)) = value.parse::<u32>() {
                        settings.shader_model = model;
                    }
                }
                _ => {}
            }
        }
        settings
    }

    /// The switches that differ from the defaults, as `name=value`, for the console.
    #[must_use]
    pub fn non_default(&self) -> Vec<String> {
        let default = Self::default();
        let mut out = Vec::new();
        #[allow(clippy::float_cmp)] // the default is written, not computed
        if self.light_scale != default.light_scale {
            out.push(format!("light_scale={}", self.light_scale));
        }
        #[allow(clippy::float_cmp)] // the default is written, not computed
        if self.flashlight_scale != default.flashlight_scale {
            out.push(format!("flashlight_scale={}", self.flashlight_scale));
        }
        for (name, value, default) in [
            ("skip_srgb", self.skip_srgb, default.skip_srgb),
            (
                "skip_cookie_srgb",
                self.skip_cookie_srgb,
                default.skip_cookie_srgb,
            ),
            (
                "skip_vertex_lit",
                self.skip_vertex_lit,
                default.skip_vertex_lit,
            ),
            (
                "skip_ambient_cube",
                self.skip_ambient_cube,
                default.skip_ambient_cube,
            ),
            ("skip_reset", self.skip_reset, default.skip_reset),
            ("lit_vs_test", self.lit_vs_test, default.lit_vs_test),
            ("lit_ps_test", self.lit_ps_test, default.lit_ps_test),
            (
                "debug_materials",
                self.debug_materials,
                default.debug_materials,
            ),
        ] {
            if value != default {
                out.push(format!("{name}={}", u8::from(value)));
            }
        }
        if self.shader_model != default.shader_model {
            out.push(format!("shader_model={}", self.shader_model));
        }
        if let Some(format) = self.vertex_format {
            out.push(format!("vertex_format={format:#x}"));
        }
        out
    }
}

/// The lighting level a material is drawn with.
///
/// `$gmodshade_lit` 1 is the stock-structure lit shader (level 20), and the debugging ladder (2 to 19, 21 to 23) falls back to it unless
/// `gmodshaders_debug_materials` is on.
#[must_use]
pub const fn effective_level(raw: i32, debug_materials: bool) -> i32 {
    match raw {
        1 => 20,
        2..=19 | 21 | 22 | 23 if !debug_materials => 20,
        other => other,
    }
}

/// The `garrysmod/data/<FILE_NAME>` path for a module installed anywhere under `garrysmod`
/// (`bin/win64`, `lua/bin`): the first ancestor of `module` named `garrysmod`.
#[must_use]
pub fn settings_path(module: &Path) -> Option<PathBuf> {
    module
        .ancestors()
        .find(|dir| {
            dir.file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("garrysmod"))
        })
        .map(|dir| dir.join("data").join(FILE_NAME))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_text_is_the_defaults() {
        assert_eq!(Settings::parse(""), Settings::default());
        assert_eq!(Settings::default().non_default(), Vec::<String>::new());
    }

    #[test]
    fn every_switch_is_read() {
        let text = "debug_materials=1\nlight_scale=2.5\nskip_srgb=1\nskip_vertex_lit=true\nskip_ambient_cube=1\n\
                    skip_reset=0\nvertex_format=0x403\nlit_vs_test=1\nlit_ps_test=1\nshader_model=20\n\
                    flashlight_scale=4\nskip_cookie_srgb=1\n";
        let settings = Settings::parse(text);
        assert_eq!(
            settings,
            Settings {
                light_scale: 2.5,
                flashlight_scale: 4.0,
                skip_srgb: true,
                skip_cookie_srgb: true,
                skip_vertex_lit: true,
                skip_ambient_cube: true,
                skip_reset: false,
                vertex_format: Some(0x403),
                lit_vs_test: true,
                lit_ps_test: true,
                debug_materials: true,
                shader_model: 20,
            }
        );
        assert_eq!(
            settings.non_default(),
            [
                "light_scale=2.5",
                "flashlight_scale=4",
                "skip_srgb=1",
                "skip_cookie_srgb=1",
                "skip_vertex_lit=1",
                "skip_ambient_cube=1",
                "lit_vs_test=1",
                "lit_ps_test=1",
                "debug_materials=1",
                "shader_model=20",
                "vertex_format=0x403"
            ]
        );
    }

    #[test]
    fn the_debugging_ladder_needs_its_variable() {
        for raw in [0, 20] {
            assert_eq!(effective_level(raw, false), raw);
            assert_eq!(effective_level(raw, true), raw);
        }
        assert_eq!(effective_level(1, false), 20);
        assert_eq!(effective_level(1, true), 20);
        for raw in (2..=19).chain([21, 22]) {
            assert_eq!(effective_level(raw, false), 20);
            assert_eq!(effective_level(raw, true), raw);
        }
    }

    #[test]
    fn bad_values_and_unknown_names_keep_the_defaults() {
        let settings =
            Settings::parse("light_scale=abc\nlight_scale=inf\nvertex_format=zz\nnope=1\njunk\n");
        assert_eq!(settings, Settings::default());
        assert_eq!(
            Settings::parse("light_scale=nan").light_scale.to_bits(),
            1.0_f32.to_bits()
        );
    }

    #[test]
    fn whitespace_and_line_endings_are_tolerated() {
        let settings = Settings::parse(" light_scale = 0.5 \r\n skip_srgb = 1\r\n");
        assert!((settings.light_scale - 0.5).abs() < f32::EPSILON);
        assert!(settings.skip_srgb);
        assert_eq!(Settings::parse("vertex_format=\n").vertex_format, None);
    }

    #[test]
    fn the_file_is_found_from_either_install_location() {
        let expected = Path::new("C:/Steam/GarrysMod/garrysmod/data").join(FILE_NAME);
        for module in [
            "C:/Steam/GarrysMod/garrysmod/bin/win64/game_shader_dx9.dll",
            "C:/Steam/GarrysMod/garrysmod/lua/bin/gmcl_gmodshade_win64.dll",
        ] {
            assert_eq!(settings_path(Path::new(module)), Some(expected.clone()));
        }
        assert_eq!(settings_path(Path::new("C:/elsewhere/x.dll")), None);
    }
}
