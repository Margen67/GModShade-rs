// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! `GModShade_Test`: the smallest possible native material shader. It only proves that the
//! engine registers and accepts a shader implemented in this DLL; it draws nothing yet.
//!
//! The vtable order and the base parameter table were read out of the game's own shader DLL
//! (see `docs/reverse-engineering/shader-registration.md`); slots 10, 15 and 16 are named by
//! inference.

use std::ffi::{CStr, c_char, c_int, c_void};

const NAME: &CStr = c"GModShade_Test";

/// `ShaderParamInfo` of one of the 13 parameters every shader has.
struct Param {
    name: &'static CStr,
    help: &'static CStr,
    kind: c_int,
    default: Option<&'static CStr>,
    flags: c_int,
}

const fn param(
    name: &'static CStr,
    help: &'static CStr,
    kind: c_int,
    default: Option<&'static CStr>,
    flags: c_int,
) -> Param {
    Param {
        name,
        help,
        kind,
        default,
        flags,
    }
}

/// Copied from the table `CBaseShader` uses (40-byte entries: name, help, type, default,
/// flags). Types: 0 texture, 1 integer, 2 color, 7 float, 10 matrix.
static BASE_PARAMS: [Param; 15] = [
    param(c"$flags", c"flags", 1, None, 1),
    param(c"$flags_defined", c"flags_defined", 1, None, 1),
    param(c"$flags2", c"flags2", 1, None, 1),
    param(c"$flags_defined2", c"flags2_defined", 1, None, 1),
    param(c"$color", c"color", 2, Some(c"[1 1 1]"), 0),
    param(c"$alpha", c"alpha", 7, None, 0),
    param(
        c"$basetexture",
        c"Base Texture with lighting built in",
        0,
        Some(c"shadertest/BaseTexture"),
        0,
    ),
    param(c"$frame", c"Animation Frame", 1, None, 0),
    param(
        c"$basetexturetransform",
        c"Base Texture Texcoord Transform",
        10,
        Some(c"center .5 .5 scale 1 1 rotate 0 translate 0 0"),
        0,
    ),
    param(
        c"$flashlighttexture",
        c"flashlight spotlight shape texture",
        0,
        Some(c"effects/flashlight001"),
        1,
    ),
    param(
        c"$flashlighttextureframe",
        c"Animation Frame for $flashlight",
        1,
        None,
        1,
    ),
    param(c"$color2", c"color2", 2, Some(c"[1 1 1]"), 0),
    param(
        c"$srgbtint",
        c"tint value to be applied when running on new-style srgb parts",
        2,
        Some(c"[1 1 1]"),
        0,
    ),
    param(
        c"$gmodshade_lit",
        c"1 to light the surface with the engine's ambient cube",
        1,
        Some(c"0"),
        0,
    ),
    // Name, type (7 float) and default as the stock shaders' own table has them.
    param(
        c"$alphatestreference",
        c"Alpha reference value",
        7,
        Some(c"0.0"),
        0,
    ),
];

/// Index of `$alphatestreference` in the parameter array.
const ALPHA_TEST_REFERENCE_PARAM: usize = 14;

/// The material's `$alphatestreference`, 0 when unset.
///
/// # Safety
///
/// `params` must be the engine's parameter array for this material.
unsafe fn alpha_test_reference(params: Vars) -> f32 {
    // SAFETY: the array has `BASE_PARAMS.len()` elements, including this one.
    let var = unsafe { params.add(ALPHA_TEST_REFERENCE_PARAM).read() };
    // SAFETY: a non-null element points at a live `IMaterialVar`; a float variable keeps its
    // value in the first element of the vector (as `$alpha` does, confirmed in game).
    unsafe { var.as_ref() }.map_or(0.0, |var| var.vector[0])
}

/// Index of `$gmodshade_lit` in the parameter array.
const LIT_PARAM: usize = 13;
/// `VERTEX_NORMAL`: the vertex-format flag for a normal.
const VERTEX_NORMAL: c_int = 2;

/// `VERTEX_POSITION`: the first vertex-format flag; `g_premultiplied` requests exactly this.
const VERTEX_POSITION: c_int = 1;
/// Vertex-format flag `0x400`: tested in game, `0x401` is accepted for both brushes and props,
/// while `0x1` leaves props undrawn and `0x400` alone is "too narrow" (needs position). The
/// flag's name is not established.
const VERTEX_MODEL_FLAG: c_int = 0x400;
/// The default vertex format of the test shader.
const DEFAULT_VERTEX_FORMAT: c_int = VERTEX_POSITION | VERTEX_MODEL_FLAG;
/// Index of `$basetexture` in the parameter array (see `BASE_PARAMS`).
const BASE_TEXTURE_PARAM: usize = 6;

/// `MATERIAL_VAR_TRANSLUCENT`, bit 21 of `$flags`.
const FLAG_TRANSLUCENT: c_int = 1 << 21;

/// The start of an `IMaterialVar`: its vtable pointer, one more word, then the integer value
/// (offset 0x10, as read by the game's own `IsTranslucent`).
#[repr(C)]
struct MaterialVar {
    _vtable: usize,
    _unknown: usize,
    int_value: c_int,
    /// The vector value, from offset 0x14. A scalar float variable keeps its value in the first
    /// element (the game's own `g_bloom` reads its float parameters with `movss [var + 0x14]`);
    /// that a colour variable keeps x, y, z in the first three is assumed from the same field.
    vector: [f32; 4],
}

/// The engine's `IMaterialVar **` parameter array.
type Vars = *const *const MaterialVar;

#[repr(C)]
struct Vtable {
    get_name: extern "C" fn(*const Shader) -> *const c_char,
    get_fallback_shader: extern "C" fn(*const Shader, Vars) -> *const c_char,
    get_num_params: extern "C" fn(*const Shader) -> c_int,
    init_shader_params: extern "C" fn(*const Shader, Vars, *const c_char),
    init_shader_instance:
        extern "C" fn(*const Shader, Vars, *const c_void, *const c_char, *const c_char),
    draw_elements: extern "C" fn(
        *const Shader,
        Vars,
        c_int,
        *const c_void,
        *const c_void,
        c_int,
        *mut *mut c_void,
    ),
    get_param_name: extern "C" fn(*const Shader, c_int) -> *const c_char,
    get_param_help: extern "C" fn(*const Shader, c_int) -> *const c_char,
    get_param_type: extern "C" fn(*const Shader, c_int) -> c_int,
    get_param_default: extern "C" fn(*const Shader, c_int) -> *const c_char,
    compute_modulation_flags: extern "C" fn(*const Shader, Vars, *const c_void) -> c_int,
    needs_power_of_two_frame_buffer_texture: extern "C" fn(*const Shader, Vars, bool) -> bool,
    needs_full_frame_buffer_texture: extern "C" fn(*const Shader, Vars, bool) -> bool,
    is_translucent: extern "C" fn(*const Shader, Vars) -> bool,
    get_param_flags: extern "C" fn(*const Shader, c_int) -> c_int,
    get_flags: extern "C" fn(*const Shader) -> c_int,
    get_software_vertex_shader: extern "C" fn(*const Shader) -> usize,
    // The three protected virtuals of the engine's shader base class; never called from
    // outside the shader, present so the table has the same length.
    on_init_shader_params: extern "C" fn(*const Shader),
    on_init_shader_instance: extern "C" fn(*const Shader),
    on_draw_elements: extern "C" fn(*const Shader),
}

/// An `IShader`: a vtable pointer followed by the software vertex shader field (`[this+8]`).
#[repr(C)]
pub(crate) struct Shader {
    vtable: &'static Vtable,
    software_vertex_shader: usize,
}

static VTABLE: Vtable = Vtable {
    get_name,
    get_fallback_shader,
    get_num_params,
    init_shader_params,
    init_shader_instance,
    draw_elements,
    get_param_name,
    get_param_help,
    get_param_type,
    get_param_default,
    compute_modulation_flags,
    needs_power_of_two_frame_buffer_texture: needs_no_frame_buffer_texture,
    needs_full_frame_buffer_texture: needs_no_frame_buffer_texture,
    is_translucent,
    get_param_flags,
    get_flags,
    get_software_vertex_shader,
    on_init_shader_params: unused,
    on_init_shader_instance: unused,
    on_draw_elements: unused,
};

static SHADER: Shader = Shader {
    vtable: &VTABLE,
    software_vertex_shader: 0,
};

/// Number of shaders this DLL registers.
pub(crate) const fn count() -> c_int {
    1
}

/// The shader at `index`, or null.
pub(crate) fn get(index: c_int) -> *const Shader {
    if index == 0 {
        &raw const SHADER
    } else {
        std::ptr::null()
    }
}

fn param_at(index: c_int) -> Option<&'static Param> {
    usize::try_from(index).ok().and_then(|i| BASE_PARAMS.get(i))
}

extern "C" fn get_name(_: *const Shader) -> *const c_char {
    NAME.as_ptr()
}

extern "C" fn get_fallback_shader(_: *const Shader, _: Vars) -> *const c_char {
    std::ptr::null()
}

extern "C" fn get_num_params(_: *const Shader) -> c_int {
    BASE_PARAMS.len() as c_int
}

/// The pixel shader register the lit shader reads its light scale from.
const LIGHT_SCALE_REGISTER: c_int = 1;

/// Index of `$flags2` in the base parameters.
const FLAGS2_PARAM: usize = 2;

/// The bit of `$flags2` that makes the engine treat a material as vertex lit. The engine's own
/// `IsVertexLit` is `(flags2 >> 1) & 1` on this variable, and its shader API only uploads the
/// light constants (`c27` and up) for such materials, as read from the game's DLLs.
const FLAGS2_VERTEX_LIT: c_int = 1 << 1;
/// The flashlight pass's shaders (generated by `crate::shader_files`).
const FLASHLIGHT_VERTEX: &CStr = c"gmodshade_flash_vs20";
const FLASHLIGHT_PIXEL: &CStr = c"gmodshade_flash_ps20";
const FLASHLIGHT_VERTEX_30: &CStr = c"gmodshade_flash_vs30";
const FLASHLIGHT_PIXEL_30: &CStr = c"gmodshade_flash_ps30";

/// Marks a lit material as vertex lit, as the stock lit shaders do in their own
/// `OnInitShaderParams`, so that the engine uploads the local lights for its draws. The debugging
/// console variable `gmodshaders_skip_vertex_lit` turns this off.
extern "C" fn init_shader_params(_: *const Shader, params: Vars, _: *const c_char) {
    if params.is_null() || crate::runtime_settings::current().skip_vertex_lit {
        return;
    }
    // SAFETY: the engine passes the material's parameter array, which has `BASE_PARAMS.len()`
    // elements, including `$flags2` and `$gmodshade_lit`.
    unsafe {
        if lit_level(params) == 0 {
            return;
        }
        let flags2 = params.add(FLAGS2_PARAM).read().cast_mut();
        // A non-null element points at a live `IMaterialVar`; its integer value is the field the
        // engine reads for `IsVertexLit`.
        if let Some(var) = flags2.as_mut() {
            var.int_value |= FLAGS2_VERTEX_LIT;
            crate::log::info("marked a lit material as vertex lit ($flags2 bit 1)");
        }
    }
}

/// Loads `$basetexture`, as the stock `g_premultiplied` does in its own `OnInitShaderInstance`.
extern "C" fn init_shader_instance(
    _: *const Shader,
    params: Vars,
    shader_init: *const c_void,
    _: *const c_char,
    texture_group: *const c_char,
) {
    // SAFETY: the engine passes the material's parameter array and its `IShaderInit`, and
    // `$basetexture` is index 6 of the base parameters.
    unsafe {
        crate::api::load_texture(
            params.cast(),
            BASE_TEXTURE_PARAM,
            shader_init,
            texture_group,
            0,
        );
    }
    crate::log::info("InitShaderInstance ran for a GModShade_Test material");
}

/// The vertex format flags the snapshot declares: `DEFAULT_VERTEX_FORMAT` unless the console
/// variable `gmodshaders_vertex_format` (hexadecimal, optional `0x`) overrides it, which lets the
/// formats the engine accepts for models be tried without rebuilding.
fn vertex_format_flags(lit: bool, settings: &crate::settings::Settings) -> c_int {
    let default = if lit {
        DEFAULT_VERTEX_FORMAT | VERTEX_NORMAL
    } else {
        DEFAULT_VERTEX_FORMAT
    };
    settings.vertex_format.unwrap_or(default)
}

/// The material's `$gmodshade_lit` value: 0 off, 1 the full lit shader, 2 to 9 the debugging
/// ladder of truncated vertex shaders (stages 1 to 8) and 10 the transposed-matrix diagnostic.
///
/// # Safety
///
/// `params` must be the engine's parameter array for this material.
unsafe fn lit_level(params: Vars) -> c_int {
    // SAFETY: the array has `BASE_PARAMS.len()` elements, including `LIT_PARAM`.
    let var = unsafe { params.add(LIT_PARAM).read() };
    // SAFETY: a non-null element points at a live `IMaterialVar`.
    unsafe { var.as_ref() }.map_or(0, |var| var.int_value)
}

/// Vertex shader names for the debugging ladder, indexed by stage minus one.
const LIT_STAGE_SHADERS: [&CStr; 21] = [
    c"gmodshade_lit1_vs20",
    c"gmodshade_lit2_vs20",
    c"gmodshade_lit3_vs20",
    c"gmodshade_lit4_vs20",
    c"gmodshade_lit5_vs20",
    c"gmodshade_lit6_vs20",
    c"gmodshade_lit7_vs20",
    c"gmodshade_lit8_vs20",
    c"gmodshade_lit9_vs20",
    c"gmodshade_lit10_vs20",
    c"gmodshade_lit11_vs20",
    c"gmodshade_lit12_vs20",
    c"gmodshade_lit13_vs20",
    c"gmodshade_lit14_vs20",
    c"gmodshade_lit15_vs20",
    c"gmodshade_lit16_vs20",
    c"gmodshade_lit17_vs20",
    c"gmodshade_lit18_vs20",
    c"gmodshade_lit19_vs20",
    c"gmodshade_lit20_vs20",
    c"gmodshade_lit21_vs20",
];

/// Index of `$color` in the base parameters.
const COLOR_PARAM: usize = 4;
/// Index of `$alpha` in the base parameters.
const ALPHA_PARAM: usize = 5;
/// Index of `$color2` in the base parameters.
const COLOR2_PARAM: usize = 11;

/// `$color` times `$color2`, and `$alpha`, as the pixel shader's `c0`: white and opaque when a
/// variable is missing or not defined by the material.
///
/// In game the engine writes the entity's render colour and alpha into `$color` and `$alpha`
/// when it draws a model (a VMT value there is replaced), so those carry `SetColor`/alpha;
/// `$color2` keeps the tint written in the VMT.
///
/// # Safety
///
/// `params` must be the engine's parameter array for this material.
unsafe fn color_and_alpha(params: Vars) -> [f32; 4] {
    let fetch = |index: usize| -> Option<[f32; 4]> {
        // SAFETY: both indices are in the base parameters, which every array contains.
        let var = unsafe { params.add(index).read() };
        // SAFETY: a non-null element points at a live `IMaterialVar`.
        let defined = !var.is_null() && unsafe { crate::api::var_is_defined(var.cast()) };
        // SAFETY: as above; the layout is declared on `MaterialVar`.
        defined.then(|| unsafe { (*var).vector })
    };
    let [red, green, blue, _] = fetch(COLOR_PARAM).unwrap_or([1.0; 4]);
    let [red2, green2, blue2, _] = fetch(COLOR2_PARAM).unwrap_or([1.0; 4]);
    let alpha = fetch(ALPHA_PARAM).map_or(1.0, |value| value[0]);
    [red * red2, green * green2, blue * blue2, alpha]
}

/// Logs the raw contents of `$flags`, `$color` and `$alpha` the first time each of up to eight
/// materials is drawn, to check the variable layout against what the engine really stores.
///
/// # Safety
///
/// `params` must be the engine's parameter array for this material.
unsafe fn log_material_vars(params: Vars) {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    static SEEN: Mutex<Vec<usize>> = Mutex::new(Vec::new());
    if COUNT.load(Relaxed) >= 8 {
        return;
    }
    let Ok(mut seen) = SEEN.try_lock() else {
        return;
    };
    if seen.contains(&(params as usize)) {
        return;
    }
    seen.push(params as usize);
    COUNT.store(seen.len(), Relaxed);
    let describe = |name: &str, index: usize| {
        // SAFETY: the base parameters are in every array.
        let var = unsafe { params.add(index).read() };
        if var.is_null() {
            return format!("{name} null");
        }
        // SAFETY: a non-null element is a live `IMaterialVar`.
        let defined = unsafe { crate::api::var_is_defined(var.cast()) };
        // SAFETY: the first 0x24 bytes of a material variable are readable (the engine's own
        // shaders read at least up to +0x18); this is diagnostic output only.
        let words: [u32; 5] = unsafe { var.cast::<u32>().add(4).cast::<[u32; 5]>().read() };
        let floats = words.map(f32::from_bits);
        format!("{name} defined={defined} words(+0x10..)={words:x?} as floats={floats:?}")
    };
    // SAFETY: as above.
    let flags = unsafe { material_flags(params) };
    crate::log::info(&format!(
        "material vars: flags {flags:#x}; {}; {}; {}",
        describe("$color", COLOR_PARAM),
        describe("$color2", COLOR2_PARAM),
        describe("$alpha", ALPHA_PARAM)
    ));
}

/// The vertex shader for a material level. `gmodshaders_lit_vs_test` swaps a lit material's for
/// the test shader, to find which stage the engine rejects.
fn vertex_shader_name(level: c_int, settings: &crate::settings::Settings) -> &'static CStr {
    if level == 23 {
        c"gmodshade_count_vs30"
    } else if level == 0 && settings.shader_model == 30 {
        c"gmodshade_test_vs30"
    } else if level == 20 && settings.shader_model == 30 {
        c"gmodshade_lit_vs30"
    } else if level == 0 || settings.lit_vs_test {
        c"gmodshade_test_vs20"
    } else if level >= 2 {
        let chosen = usize::try_from(level - 2)
            .ok()
            .and_then(|stage| LIT_STAGE_SHADERS.get(stage))
            .copied();
        chosen.unwrap_or_else(|| {
            crate::log::info(&format!(
                "WARNING: $gmodshade_lit {level} is out of range, using the full shader"
            ));
            c"gmodshade_lit_vs20"
        })
    } else {
        c"gmodshade_lit_vs20"
    }
}

/// The pixel shader for a material level (`gmodshaders_lit_ps_test` swaps in the test shader).
fn pixel_shader_name(level: c_int, settings: &crate::settings::Settings) -> &'static CStr {
    if level == 23 {
        c"gmodshade_count_ps30"
    } else if level == 0 && settings.shader_model == 30 {
        c"gmodshade_test_ps30"
    } else if level == 20 && settings.shader_model == 30 {
        c"gmodshade_lit_scaled_ps30"
    } else if level != 0 && !settings.lit_ps_test {
        // Levels 20 to 22 write the lighting to texture coordinate 1, which only their own pixel
        // shaders read.
        match level {
            20 | 22 => c"gmodshade_lit_scaled_ps20",
            21 => c"gmodshade_lit_scaleshow_ps20",
            _ => c"gmodshade_lit_ps20",
        }
    } else {
        c"gmodshade_test_ps20"
    }
}

/// `SHADER_USING_FLASHLIGHT`, the modulation flag the engine uses to pick the snapshot of the
/// flashlight pass. Evidence: the stock shaders' modulation flags routine (RVA 0x6daa0) ors in 4
/// when the flashlight is in use (`$flags2` bit 10 while snapshotting, the dynamic API's
/// flashlight-mode query otherwise).
const MODULATION_FLASHLIGHT: c_int = 4;
/// `$flags2` bit 10, `MATERIAL_VAR2_USE_FLASHLIGHT` (read from the same routine).
const FLAGS2_USE_FLASHLIGHT: c_int = 1 << 10;

/// Logs each modulation flag value the first time it is seen in a pass, with `$flags2`.
fn log_new_modulation(modulation_flags: c_int, flags2: c_int, snapshot: bool) {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static SEEN_SNAPSHOT: AtomicU64 = AtomicU64::new(0);
    static SEEN_DYNAMIC: AtomicU64 = AtomicU64::new(0);
    let Some(bit) = u32::try_from(modulation_flags).ok().filter(|bit| *bit < 64) else {
        return;
    };
    let seen = if snapshot {
        &SEEN_SNAPSHOT
    } else {
        &SEEN_DYNAMIC
    };
    if seen.fetch_or(1 << bit, Relaxed) & (1 << bit) == 0 {
        crate::log::info(&format!(
            "{} pass with modulation flags {modulation_flags:#x} ($flags2 {flags2:#x})",
            if snapshot { "snapshot" } else { "dynamic" }
        ));
    }
}

/// Draws with this project's own compiled shaders (`addon/shaders/fxc/gmodshade_*.vcs`,
/// generated from `crate::shader_files`): the texture multiplied by a constant tint, opaque.
///
/// The snapshot pass (non-null `shadow`) declares the vertex format and shaders and takes the
/// snapshot; the dynamic pass (non-null `api`) binds `$basetexture` and issues the draw. The
/// flashlight pass (modulation flag 4) of a lit material adds the light onto the first pass.
extern "C" fn draw_elements(
    _: *const Shader,
    params: Vars,
    modulation_flags: c_int,
    shadow: *const c_void,
    api: *const c_void,
    vertex_compression: c_int,
    _: *mut *mut c_void,
) {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static SNAPSHOTS: AtomicU32 = AtomicU32::new(0);
    static DRAWS: AtomicU32 = AtomicU32::new(0);
    let settings = crate::runtime_settings::current();
    // SAFETY: `params` is the engine's parameter array.
    let (level, flags2) = unsafe {
        (
            crate::settings::effective_level(lit_level(params), settings.debug_materials),
            material_flags2(params),
        )
    };
    // With shader model 3.0 selected only 3.0 shaders are used: the lit shader (level 20) and the
    // `$gmodshade_lit 23` diagnostic have 3.0 versions, as does the flashlight pass. The
    // debugging ladder (2.0 only) draws unlit.
    let level = if settings.shader_model == 30 && !matches!(level, 0 | 20 | 23) {
        0
    } else {
        level
    };
    let lit = level != 0;
    let flashlight = modulation_flags & MODULATION_FLASHLIGHT != 0
        || (api.is_null() && flags2 & FLAGS2_USE_FLASHLIGHT != 0);
    log_new_modulation(modulation_flags, flags2, !shadow.is_null());
    if !shadow.is_null() && SNAPSHOTS.fetch_add(1, Relaxed) < 4 {
        crate::log::info(&format!(
            "DrawElements: snapshot pass (modulation flags {modulation_flags:#x}, \
             vertex compression {vertex_compression:#x}, vertex format {:#x})",
            vertex_format_flags(lit, &settings)
        ));
    }
    if !api.is_null() && DRAWS.fetch_add(1, Relaxed) < 4 {
        crate::log::info("DrawElements: dynamic pass");
    }
    if !api.is_null() {
        // SAFETY: `params` is the engine's parameter array.
        unsafe {
            log_material_vars(params);
        }
    }
    if !shadow.is_null() {
        // SAFETY: `shadow` is the engine's `IShaderShadow` for this call, and this is the
        // snapshot pass, as `shadow` is only non-null there.
        unsafe {
            if flashlight && lit {
                flashlight_snapshot(shadow, params, &settings);
            } else {
                lit_snapshot(shadow, params, level, &settings);
            }
        }
    }
    if !api.is_null() {
        // SAFETY: `api` is the engine's `IShaderDynamicAPI`, non-null only in the dynamic pass;
        // `params` is this material's parameter array.
        unsafe {
            if flashlight && lit {
                flashlight_draw(api, params, &settings);
            } else if flashlight {
                // A material that is not lit takes no light: finish the pass without drawing.
                crate::api::draw_snapshot(false);
            } else {
                lit_draw(api, params, level, &settings);
            }
        }
    }
}

/// The snapshot of the ordinary pass.
///
/// # Safety
///
/// `shadow` must be the engine's `IShaderShadow`, in the snapshot pass; `params` the engine's
/// parameter array.
unsafe fn lit_snapshot(
    shadow: *const c_void,
    params: Vars,
    level: c_int,
    settings: &crate::settings::Settings,
) {
    let lit = level != 0;
    // SAFETY: forwarded contract.
    unsafe {
        if !settings.skip_reset {
            crate::api::reset_state(shadow);
        }
        let flags = material_flags(params);
        crate::api::apply_flag_state(shadow, flags);
        crate::api::apply_blend_state(shadow, flags);
        crate::api::apply_alpha_test_state(shadow, flags, alpha_test_reference(params));
        crate::api::enable_texture(shadow, 0, true);
        if matches!(level, 20 | 22) && !settings.skip_srgb {
            // The stock lit shaders have no gamma step: the texture is read as sRGB, the
            // lighting is linear and the output is converted back. Levels 20 and 22 do the
            // same, so their pixel shader is a plain product.
            crate::api::enable_srgb(shadow, 0, true);
        }
        crate::api::vertex_format(
            shadow,
            vertex_format_flags(lit, settings),
            1,
            std::ptr::null(),
            0,
        );
        crate::api::set_vertex_shader(shadow, vertex_shader_name(level, settings), 0);
        crate::api::set_pixel_shader(shadow, pixel_shader_name(level, settings), 0);
        crate::api::take_snapshot();
    }
}

/// The snapshot of the flashlight pass of a lit material: additive, at equal depth, with the
/// spotlight cookie on sampler 0 and the base texture on sampler 1.
///
/// # Safety
///
/// As [`lit_snapshot`].
unsafe fn flashlight_snapshot(
    shadow: *const c_void,
    params: Vars,
    settings: &crate::settings::Settings,
) {
    // SAFETY: forwarded contract.
    unsafe {
        if !settings.skip_reset {
            crate::api::reset_state(shadow);
        }
        let flags = material_flags(params);
        crate::api::apply_flag_state(shadow, flags);
        crate::api::apply_alpha_test_state(shadow, flags, alpha_test_reference(params));
        crate::api::apply_flashlight_state(shadow);
        for sampler in 0..2 {
            crate::api::enable_texture(shadow, sampler, true);
            if sampler == 0 && settings.skip_cookie_srgb {
                // The cookie stays linear; the colour write is still converted.
                crate::api::enable_srgb(shadow, 1, true);
            } else {
                crate::api::enable_srgb(shadow, sampler, true);
            }
        }
        crate::api::vertex_format(
            shadow,
            vertex_format_flags(true, settings),
            1,
            std::ptr::null(),
            0,
        );
        let (vertex, pixel) = if settings.shader_model == 30 {
            (FLASHLIGHT_VERTEX_30, FLASHLIGHT_PIXEL_30)
        } else {
            (FLASHLIGHT_VERTEX, FLASHLIGHT_PIXEL)
        };
        crate::api::set_vertex_shader(shadow, vertex, 0);
        crate::api::set_pixel_shader(shadow, pixel, 0);
        crate::api::take_snapshot();
    }
}

/// The dynamic pass of the ordinary draw.
///
/// # Safety
///
/// `api` must be the engine's `IShaderDynamicAPI`, in the dynamic pass; `params` the engine's
/// parameter array (`$basetexture` is index 6).
unsafe fn lit_draw(
    api: *const c_void,
    params: Vars,
    level: c_int,
    settings: &crate::settings::Settings,
) {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    let lit = level != 0;
    // SAFETY: forwarded contract.
    unsafe {
        crate::api::set_pixel_shader_constant(api, 0, &color_and_alpha(params));
        if lit && matches!(level, 20 | 22) {
            // The lit pixel shader's light scale, in c1 (which the stock lit shaders set on
            // every draw themselves, unlike c30). The console variable
            // `gmodshaders_light_scale` sets it.
            let scale = settings.light_scale;
            crate::api::set_pixel_shader_constant(api, LIGHT_SCALE_REGISTER, &[scale; 4]);
        }
        crate::api::bind_texture(params.cast(), 0, BASE_TEXTURE_PARAM, -1);
        if lit {
            static PROBES: AtomicU32 = AtomicU32::new(0);
            if PROBES.fetch_add(1, Relaxed) < 6 {
                let (state, ints) = crate::api::probe_light_state(api);
                crate::log::info(&format!(
                    "light state getter bytes {state:02x?}, int getters (slots 4, 34) {ints:?}"
                ));
            }
        }
        if lit && !settings.skip_ambient_cube {
            crate::api::commit_ambient_cube(api);
        }
        // Levels 20 and 22 carry one vertex shader per light count; the others have one.
        let index = if lit && matches!(level, 20 | 22) && settings.shader_model != 30 {
            crate::api::light_count(api).min(crate::shader_files::MAX_LIGHTS)
        } else {
            0
        };
        crate::api::set_vertex_shader_index(api, c_int::try_from(index).unwrap_or(0));
        crate::api::draw_snapshot(true);
    }
}

/// The dynamic pass of the flashlight pass: uploads the light's constants and binds its cookie.
///
/// # Safety
///
/// As [`lit_draw`].
unsafe fn flashlight_draw(
    api: *const c_void,
    params: Vars,
    settings: &crate::settings::Settings,
) {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static LOGGED: AtomicU32 = AtomicU32::new(0);
    // SAFETY: forwarded contract.
    unsafe {
        let Some((light, matrix)) = crate::api::flashlight_state(api) else {
            crate::api::draw_snapshot(false);
            return;
        };
        if LOGGED.fetch_add(1, Relaxed) < 3 {
            crate::log::info(&format!(
                "flashlight pass: origin {:?}, colour {:?}, attenuation {:?}, texture {:#x} \
                 frame {}, matrix row 0 {:?}",
                light.origin,
                light.color,
                light.attenuation_register(),
                light.texture,
                light.frame,
                &matrix[..4]
            ));
        }
        if light.texture == 0 {
            crate::api::draw_snapshot(false);
            return;
        }
        crate::api::set_pixel_shader_constant(api, 0, &color_and_alpha(params));
        crate::api::set_vertex_shader_constants(
            api,
            crate::shader_files::FLASHLIGHT_VERTEX_CONSTANT.cast_signed(),
            &light.position_register(),
            1,
        );
        crate::api::set_vertex_shader_constants(
            api,
            crate::shader_files::FLASHLIGHT_VERTEX_CONSTANT.cast_signed() + 1,
            &matrix,
            4,
        );
        crate::api::set_pixel_shader_constant(
            api,
            crate::shader_files::FLASHLIGHT_ATTENUATION_CONSTANT.cast_signed(),
            &light.attenuation_register(),
        );
        crate::api::set_pixel_shader_constant(
            api,
            crate::shader_files::FLASHLIGHT_COLOR_CONSTANT.cast_signed(),
            &{
                let [red, green, blue, alpha] = light.color_register();
                let scale = settings.flashlight_scale;
                [red * scale, green * scale, blue * scale, alpha]
            },
        );
        crate::api::bind_texture_object(0, light.texture as *const c_void, light.frame);
        crate::api::bind_texture(params.cast(), 1, BASE_TEXTURE_PARAM, -1);
        crate::api::set_vertex_shader_index(api, 0);
        crate::api::draw_snapshot(true);
    }
}

extern "C" fn get_param_name(_: *const Shader, index: c_int) -> *const c_char {
    param_at(index).map_or(std::ptr::null(), |p| p.name.as_ptr())
}

extern "C" fn get_param_help(_: *const Shader, index: c_int) -> *const c_char {
    param_at(index).map_or(std::ptr::null(), |p| p.help.as_ptr())
}

extern "C" fn get_param_type(_: *const Shader, index: c_int) -> c_int {
    param_at(index).map_or(0, |p| p.kind)
}

extern "C" fn get_param_default(_: *const Shader, index: c_int) -> *const c_char {
    param_at(index)
        .and_then(|p| p.default)
        .map_or(std::ptr::null(), CStr::as_ptr)
}

extern "C" fn get_param_flags(_: *const Shader, index: c_int) -> c_int {
    param_at(index).map_or(0, |p| p.flags)
}

/// The modulation flags: the flashlight bit while the engine draws the flashlight pass, as the
/// stock shaders do (colour and alpha modulation are handled by constants here).
extern "C" fn compute_modulation_flags(
    _: *const Shader,
    params: Vars,
    api: *const c_void,
) -> c_int {
    let flashlight = if api.is_null() {
        // SAFETY: the engine passes its parameter array.
        let flags2 = unsafe { material_flags2(params) };
        flags2 & FLAGS2_USE_FLASHLIGHT != 0
    } else {
        // SAFETY: a non-null `api` is the engine's dynamic API.
        unsafe { crate::api::in_flashlight_mode(api) }
    };
    if flashlight { MODULATION_FLASHLIGHT } else { 0 }
}

extern "C" fn needs_no_frame_buffer_texture(_: *const Shader, _: Vars, _: bool) -> bool {
    false
}

/// The material's `$flags` value: element 0 of the parameter array is the `$flags` variable (the
/// game's own `IsTranslucent` and base `DrawElements` read it the same way).
///
/// # Safety
///
/// `params` must be null or the engine's parameter array for this material.
unsafe fn material_flags(params: Vars) -> c_int {
    if params.is_null() {
        return 0;
    }
    // SAFETY: element 0 exists (caller).
    let flags_var = unsafe { params.read() };
    // SAFETY: a non-null element points at a live `IMaterialVar`, whose integer value is at the
    // offset `MaterialVar` declares.
    unsafe { flags_var.as_ref() }.map_or(0, |var| var.int_value)
}

/// The material's `$flags2` value (parameter 2).
///
/// # Safety
///
/// As [`material_flags`].
unsafe fn material_flags2(params: Vars) -> c_int {
    if params.is_null() {
        return 0;
    }
    // SAFETY: element `FLAGS2_PARAM` exists (caller).
    let var = unsafe { params.add(FLAGS2_PARAM).read() };
    // SAFETY: a non-null element points at a live `IMaterialVar`.
    unsafe { var.as_ref() }.map_or(0, |var| var.int_value)
}

extern "C" fn is_translucent(_: *const Shader, params: Vars) -> bool {
    // SAFETY: the engine passes its parameter array.
    let flags = unsafe { material_flags(params) };
    flags & FLAG_TRANSLUCENT != 0
}

extern "C" fn get_flags(_: *const Shader) -> c_int {
    0
}

extern "C" fn get_software_vertex_shader(this: *const Shader) -> usize {
    // SAFETY: `this` is the shader the engine called through, one of ours.
    unsafe { (*this).software_vertex_shader }
}

extern "C" fn unused(_: *const Shader) {}
