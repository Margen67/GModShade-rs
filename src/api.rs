// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! Calls into the engine's shader interfaces, by vtable slot.
//!
//! Every slot number below was read from the game's own shader DLL, which makes the same
//! calls with the same arguments (see `docs/reverse-engineering/shader-registration.md`):
//! the evidence is named next to each constant. Slots that are only inferred say so.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::atomic::{AtomicPtr, Ordering};

/// `IShaderShadow::VertexShaderVertexFormat(flags, numTexCoords, texCoordDims, userDataSize)`.
/// Evidence: `g_premultiplied` calls slot 22 with (1, 1, null, 0) just before naming its shaders.
const SHADOW_VERTEX_FORMAT: usize = 22;
/// `IShaderShadow::SetVertexShader(name, staticIndex)`. Evidence: slot 23 is passed
/// `"g_premultiplied_vs20"`.
const SHADOW_SET_VERTEX_SHADER: usize = 23;
/// `IShaderShadow::SetPixelShader(name, staticIndex)`. Evidence: slot 24 is passed
/// `"g_premultiplied_ps20"`.
const SHADOW_SET_PIXEL_SHADER: usize = 24;
/// `IShaderShadow::EnableTexture(sampler, enable)`. Evidence: the stock draw functions call
/// slot 31 with `(0, true)`, and in `CShaderShadowDX8` it sets bit 0 of the byte at
/// `+0x518 + sampler` (name inferred from that).
const SHADOW_ENABLE_TEXTURE: usize = 31;
/// Slot 2: bit 0 of the flag byte at `+0x268` in `CShaderShadowDX8`; the engine's reset routine
/// (slot 0) calls it with 1 and the stock `g_premultiplied` with 0. Name inferred: depth writes.
const SHADOW_ENABLE_DEPTH_WRITES: usize = 2;
/// Slot 15: bit 6 of the same byte; reset sets 0, `g_premultiplied` sets 1 (with slot 16 storing
/// the two factors it is given). Name inferred: blending.
const SHADOW_ENABLE_BLENDING: usize = 15;
/// Slot 42: bit 3 of the byte at `+0x269`; reset sets 0, `g_premultiplied` sets 1 (slot 43 stores
/// two more factors). Name inferred: separate alpha blending.
const SHADOW_ENABLE_ALPHA_BLENDING: usize = 42;
/// `IShaderDynamicAPI::SetPixelShaderConstant(register, values, count, force)`. Evidence: the
/// stock `g_bloom` draw function calls slot 31 with a register index, a pointer to floats, 1 and
/// a zero byte (name inferred from that).
const API_SET_PIXEL_SHADER_CONSTANT: usize = 31;
/// `IShaderDynamicAPI::SetVertexShaderIndex(i)`. Inferred: the only dynamic-state call that
/// every stock shader makes (slot 40); shaders with a second index also call slot 41.
const API_SET_VERTEX_SHADER_INDEX: usize = 40;
/// `IShaderSystem::BindTexture(sampler, texture, frame)`. Evidence: the game's bind helper
/// calls slot 2 with exactly those arguments.
const SYSTEM_BIND_TEXTURE: usize = 2;
/// `IShaderSystem::TakeSnapshot()`. Evidence: the game's `Draw` calls slot 3 in the snapshot pass.
const SYSTEM_TAKE_SNAPSHOT: usize = 3;
/// `IShaderSystem::DrawSnapshot(bMakeActualDrawCall)`. Evidence: the game's `Draw` calls
/// slot 4 in the dynamic pass.
const SYSTEM_DRAW_SNAPSHOT: usize = 4;
/// `IMaterialVar::GetTextureValue()`. Evidence: the game's bind helper calls slot 0.
const VAR_GET_TEXTURE: usize = 0;

/// `IMaterialVar::IsDefined()`. Evidence: the game's `LoadTexture` helper calls slot 17 (0x88)
/// on a variable and returns early when the result is zero.
const VAR_IS_DEFINED: usize = 17;
/// `IShaderInit::LoadTexture(var, textureGroup, flags)`. Evidence: the same helper calls slot 0
/// of its saved `IShaderInit` with the variable, the saved texture group and the flags.
const INIT_LOAD_TEXTURE: usize = 0;

/// `IMaterialVar` offset of the integer value (read by the game's helpers).
const VAR_INT_OFFSET: usize = 0x10;

/// The `ShaderSystem002` interface the engine hands to `Connect`.
static SHADER_SYSTEM: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

/// Remembers the engine's `IShaderSystem`.
pub(crate) fn set_shader_system(system: *mut c_void) {
    SHADER_SYSTEM.store(system, Ordering::Release);
}

/// Reads the function pointer in `slot` of `object`'s vtable as a function of type `F`.
///
/// # Safety
///
/// `object` must point at a live C++ object with at least `slot + 1` virtual functions, and
/// `F` must be a function pointer type with exactly the signature of that virtual function.
unsafe fn method<F: Copy>(object: *const c_void, slot: usize) -> F {
    const { assert!(size_of::<F>() == size_of::<*const c_void>()) };
    // SAFETY: an object's first word is its vtable pointer (live object, per the caller).
    let vtable = unsafe { object.cast::<*const *const c_void>().read() };
    // SAFETY: the vtable has at least `slot + 1` entries (per the caller).
    let entry = unsafe { vtable.add(slot) };
    // SAFETY: the entry is a function pointer of type `F` (per the caller); `F` is
    // pointer-sized, checked above.
    unsafe { std::mem::transmute_copy(&*entry) }
}

type VertexFormatFn = unsafe extern "C" fn(*const c_void, c_int, c_int, *const c_int, c_int);
type SetShaderFn = unsafe extern "C" fn(*const c_void, *const c_char, c_int);
type SetIndexFn = unsafe extern "C" fn(*const c_void, c_int);
type SystemVoidFn = unsafe extern "C" fn(*const c_void);
type DrawSnapshotFn = unsafe extern "C" fn(*const c_void, bool);
type GetTextureFn = unsafe extern "C" fn(*const c_void) -> *const c_void;
type BindTextureFn = unsafe extern "C" fn(*const c_void, c_int, *const c_void, c_int);

/// `IShaderShadow::VertexShaderVertexFormat`.
///
/// # Safety
///
/// `shadow` must be the engine's `IShaderShadow`; `tex_coord_dims` null or valid.
pub(crate) unsafe fn vertex_format(
    shadow: *const c_void,
    flags: c_int,
    num_tex_coords: c_int,
    tex_coord_dims: *const c_int,
    user_data_size: c_int,
) {
    // SAFETY: the slot has this signature (see the constant's evidence).
    let function: VertexFormatFn = unsafe { method(shadow, SHADOW_VERTEX_FORMAT) };
    // SAFETY: forwarded contract.
    unsafe {
        function(
            shadow,
            flags,
            num_tex_coords,
            tex_coord_dims,
            user_data_size,
        );
    }
}

/// `IShaderShadow::EnableTexture`.
///
/// # Safety
///
/// `shadow` must be the engine's `IShaderShadow`, in the snapshot pass.
pub(crate) unsafe fn enable_texture(shadow: *const c_void, sampler: c_int, enable: bool) {
    // SAFETY: the slot has this signature (see the constant's evidence).
    let function: unsafe extern "C" fn(*const c_void, c_int, bool) =
        unsafe { method(shadow, SHADOW_ENABLE_TEXTURE) };
    // SAFETY: forwarded contract.
    unsafe {
        function(shadow, sampler, enable);
    }
}

/// Sets the snapshot state of an opaque draw explicitly (depth writes on, both blend stages
/// off), which is also what the engine's reset routine leaves; being explicit shows whether any
/// later change of that state is the engine's.
///
/// # Safety
///
/// `shadow` must be the engine's `IShaderShadow`, in the snapshot pass.
pub(crate) unsafe fn opaque_state(shadow: *const c_void) {
    for (slot, value) in [
        (SHADOW_ENABLE_DEPTH_WRITES, true),
        (SHADOW_ENABLE_BLENDING, false),
        (SHADOW_ENABLE_ALPHA_BLENDING, false),
    ] {
        // SAFETY: each of these slots takes one boolean (see the constants' evidence).
        let function: unsafe extern "C" fn(*const c_void, bool) = unsafe { method(shadow, slot) };
        // SAFETY: forwarded contract.
        unsafe {
            function(shadow, value);
        }
    }
}

/// `IShaderDynamicAPI::SetPixelShaderConstant` for one four-float register.
///
/// # Safety
///
/// `api` must be the engine's `IShaderDynamicAPI`, in the dynamic pass.
pub(crate) unsafe fn set_pixel_shader_constant(
    api: *const c_void,
    register: c_int,
    value: &[f32; 4],
) {
    // SAFETY: the slot has this signature (see the constant's evidence).
    let function: unsafe extern "C" fn(*const c_void, c_int, *const f32, c_int, bool) =
        unsafe { method(api, API_SET_PIXEL_SHADER_CONSTANT) };
    // SAFETY: `value` is four valid floats, one register's worth; the engine copies them.
    unsafe {
        function(api, register, value.as_ptr(), 1, false);
    }
}

/// `IShaderShadow::SetVertexShader`.
///
/// # Safety
///
/// `shadow` must be the engine's `IShaderShadow`.
pub(crate) unsafe fn set_vertex_shader(shadow: *const c_void, name: &CStr, static_index: c_int) {
    // SAFETY: the slot has this signature (see the constant's evidence).
    let function: SetShaderFn = unsafe { method(shadow, SHADOW_SET_VERTEX_SHADER) };
    // SAFETY: forwarded contract; `name` is NUL-terminated and static for the engine's use.
    unsafe {
        function(shadow, name.as_ptr(), static_index);
    }
}

/// `IShaderShadow::SetPixelShader`.
///
/// # Safety
///
/// `shadow` must be the engine's `IShaderShadow`.
pub(crate) unsafe fn set_pixel_shader(shadow: *const c_void, name: &CStr, static_index: c_int) {
    // SAFETY: the slot has this signature (see the constant's evidence).
    let function: SetShaderFn = unsafe { method(shadow, SHADOW_SET_PIXEL_SHADER) };
    // SAFETY: forwarded contract.
    unsafe {
        function(shadow, name.as_ptr(), static_index);
    }
}

/// `IShaderDynamicAPI::SetVertexShaderIndex`.
///
/// # Safety
///
/// `api` must be the engine's `IShaderDynamicAPI`.
pub(crate) unsafe fn set_vertex_shader_index(api: *const c_void, index: c_int) {
    // SAFETY: the slot has this signature (see the constant's evidence).
    let function: SetIndexFn = unsafe { method(api, API_SET_VERTEX_SHADER_INDEX) };
    // SAFETY: forwarded contract.
    unsafe {
        function(api, index);
    }
}

/// `IShaderSystem::TakeSnapshot`: turns the state set on the shadow into a render state.
///
/// Does nothing if the engine has not connected yet.
///
/// # Safety
///
/// Must be called from `DrawElements` in the snapshot pass.
pub(crate) unsafe fn take_snapshot() {
    let system = SHADER_SYSTEM.load(Ordering::Acquire);
    if system.is_null() {
        return;
    }
    // SAFETY: `system` is the engine's shader system, whose slot has this signature.
    let function: SystemVoidFn = unsafe { method(system, SYSTEM_TAKE_SNAPSHOT) };
    // SAFETY: as above.
    unsafe {
        function(system);
    }
}

/// `IShaderSystem::DrawSnapshot(true)`: issues the draw call for the current mesh.
///
/// # Safety
///
/// Must be called from `DrawElements` in the dynamic pass.
pub(crate) unsafe fn draw_snapshot() {
    let system = SHADER_SYSTEM.load(Ordering::Acquire);
    if system.is_null() {
        return;
    }
    // SAFETY: `system` is the engine's shader system, whose slot has this signature.
    let function: DrawSnapshotFn = unsafe { method(system, SYSTEM_DRAW_SNAPSHOT) };
    // SAFETY: as above.
    unsafe {
        function(system, true);
    }
}

/// Binds the texture held by `params[texture_param]` to `sampler`, using the frame number in
/// `params[frame_param]` (or frame 0 if `frame_param` is negative), like the game's own helper.
///
/// # Safety
///
/// `params` must be the engine's parameter array of this material, `texture_param` (and
/// `frame_param`, if not negative) indices into it.
pub(crate) unsafe fn bind_texture(
    params: *const *const c_void,
    sampler: c_int,
    texture_param: usize,
    frame_param: isize,
) {
    let system = SHADER_SYSTEM.load(Ordering::Acquire);
    if system.is_null() || params.is_null() {
        return;
    }
    // SAFETY: `texture_param` is a valid index (caller).
    let texture_var = unsafe { params.add(texture_param).read() };
    if texture_var.is_null() {
        return;
    }
    let frame = usize::try_from(frame_param).map_or(0, |index| {
        // SAFETY: `frame_param` is a valid index (caller).
        let var = unsafe { params.add(index).read() };
        if var.is_null() {
            0
        } else {
            // SAFETY: an `IMaterialVar` holds its integer at this offset.
            unsafe {
                var.cast::<u8>()
                    .add(VAR_INT_OFFSET)
                    .cast::<c_int>()
                    .read_unaligned()
            }
        }
    });
    // SAFETY: slot 0 of an `IMaterialVar` is `GetTextureValue` (evidence on the constant).
    let get_texture: GetTextureFn = unsafe { method(texture_var, VAR_GET_TEXTURE) };
    // SAFETY: `texture_var` is a live material variable.
    let texture = unsafe { get_texture(texture_var) };
    // SAFETY: `system` is the engine's shader system, whose slot has this signature.
    let bind: BindTextureFn = unsafe { method(system, SYSTEM_BIND_TEXTURE) };
    // SAFETY: as above.
    unsafe {
        bind(system, sampler, texture, frame);
    }
}

/// Loads the texture held by `params[index]` through the engine's `IShaderInit`, when the
/// variable exists and is defined; this is what stock shaders do in `OnInitShaderInstance`.
///
/// # Safety
///
/// `params` must be the material's parameter array with `index` in range, and `shader_init` and
/// `texture_group` the values the engine passed to `InitShaderInstance`.
pub(crate) unsafe fn load_texture(
    params: *const *const c_void,
    index: usize,
    shader_init: *const c_void,
    texture_group: *const c_char,
    flags: c_int,
) {
    if params.is_null() || shader_init.is_null() {
        return;
    }
    // SAFETY: `index` is in range (caller).
    let var = unsafe { params.add(index).read() };
    if var.is_null() {
        return;
    }
    // SAFETY: slot 17 of an `IMaterialVar` is `IsDefined` (evidence on the constant).
    let is_defined: unsafe extern "C" fn(*const c_void) -> bool =
        unsafe { method(var, VAR_IS_DEFINED) };
    // SAFETY: `var` is a live material variable.
    if !unsafe { is_defined(var) } {
        return;
    }
    // SAFETY: slot 0 of `IShaderInit` is `LoadTexture` (evidence on the constant).
    let load: unsafe extern "C" fn(*const c_void, *const c_void, *const c_char, c_int) =
        unsafe { method(shader_init, INIT_LOAD_TEXTURE) };
    // SAFETY: `shader_init` is the engine's object, called with the engine's own arguments.
    unsafe {
        load(shader_init, var, texture_group, flags);
    }
}
