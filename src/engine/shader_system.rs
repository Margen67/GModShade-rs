// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! Locating `CShaderSystem::LoadShaderDLL` in `materialsystem.dll` without a signature.
//!
//! `materialsystem.dll` exports the `ShaderSystem002` interface. That interface pointer is
//! the *secondary-base* subobject of the engine's `CShaderSystem` object. The virtual
//! function that loads a shader DLL is a slot of the *primary* vtable, and is identified
//! as the only slot whose code references the string `ShaderDLL004` (the interface it asks
//! the freshly loaded DLL for). See `docs/reverse-engineering/shader-registration.md`.

use std::ffi::{CStr, c_char, c_void};
use std::fmt;

use crate::engine::image::Image;
use crate::engine::rtti;
use crate::engine::unwind::FunctionTable;
use crate::engine::xref;

/// Decorated RTTI name of the class that implements `ShaderSystem002`.
pub const SHADER_SYSTEM_CLASS: &[u8] = b".?AVCShaderSystem@@";
/// The interface `LoadShaderDLL` requests from a shader DLL.
pub const SHADER_DLL_INTERFACE: &[u8] = b"ShaderDLL004";
/// How many vtable slots are examined.
const MAX_SLOTS: usize = 64;

/// Why the shader system could not be resolved.
#[derive(Debug, PartialEq, Eq)]
pub enum ResolveError {
    /// The interface pointer is not inside `materialsystem.dll`.
    NotInImage,
    /// The pointer's vtable has no valid RTTI locator.
    NoRtti,
    /// The object is not a `CShaderSystem`.
    WrongClass(String),
    /// The object's primary vtable does not belong to `CShaderSystem`.
    NoPrimaryVtable,
    /// The `ShaderDLL004` string was not found exactly once.
    InterfaceString(usize),
    /// No vtable slot references `ShaderDLL004`.
    NoSlot,
    /// More than one vtable slot references `ShaderDLL004`.
    AmbiguousSlot(Vec<usize>),
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInImage => {
                f.write_str("the ShaderSystem002 pointer is outside materialsystem.dll")
            }
            Self::NoRtti => f.write_str("the ShaderSystem002 object has no readable RTTI"),
            Self::WrongClass(name) => {
                write!(f, "ShaderSystem002 is a `{name}`, not a CShaderSystem")
            }
            Self::NoPrimaryVtable => {
                f.write_str("the CShaderSystem object has an unexpected layout")
            }
            Self::InterfaceString(n) => {
                write!(
                    f,
                    "the string ShaderDLL004 occurs {n} times, expected exactly once"
                )
            }
            Self::NoSlot => {
                f.write_str("no CShaderSystem virtual function references ShaderDLL004")
            }
            Self::AmbiguousSlot(slots) => {
                write!(
                    f,
                    "several CShaderSystem virtual functions reference ShaderDLL004: {slots:?}"
                )
            }
        }
    }
}

impl std::error::Error for ResolveError {}

/// A validated `CShaderSystem::LoadShaderDLL`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadShaderDll {
    /// Address of the complete `CShaderSystem` object (the `this` for the call).
    pub object: u64,
    /// Index of the function in the primary vtable.
    pub slot: usize,
    /// Address of the function.
    pub function: u64,
}

/// The signature of `LoadShaderDLL`, from its disassembly: `this`, a module file name, a
/// search path ID, and whether the DLL is a mod shader DLL (which skips signature checks).
type LoadShaderDllFn =
    unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, bool) -> bool;

/// Resolves `LoadShaderDLL` from the `ShaderSystem002` interface pointer `interface`.
///
/// `image` must be `materialsystem.dll`, and `functions` its unwind table.
///
/// # Errors
///
/// Returns why the engine's layout is not the expected one; nothing has been modified.
pub fn resolve(
    image: &Image<'_>,
    functions: &FunctionTable<'_>,
    interface: u64,
) -> Result<LoadShaderDll, ResolveError> {
    let interface_rva = image.rva_of(interface).ok_or(ResolveError::NotInImage)?;
    let vtable = image
        .u64_at(interface_rva)
        .and_then(|v| image.rva_of(v))
        .ok_or(ResolveError::NoRtti)?;
    let locator = rtti::locator_of(image, vtable).ok_or(ResolveError::NoRtti)?;
    if locator.name != SHADER_SYSTEM_CLASS {
        return Err(ResolveError::WrongClass(
            String::from_utf8_lossy(locator.name).into_owned(),
        ));
    }

    // The interface pointer is a subobject; step back to the complete object and check that
    // its first word is the primary vtable of the same class.
    let object = interface - u64::from(locator.subobject_offset);
    let primary = image
        .rva_of(object)
        .and_then(|rva| image.u64_at(rva))
        .and_then(|v| image.rva_of(v))
        .and_then(|rva| rtti::locator_of(image, rva).map(|l| (rva, l)))
        .filter(|(_, l)| l.type_descriptor == locator.type_descriptor && l.subobject_offset == 0)
        .map(|(rva, _)| rva)
        .ok_or(ResolveError::NoPrimaryVtable)?;

    // Functions that reference the interface string.
    let strings = xref::find_cstrings(image, SHADER_DLL_INTERFACE);
    let &[string] = strings.as_slice() else {
        return Err(ResolveError::InterfaceString(strings.len()));
    };
    let referrers: Vec<u32> = xref::find_rip_references(image, functions, string)
        .into_iter()
        .filter_map(|instruction| functions.function_start(instruction))
        .collect();

    let slots = rtti::slots(image, primary, MAX_SLOTS);
    let matching: Vec<usize> = slots
        .iter()
        .enumerate()
        .filter(|&(_, &f)| {
            functions
                .function_start(f)
                .is_some_and(|s| referrers.contains(&s))
        })
        .map(|(i, _)| i)
        .collect();
    match matching.as_slice() {
        [] => Err(ResolveError::NoSlot),
        &[slot] => Ok(LoadShaderDll {
            object,
            slot,
            function: image.base() + u64::from(slots.get(slot).copied().unwrap_or(0)),
        }),
        _ => Err(ResolveError::AmbiguousSlot(matching)),
    }
}

impl LoadShaderDll {
    /// Calls `LoadShaderDLL(name, path_id, mod_shader_dll = true)` on the live engine.
    ///
    /// Returns what the engine returned: whether the DLL was loaded and connected.
    ///
    /// # Safety
    ///
    /// `self` must come from [`resolve`] on the live `materialsystem.dll`, the call must be
    /// made on the thread that owns the material system (the main thread), and the DLL that
    /// is loaded must stay loaded for the rest of the process: the engine keeps pointers to
    /// the shaders it registers.
    #[must_use]
    pub unsafe fn call(&self, name: &CStr, path_id: &CStr) -> bool {
        // SAFETY: `function` is the address of a function with exactly this signature,
        // established by `resolve` from the engine's own code.
        let function: LoadShaderDllFn = unsafe { std::mem::transmute(self.function as usize) };
        // SAFETY: the caller guarantees the object, thread and lifetime requirements.
        unsafe {
            function(
                self.object as *mut c_void,
                name.as_ptr(),
                path_id.as_ptr(),
                true,
            )
        }
    }
}
