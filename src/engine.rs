// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! Read-only analysis of the engine's own binaries.
//!
//! Everything here works on a byte slice in *virtual* (loaded) layout plus the address the
//! slice's first byte has, so the same code analyses a module that is loaded in the running
//! game and a DLL that was mapped from disk by a test. Nothing in this module writes to the
//! engine and nothing depends on a fixed address: results are found from strings, RTTI and
//! unwind tables, and every result is validated before it is returned.

pub mod image;
pub mod rtti;
pub mod shader_system;
pub mod unwind;
pub mod xref;
