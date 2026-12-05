// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! Console logging through the engine's own `Msg` (exported by `tier0.dll`).

use std::ffi::{CString, c_char};
use std::sync::OnceLock;

use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};

/// `void Msg(const char *format, ...)`.
type MsgFn = unsafe extern "C" fn(*const c_char, ...);

fn msg_fn() -> Option<MsgFn> {
    static MSG: OnceLock<Option<MsgFn>> = OnceLock::new();
    *MSG.get_or_init(|| {
        // SAFETY: both arguments are valid NUL-terminated strings.
        let module = unsafe { GetModuleHandleA(c"tier0.dll".as_ptr().cast()) };
        if module.is_null() {
            return None;
        }
        // SAFETY: `module` is a valid module handle and the name is NUL-terminated.
        let function = unsafe { GetProcAddress(module, c"Msg".as_ptr().cast()) }?;
        // SAFETY: `Msg` is a C variadic function taking a format string, as declared.
        Some(unsafe {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, MsgFn>(function)
        })
    })
}

/// Writes one line to the game console.
pub(crate) fn info(text: &str) {
    let Some(msg) = msg_fn() else { return };
    let line = format!("[GModShade-rs {}] {text}\n", crate::BUILD);
    if let Ok(line) = CString::new(line) {
        // SAFETY: the format string is `%s` and the single argument is a NUL-terminated string.
        unsafe {
            msg(c"%s".as_ptr(), line.as_ptr());
        }
    }
}

/// Logs every `GMODSHADE_*` debugging variable that is set in the environment, once, because
/// each of them changes the default behaviour and a forgotten one invalidates a test.
pub(crate) fn report_debug_variables() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let mut set: Vec<String> = std::env::vars_os()
            .filter_map(|(name, value)| {
                let name = name.to_string_lossy().into_owned();
                name.starts_with("GMODSHADE_")
                    .then(|| format!("{name}={}", value.to_string_lossy()))
            })
            .collect();
        set.sort();
        if set.is_empty() {
            info("debug variables: none set (all defaults)");
        } else {
            info(&format!(
                "WARNING: debug variables changed from their defaults: {}",
                set.join(", ")
            ));
        }
    });
}
