// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! GModShade-rs: native custom material shaders for the 64-bit Windows `dev` branch of
//! Garry's Mod.
//!
//! The DLL is installed as `bin/win64/game_shader_dx9.dll`: the engine's own mod-shader loader
//! finds it at start-up, asks it for `ShaderDLL004` through [`CreateInterface`], and registers
//! the shaders it lists, exactly as it does for `game_shader_generic_garrysmod.dll`. It is never
//! unloaded, as the engine keeps pointers into it.
//!
//! Everything that touches the running game is Windows-only.

pub mod flag_state;
pub mod flashlight;
pub mod settings;
pub mod shader_files;
pub mod texture_files;
pub mod vcs;

#[cfg(windows)]
use std::ffi::{c_char, c_int, c_void};

#[cfg(windows)]
mod api;
#[cfg(windows)]
mod log;
#[cfg(windows)]
mod runtime_settings;
#[cfg(windows)]
mod shader;
#[cfg(windows)]
mod shader_dll;

/// The build identifier: the Git commit the module was built from.
pub const BUILD: &str = env!("GMODSHADE_BUILD");

/// The engine's interface factory (`CreateInterface`).
///
/// Returns the interface called `name`, or null, and stores 0 (`IFACE_OK`) or 1
/// (`IFACE_FAILED`) in `*return_code` if it is not null. The engine asks for `ShaderDLL004`.
///
/// # Safety
///
/// `name` must be a valid NUL-terminated string and `return_code` null or writable.
#[cfg(windows)]
#[allow(
    non_snake_case,
    reason = "the engine looks this export up by exactly this name"
)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn CreateInterface(
    name: *const c_char,
    return_code: *mut c_int,
) -> *mut c_void {
    // SAFETY: forwarded from this function's own contract.
    unsafe { shader_dll::create_interface(name, return_code) }
}
