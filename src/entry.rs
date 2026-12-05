// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! What happens when Garry's Mod loads this DLL as a binary module.

use std::ffi::{c_char, c_int, c_void};

use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};

use crate::engine::image::Image;
use crate::engine::shader_system;
use crate::engine::unwind::FunctionTable;
use crate::log;

/// File name of the shader DLL. The engine's mod-shader loader looks for `game_shader_dx<N>.dll`
/// in the `GAMEBIN` path at start-up.
const SHADER_DLL: &core::ffi::CStr = c"game_shader_dx9.dll";
const SEARCH_PATH: &core::ffi::CStr = c"GAMEBIN";

type CreateInterfaceFn = unsafe extern "C" fn(*const c_char, *mut c_int) -> *mut c_void;

/// Makes sure the engine has loaded the shader DLL: if it did so at start-up there is
/// nothing to do, otherwise loads it now through the engine's own `LoadShaderDLL`.
pub(crate) fn open() {
    log::info(&format!("module loaded, build {}", crate::BUILD));
    log::report_debug_variables();
    // SAFETY: a valid NUL-terminated module name.
    if !unsafe { GetModuleHandleA(SHADER_DLL.as_ptr().cast()) }.is_null() {
        log::info("shader DLL was loaded by the engine at start-up");
        return;
    }
    match load_now() {
        Ok(true) => log::info("shader DLL loaded at run time"),
        Ok(false) => log::info(
            "the engine could not load game_shader_dx9.dll from GAMEBIN; is it installed?",
        ),
        Err(e) => log::info(&format!(
            "run-time registration unavailable, nothing was changed: {e}"
        )),
    }
}

fn load_now() -> Result<bool, String> {
    // SAFETY: valid NUL-terminated module name.
    let module = unsafe { GetModuleHandleA(c"materialsystem.dll".as_ptr().cast()) };
    if module.is_null() {
        return Err("materialsystem.dll is not loaded".to_owned());
    }
    // SAFETY: `module` is the engine's material system, which is never unloaded.
    let image = unsafe { Image::from_loaded_module(module.cast()) }.map_err(|e| e.to_string())?;
    let functions = FunctionTable::new(&image);

    // SAFETY: valid handle and NUL-terminated export name.
    let export = unsafe { GetProcAddress(module, c"CreateInterface".as_ptr().cast()) }
        .ok_or("materialsystem.dll has no CreateInterface")?;
    // SAFETY: `CreateInterface` has exactly this signature in every Source module.
    let create: CreateInterfaceFn = unsafe { std::mem::transmute(export) };
    let mut code = 0;
    // SAFETY: valid name and writable return code.
    let interface = unsafe { create(c"ShaderSystem002".as_ptr(), &raw mut code) };
    if interface.is_null() {
        return Err("ShaderSystem002 is not available".to_owned());
    }

    let resolved =
        shader_system::resolve(&image, &functions, interface as u64).map_err(|e| e.to_string())?;
    log::info(&format!(
        "LoadShaderDLL resolved: vtable slot {}",
        resolved.slot
    ));
    // SAFETY: resolved from the live materialsystem.dll; called on the main thread from
    // `gmod13_open`; the shader DLL stays loaded because the engine owns its module handle
    // and this DLL is never unloaded while it is registered.
    Ok(unsafe { resolved.call(SHADER_DLL, SEARCH_PATH) })
}
