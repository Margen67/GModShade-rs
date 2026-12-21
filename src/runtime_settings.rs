// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! The current [`Settings`], re-read from the file the addon's Lua writes.
//!
//! [`current`] is cheap enough for every draw: it only looks at the file when half a second has
//! passed since the last look, and only parses it when its modification time changed. A change is
//! logged, because each non-default switch changes what is drawn and a forgotten one invalidates a
//! test.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW,
};

use crate::settings::Settings;

/// How often the file's modification time is looked at.
const CHECK_EVERY: Duration = Duration::from_millis(500);

struct State {
    settings: Settings,
    path: Option<PathBuf>,
    located: bool,
    modified: Option<SystemTime>,
    next_check: Option<Instant>,
    reported: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    settings: Settings {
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
    },
    path: None,
    located: false,
    modified: None,
    next_check: None,
    reported: false,
});

/// The path of this DLL, from an address inside it.
fn module_path() -> Option<PathBuf> {
    let mut module = std::ptr::null_mut();
    // SAFETY: the flags make the second argument an address, not a name; `module` is a valid
    // out pointer. The reference count is left alone.
    let found = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            module_path as *const u16,
            &raw mut module,
        )
    };
    if found == 0 {
        return None;
    }
    let mut buffer = vec![0_u16; 1024];
    // SAFETY: `buffer` is valid for the length passed.
    let length = unsafe {
        GetModuleFileNameW(
            module,
            buffer.as_mut_ptr(),
            u32::try_from(buffer.len()).ok()?,
        )
    };
    let length = usize::try_from(length)
        .ok()
        .filter(|&len| len > 0 && len < buffer.len())?;
    Some(PathBuf::from(String::from_utf16_lossy(
        buffer.get(..length)?,
    )))
}

fn refresh(state: &mut State) {
    if !state.located {
        state.located = true;
        state.path = module_path().and_then(|module| crate::settings::settings_path(&module));
    }
    let modified = state
        .path
        .as_ref()
        .and_then(|path| std::fs::metadata(path).ok())
        .and_then(|meta| meta.modified().ok());
    if state.reported && modified == state.modified {
        return;
    }
    state.modified = modified;
    let new = match (&state.path, modified) {
        (Some(path), Some(_)) => std::fs::read_to_string(path)
            .map(|text| Settings::parse(&text))
            .unwrap_or_default(),
        _ => Settings::default(),
    };
    if !state.reported || new != state.settings {
        state.reported = true;
        state.settings = new;
        let changed = new.non_default();
        if changed.is_empty() {
            crate::log::info("debug variables: none set (all defaults)");
        } else {
            crate::log::info(&format!(
                "WARNING: debug variables changed from their defaults: {}",
                changed.join(", ")
            ));
        }
    }
}

/// The current settings (the defaults when the file does not exist).
pub(crate) fn current() -> Settings {
    let Ok(mut state) = STATE.lock() else {
        return Settings::default();
    };
    let now = Instant::now();
    if state.next_check.is_none_or(|next| now >= next) {
        state.next_check = Some(now + CHECK_EVERY);
        refresh(&mut state);
    }
    state.settings
}
