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
/// `IShaderShadow::EnableSRGBWrite(bool)`. Evidence: in `CShaderShadowDX8` slot 27 takes one bool,
/// asks the hardware configuration (virtual call at `+0x170`) and sets bit 2 of the byte at
/// `+0x269`; it sits between the two slots below in the order of the public interface (names
/// inferred from that).
const SHADOW_ENABLE_SRGB_WRITE: usize = 27;
/// `IShaderShadow::EnableSRGBRead(sampler, bool)`. Evidence: slot 28 takes a sampler index and a
/// bool, asks the same hardware query and edits a flag byte at `+0x250 + sampler`.
const SHADOW_ENABLE_SRGB_READ: usize = 28;
/// `IShaderShadow` reset-to-defaults (no arguments). Evidence: the game's base `DrawElements`
/// reaches a routine (RVA 0x7670 in `game_shader_generic_garrysmod.dll`) that calls slot 0 before
/// applying material-flag state, and in `CShaderShadowDX8` slot 0 sets every state to its default
/// (depth test and writes on, blending off, ...). Without it a snapshot inherits whatever the
/// previous snapshot left behind. Name inferred.
const SHADOW_RESET: usize = 0;
/// `IShaderDynamicAPI::SetPixelShaderConstant(register, values, count, force)`. Evidence: the
/// stock `g_bloom` draw function calls slot 31 with a register index, a pointer to floats, 1 and
/// a zero byte (name inferred from that).
const API_SET_PIXEL_SHADER_CONSTANT: usize = 31;
/// `IShaderDynamicAPI::SetVertexShaderConstant(register, values, count, force)`: as slot 31 but
/// for vertex shader registers. Evidence: the stock flashlight code calls slot 30 with a register
/// index, a pointer and a count, and the ambient cube commit routine uploads registers 21 to 26
/// through it.
const API_SET_VERTEX_SHADER_CONSTANT: usize = 30;
/// `IShaderDynamicAPI::InFlashlightMode()`. Evidence: the stock shaders' modulation flags routine
/// (RVA 0x6daa0) sets the flashlight bit from this call's result when it is not snapshotting;
/// slot 50 forwards to the material system's own getter. Name inferred from that use.
const API_IN_FLASHLIGHT_MODE: usize = 50;
/// `IShaderDynamicAPI::GetFlashlightStateEx(VMatrix &worldToTexture, ITexture **depthTexture)`,
/// returning a pointer to the flashlight state. Evidence: the stock routine at RVA 0x26a98 calls
/// slot 77 with a matrix out parameter and a pointer out parameter, and copies 0x98 bytes from
/// the returned pointer. Name inferred.
const API_GET_FLASHLIGHT_STATE: usize = 77;
/// `IShaderDynamicAPI::SetVertexShaderIndex(i)`. Inferred: the only dynamic-state call that
/// every stock shader makes (slot 40); shaders with a second index also call slot 41.
const API_SET_VERTEX_SHADER_INDEX: usize = 40;
/// Dynamic API call that commits the ambient cube: if bit 0 of the state word at `+0x2d3c` is
/// set, it uploads six vec4s from the engine's ambient-cube state (`+0x1288`) to vertex shader
/// registers 21 to 26 (`cAmbientCubeX`/`Y`/`Z` in the lit shaders' constant tables) and clears
/// the bit. Evidence: `shaderapidx9.dll` RVA 0x20880, which sits in the dynamic API's table at
/// slot 46 (a vertex constant upload through slot 30 with register 21 and count 6). Name
/// inferred. (Slot 45, next to it, is something else: it uploads fog parameters.)
const API_COMMIT_AMBIENT_CUBE: usize = 46;
/// Dynamic API getter that fills a small struct; the stock lit draw function passes a pointer to
/// eight zeroed bytes (a dword and three bytes) and turns the result into the vertex shader
/// index, so it is taken to be the current light state (RVA 0x6387b, slot 79). Name inferred.
const API_GET_LIGHT_STATE: usize = 79;
/// Two dynamic API getters called without arguments, returning ints, just before the stock lit
/// draw function builds its vertex shader index (RVA 0x63887 slot 4, RVA 0x63894 slot 34).
/// Their meaning is not established; they are only read for diagnostics.
const API_INT_GETTERS: [usize; 2] = [4, 34];
/// The current number of bone weights (`GetCurrentNumBones`): slot 34 returns the field at
/// `+0x1480` of the engine's state, which RVA 0x1f020 (a setter) stores, RVA 0x1f8d0 tests
/// against zero before it uploads the bone matrices to `cModel`, and the stock lit draw
/// function reads (RVA 0x63894) while building its vertex shader index. Name inferred.
const API_GET_NUM_BONES: usize = 34;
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

/// The `MaterialSystemHardwareConfig012` interface the engine hands to `Connect`.
static HARDWARE_CONFIG: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

/// `IMaterialSystemHardwareConfig` slot the stock flashlight colour code calls first: a `bool`
/// that selects the base scale (0.25 when true, 2.0 when false). Evidence: `stdshader_dx9.dll`
/// RVA 0x556d5 calls `[vtable + 0x228]` and tests `al`; the implementation in `shaderapidx9.dll`
/// (`CHardwareConfig` RTTI, slot 69, RVA 0x4990) returns the byte at `this + 0x8a8`. What the
/// byte means is not known, so the slot is named for its use only.
const HARDWARE_FLASHLIGHT_BASE_SCALE_QUERY: usize = 69;
/// `IMaterialSystemHardwareConfig` slot the stock flashlight colour code calls second: a `bool`
/// that multiplies the scale by 2.5 when true. Evidence: `stdshader_dx9.dll` RVA 0x556f1 calls
/// `[vtable + 0x1f8]` and multiplies by 2.5 when `al` is set; `shaderapidx9.dll` slot 63
/// (RVA 0x5790) returns true only when a console variable read through a global reads 0 and a
/// signed byte at `this + 0x5c0` is negative. Named for its use only.
const HARDWARE_FLASHLIGHT_BOOST_QUERY: usize = 63;
/// The stock flashlight colour scale when the base query is true, and the other two numbers of
/// the stock code (`stdshader_dx9.dll` constants at RVA 0x956f0, 0x95700 and 0x95704).
const FLASHLIGHT_SCALE_BASE: f32 = 0.25;
const FLASHLIGHT_SCALE_FALLBACK: f32 = 2.0;
const FLASHLIGHT_SCALE_BOOST: f32 = 2.5;

/// Remembers the engine's `IMaterialSystemHardwareConfig`.
pub(crate) fn set_hardware_config(config: *mut c_void) {
    HARDWARE_CONFIG.store(config, Ordering::Release);
}

/// The scale the stock shaders apply to the flashlight colour before they upload it as
/// `cFlashlightColor`, or `None` when the engine gave no hardware configuration.
///
/// This is the stock formula: 0.25, or 2.0 when the base query is false, times 2.5 when the
/// boost query is true. The stock pixel shaders also multiply their result by the tone mapping
/// scale in register c30, which our pixel shaders do themselves.
pub(crate) fn stock_flashlight_color_scale() -> Option<f32> {
    type QueryFn = unsafe extern "C" fn(*const c_void) -> bool;
    let config = HARDWARE_CONFIG.load(Ordering::Acquire);
    if config.is_null() {
        return None;
    }
    // SAFETY: the engine's hardware configuration; both slots are `bool f(this)` (see the
    // constants' evidence).
    let (base, boost) = unsafe {
        let base: QueryFn = method(config, HARDWARE_FLASHLIGHT_BASE_SCALE_QUERY);
        let boost: QueryFn = method(config, HARDWARE_FLASHLIGHT_BOOST_QUERY);
        (base(config), boost(config))
    };
    let scale = if base {
        FLASHLIGHT_SCALE_BASE
    } else {
        FLASHLIGHT_SCALE_FALLBACK
    };
    Some(if boost {
        scale * FLASHLIGHT_SCALE_BOOST
    } else {
        scale
    })
}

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

/// Turns sRGB conversion of the colour output and of one sampler's reads on or off, as the stock
/// lit shaders do (their pixel shaders have no gamma step of their own).
///
/// # Safety
///
/// `shadow` must be the engine's `IShaderShadow`, in the snapshot pass.
pub(crate) unsafe fn enable_srgb(shadow: *const c_void, sampler: c_int, enable: bool) {
    // SAFETY: the slots have these signatures (see the constants' evidence).
    let write: unsafe extern "C" fn(*const c_void, bool) =
        unsafe { method(shadow, SHADOW_ENABLE_SRGB_WRITE) };
    // SAFETY: as above.
    let read: unsafe extern "C" fn(*const c_void, c_int, bool) =
        unsafe { method(shadow, SHADOW_ENABLE_SRGB_READ) };
    // SAFETY: forwarded contract.
    unsafe {
        read(shadow, sampler, enable);
        write(shadow, enable);
    }
}

/// Resets the snapshot state to the engine's defaults, as the stock shaders' base class does
/// before it applies any material-flag state.
///
/// # Safety
///
/// `shadow` must be the engine's `IShaderShadow`, at the start of the snapshot pass.
pub(crate) unsafe fn reset_state(shadow: *const c_void) {
    // SAFETY: the slot takes no arguments (see the constant's evidence).
    let function: unsafe extern "C" fn(*const c_void) = unsafe { method(shadow, SHADOW_RESET) };
    // SAFETY: forwarded contract.
    unsafe {
        function(shadow);
    }
}

/// Makes the calls [`crate::flag_state::calls_for`] chose for the material's `$flags`.
///
/// # Safety
///
/// `shadow` must be the engine's `IShaderShadow`, in the snapshot pass, after [`reset_state`].
pub(crate) unsafe fn apply_flag_state(shadow: *const c_void, flags: c_int) {
    // SAFETY: forwarded contract.
    unsafe {
        apply_calls(shadow, &crate::flag_state::calls_for(flags));
    }
}

/// Makes the blending calls [`crate::flag_state::blend_calls_for`] chose for the `$flags`.
///
/// # Safety
///
/// As [`apply_flag_state`].
pub(crate) unsafe fn apply_blend_state(shadow: *const c_void, flags: c_int) {
    // SAFETY: forwarded contract.
    unsafe {
        apply_calls(shadow, &crate::flag_state::blend_calls_for(flags));
    }
}

/// Makes the calls [`crate::flag_state::flashlight_calls`] chose for the flashlight pass.
///
/// # Safety
///
/// As [`apply_flag_state`].
pub(crate) unsafe fn apply_flashlight_state(shadow: *const c_void) {
    // SAFETY: forwarded contract.
    unsafe {
        apply_calls(shadow, &crate::flag_state::flashlight_calls());
    }
}

/// Makes the alpha test calls [`crate::flag_state::alpha_test_calls_for`] chose.
///
/// # Safety
///
/// As [`apply_flag_state`].
pub(crate) unsafe fn apply_alpha_test_state(shadow: *const c_void, flags: c_int, reference: f32) {
    // SAFETY: forwarded contract.
    unsafe {
        apply_calls(
            shadow,
            &crate::flag_state::alpha_test_calls_for(flags, reference),
        );
    }
}

/// Makes the given `IShaderShadow` calls in order.
///
/// # Safety
///
/// `shadow` must be the engine's `IShaderShadow`, in the snapshot pass, and the calls must come
/// from [`crate::flag_state`], whose slots and argument types are evidenced there.
unsafe fn apply_calls(shadow: *const c_void, calls: &[crate::flag_state::StateCall]) {
    use crate::flag_state::StateCall;
    for &call in calls {
        match call {
            StateCall::Bool(slot, value) => {
                // SAFETY: the stock routine calls this slot with one boolean.
                let function: unsafe extern "C" fn(*const c_void, bool) =
                    unsafe { method(shadow, slot) };
                // SAFETY: forwarded contract.
                unsafe {
                    function(shadow, value);
                }
            }
            StateCall::Int(slot, value) => {
                // SAFETY: the stock routine calls this slot with one integer.
                let function: unsafe extern "C" fn(*const c_void, c_int) =
                    unsafe { method(shadow, slot) };
                // SAFETY: forwarded contract.
                unsafe {
                    function(shadow, value);
                }
            }
            StateCall::IntFloat(slot, first, second) => {
                // SAFETY: the stock helper calls slot 18 with an integer and a float (the float
                // is the third argument, in `xmm2`).
                let function: unsafe extern "C" fn(*const c_void, c_int, f32) =
                    unsafe { method(shadow, slot) };
                // SAFETY: forwarded contract.
                unsafe {
                    function(shadow, first, second);
                }
            }
            StateCall::IntPair(slot, first, second) => {
                // SAFETY: the stock routine calls this slot with two integers.
                let function: unsafe extern "C" fn(*const c_void, c_int, c_int) =
                    unsafe { method(shadow, slot) };
                // SAFETY: forwarded contract.
                unsafe {
                    function(shadow, first, second);
                }
            }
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

/// `IShaderDynamicAPI::SetVertexShaderConstant` for `count` four-float registers.
///
/// # Safety
///
/// `api` must be the engine's `IShaderDynamicAPI`, in the dynamic pass, and `values` must hold
/// `4 * count` floats.
pub(crate) unsafe fn set_vertex_shader_constants(
    api: *const c_void,
    register: c_int,
    values: &[f32],
    count: c_int,
) {
    debug_assert!(values.len() >= usize::try_from(count).unwrap_or(0) * 4);
    // SAFETY: the slot has this signature (see the constant's evidence).
    let function: unsafe extern "C" fn(*const c_void, c_int, *const f32, c_int, bool) =
        unsafe { method(api, API_SET_VERTEX_SHADER_CONSTANT) };
    // SAFETY: `values` holds `count` registers (caller); the engine copies them.
    unsafe {
        function(api, register, values.as_ptr(), count, false);
    }
}

/// Whether the engine is drawing the flashlight pass (`IShaderDynamicAPI::InFlashlightMode`).
///
/// # Safety
///
/// `api` must be the engine's `IShaderDynamicAPI`.
pub(crate) unsafe fn in_flashlight_mode(api: *const c_void) -> bool {
    // SAFETY: the slot has this signature (see the constant's evidence).
    let function: unsafe extern "C" fn(*const c_void) -> bool =
        unsafe { method(api, API_IN_FLASHLIGHT_MODE) };
    // SAFETY: forwarded contract.
    unsafe { function(api) }
}

/// The flashlight state and its world-to-texture matrix (16 floats, rows as vertex shader
/// registers), or `None` when the engine returns nothing sensible.
///
/// # Safety
///
/// `api` must be the engine's `IShaderDynamicAPI`, in the dynamic pass.
pub(crate) unsafe fn flashlight_state(
    api: *const c_void,
) -> Option<(crate::flashlight::Flashlight, [f32; 16])> {
    let mut matrix = [0.0_f32; 16];
    let mut depth_texture: *mut c_void = std::ptr::null_mut();
    // SAFETY: the slot has this signature (see the constant's evidence).
    let function: unsafe extern "C" fn(*const c_void, *mut f32, *mut *mut c_void) -> *const u8 =
        unsafe { method(api, API_GET_FLASHLIGHT_STATE) };
    // SAFETY: the out parameters are valid for the engine to write (a `VMatrix` is 16 floats).
    let state = unsafe { function(api, matrix.as_mut_ptr(), &raw mut depth_texture) };
    if state.is_null() {
        return None;
    }
    // SAFETY: the engine returns a reference to its `FlashlightState_t`, which is
    // `STATE_SIZE` bytes (the stock shaders copy that many).
    let bytes = unsafe { std::slice::from_raw_parts(state, crate::flashlight::STATE_SIZE) };
    let light = crate::flashlight::Flashlight::parse(bytes)?;
    matrix
        .iter()
        .all(|value| value.is_finite())
        .then_some((light, matrix))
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

/// The number of bones (weights) of the mesh being drawn: 0 for an ordinary draw, above 0 for a
/// skinned model, whose vertices carry blend weights and bone indices.
///
/// # Safety
///
/// `api` must be the engine's `IShaderDynamicAPI`, in the dynamic pass of a draw.
pub(crate) unsafe fn current_num_bones(api: *const c_void) -> c_int {
    type GetIntFn = unsafe extern "C" fn(*const c_void) -> c_int;
    // SAFETY: the slot takes nothing and returns an int (see the constant's evidence).
    let getter: GetIntFn = unsafe { method(api, API_GET_NUM_BONES) };
    // SAFETY: forwarded contract.
    unsafe { getter(api) }
}

/// Commits the engine's ambient cube to vertex shader registers 21 to 26 if it changed since the
/// last commit.
///
/// # Safety
///
/// `api` must be the engine's `IShaderDynamicAPI`.
pub(crate) unsafe fn commit_ambient_cube(api: *const c_void) {
    // SAFETY: the slot takes no arguments (see the constant's evidence).
    let function: SystemVoidFn = unsafe { method(api, API_COMMIT_AMBIENT_CUBE) };
    // SAFETY: forwarded contract.
    unsafe {
        function(api);
    }
}

/// What the engine reports about lighting for the draw in progress, for diagnostics: the first
/// eight bytes of the light-state getter's struct and the two int getters' results.
///
/// # Safety
///
/// `api` must be the engine's `IShaderDynamicAPI`, in the dynamic pass of a draw.
pub(crate) unsafe fn probe_light_state(api: *const c_void) -> ([u8; 8], [c_int; 2]) {
    type GetStateFn = unsafe extern "C" fn(*const c_void, *mut u8);
    type GetIntFn = unsafe extern "C" fn(*const c_void) -> c_int;
    // The stock code zeroes eight bytes; give the engine more room in case it writes further.
    let mut state = [0_u8; 32];
    // SAFETY: the slot takes a pointer to a writable struct (see the constant's evidence).
    let getter: GetStateFn = unsafe { method(api, API_GET_LIGHT_STATE) };
    // SAFETY: forwarded contract; the buffer is larger than the struct the stock code passes.
    unsafe {
        getter(api, state.as_mut_ptr());
    }
    let ints = API_INT_GETTERS.map(|slot| {
        // SAFETY: the slot takes nothing and returns an int (see the constant's evidence).
        let getter: GetIntFn = unsafe { method(api, slot) };
        // SAFETY: forwarded contract.
        unsafe { getter(api) }
    });
    let mut head = [0_u8; 8];
    head.copy_from_slice(&state[..8]);
    (head, ints)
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

/// `IShaderSystem::DrawSnapshot(draw)`: issues the draw call for the current mesh, or with
/// `draw` false only finishes the pass without drawing (what the stock shaders do for a
/// material that has nothing to draw in this pass).
///
/// # Safety
///
/// Must be called from `DrawElements` in the dynamic pass.
pub(crate) unsafe fn draw_snapshot(draw: bool) {
    let system = SHADER_SYSTEM.load(Ordering::Acquire);
    if system.is_null() {
        return;
    }
    // SAFETY: `system` is the engine's shader system, whose slot has this signature.
    let function: DrawSnapshotFn = unsafe { method(system, SYSTEM_DRAW_SNAPSHOT) };
    // SAFETY: as above.
    unsafe {
        function(system, draw);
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
    // SAFETY: forwarded contract; `texture` is what the variable holds.
    unsafe {
        bind_texture_object(sampler, texture, frame);
    }
}

/// Binds an `ITexture` the engine handed us (the flashlight's spotlight texture) to `sampler`.
///
/// # Safety
///
/// `texture` must be a live `ITexture *` (or null), in the dynamic pass.
pub(crate) unsafe fn bind_texture_object(sampler: c_int, texture: *const c_void, frame: c_int) {
    let system = SHADER_SYSTEM.load(Ordering::Acquire);
    if system.is_null() {
        return;
    }
    // SAFETY: `system` is the engine's shader system, whose slot has this signature.
    let bind: BindTextureFn = unsafe { method(system, SYSTEM_BIND_TEXTURE) };
    // SAFETY: as above.
    unsafe {
        bind(system, sampler, texture, frame);
    }
}

/// `IMaterialVar::IsDefined()`.
///
/// # Safety
///
/// `var` must be a live `IMaterialVar`.
pub(crate) unsafe fn var_is_defined(var: *const c_void) -> bool {
    // SAFETY: slot 17 of an `IMaterialVar` is `IsDefined` (evidence on the constant).
    let is_defined: unsafe extern "C" fn(*const c_void) -> bool =
        unsafe { method(var, VAR_IS_DEFINED) };
    // SAFETY: forwarded contract.
    unsafe { is_defined(var) }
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
    // SAFETY: `var` is a live material variable.
    if !unsafe { var_is_defined(var) } {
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
