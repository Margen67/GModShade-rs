// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! The `ShaderDLL004` object the engine asks this DLL for.
//!
//! Layout and call order verified against the game's own shader DLL (see
//! `docs/reverse-engineering/shader-registration.md`): the primary vtable has six slots and
//! the engine calls slot 0 with `(factory, false)`, then `ShaderCount`/`GetShader`.

use std::ffi::{CStr, c_char, c_int, c_void};

use crate::shader::{self, Shader};

const INTERFACE_NAME: &[u8] = b"ShaderDLL004";

#[repr(C)]
struct Vtable {
    connect: extern "C" fn(*mut ShaderDll, *const c_void, bool) -> bool,
    disconnect: extern "C" fn(*mut ShaderDll, bool),
    shader_count: extern "C" fn(*const ShaderDll) -> c_int,
    get_shader: extern "C" fn(*mut ShaderDll, c_int) -> *const Shader,
    /// `Connect(factory)`: the engine's other connect entry point; forwards to slot 0.
    connect_simple: extern "C" fn(*mut ShaderDll, *const c_void) -> bool,
    /// `Disconnect()`: forwards to slot 1.
    disconnect_simple: extern "C" fn(*mut ShaderDll),
}

#[repr(C)]
struct ShaderDll {
    vtable: &'static Vtable,
}

static VTABLE: Vtable = Vtable {
    connect,
    disconnect,
    shader_count,
    get_shader,
    connect_simple,
    disconnect_simple,
};

static DLL: ShaderDll = ShaderDll { vtable: &VTABLE };

/// `CreateInterface`-style factory the engine passes to `Connect`.
type Factory = unsafe extern "C" fn(*const c_char, *mut c_int) -> *mut c_void;

extern "C" fn connect(
    _this: *mut ShaderDll,
    factory: *const c_void,
    is_material_system: bool,
) -> bool {
    crate::log::report_debug_variables();
    crate::log::info(&format!(
        "shader DLL connected (is_material_system = {is_material_system})"
    ));
    if factory.is_null() {
        return false;
    }
    // SAFETY: the engine passes its interface factory, which has this signature.
    let factory: Factory = unsafe { std::mem::transmute(factory) };
    // SAFETY: valid NUL-terminated name; a null return-code pointer is allowed.
    let system = unsafe { factory(c"ShaderSystem002".as_ptr(), std::ptr::null_mut()) };
    if system.is_null() {
        crate::log::info("the engine has no ShaderSystem002; the shader cannot draw");
        return false;
    }
    crate::api::set_shader_system(system);
    // SAFETY: valid NUL-terminated name; a null return-code pointer is allowed.
    let hardware = unsafe {
        factory(
            c"MaterialSystemHardwareConfig012".as_ptr(),
            std::ptr::null_mut(),
        )
    };
    if hardware.is_null() {
        crate::log::info(
            "the engine has no MaterialSystemHardwareConfig012; the flashlight colour is not scaled like the stock shaders",
        );
    }
    crate::api::set_hardware_config(hardware);
    true
}

extern "C" fn disconnect(_this: *mut ShaderDll, _is_material_system: bool) {}

extern "C" fn shader_count(_this: *const ShaderDll) -> c_int {
    shader::count()
}

extern "C" fn get_shader(_this: *mut ShaderDll, index: c_int) -> *const Shader {
    shader::get(index)
}

extern "C" fn connect_simple(this: *mut ShaderDll, factory: *const c_void) -> bool {
    connect(this, factory, false)
}

extern "C" fn disconnect_simple(this: *mut ShaderDll) {
    disconnect(this, false);
}

/// Implements `CreateInterface`.
///
/// # Safety
///
/// `name` must be a valid NUL-terminated string and `return_code` null or writable.
pub(crate) unsafe fn create_interface(name: *const c_char, return_code: *mut c_int) -> *mut c_void {
    // SAFETY: guaranteed by the caller.
    let requested = unsafe { CStr::from_ptr(name) }.to_bytes();
    let found = requested == INTERFACE_NAME;
    if !return_code.is_null() {
        // SAFETY: non-null and writable per the caller's contract.
        unsafe {
            return_code.write(c_int::from(!found));
        }
    }
    if found {
        // The engine only calls through the vtable and never writes the object.
        (&raw const DLL).cast_mut().cast()
    } else {
        std::ptr::null_mut()
    }
}
