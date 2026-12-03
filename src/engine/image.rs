// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Margen67
//! A 64-bit PE image in virtual layout.

use std::fmt;

use object::pe::{IMAGE_DIRECTORY_ENTRY_EXCEPTION, ImageDosHeader, ImageNtHeaders64};
use object::read::pe::{ImageNtHeaders, ImageOptionalHeader};

/// Why an image could not be analysed.
#[derive(Debug)]
pub enum ImageError {
    /// The headers are not those of a 64-bit PE image.
    Headers(object::read::Error),
    /// The headers describe an image larger than the memory that was provided.
    Truncated {
        /// `SizeOfImage` from the optional header.
        wanted: usize,
        /// Length of the slice that was provided.
        have: usize,
    },
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Headers(e) => write!(f, "not a valid 64-bit PE image: {e}"),
            Self::Truncated { wanted, have } => {
                write!(
                    f,
                    "image is {wanted:#x} bytes but only {have:#x} were provided"
                )
            }
        }
    }
}

impl std::error::Error for ImageError {}

/// `IMAGE_SCN_MEM_EXECUTE` from the PE specification.
const SCN_MEM_EXECUTE: u32 = 0x2000_0000;
/// `IMAGE_SCN_MEM_WRITE` from the PE specification.
const SCN_MEM_WRITE: u32 = 0x8000_0000;

/// One section of the image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section {
    /// Section name, NUL padded.
    pub name: [u8; 8],
    /// First RVA of the section.
    pub rva: u32,
    /// Size in memory.
    pub size: u32,
    /// `IMAGE_SCN_*` characteristics.
    pub characteristics: u32,
}

impl Section {
    /// Whether the section is mapped executable.
    #[must_use]
    pub const fn is_executable(&self) -> bool {
        self.characteristics & SCN_MEM_EXECUTE != 0
    }

    /// Whether the section is mapped writable.
    #[must_use]
    pub const fn is_writable(&self) -> bool {
        self.characteristics & SCN_MEM_WRITE != 0
    }

    /// The name without its NUL padding.
    #[must_use]
    pub fn name_str(&self) -> &str {
        let end = self
            .name
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.name.len());
        std::str::from_utf8(self.name.get(..end).unwrap_or_default()).unwrap_or("?")
    }

    const fn contains(&self, rva: u32) -> bool {
        rva >= self.rva && rva - self.rva < self.size
    }
}

/// A 64-bit PE image in virtual layout: byte `n` of `data` is at RVA `n`.
#[derive(Debug)]
pub struct Image<'a> {
    data: &'a [u8],
    base: u64,
    sections: Vec<Section>,
    exception_dir: Option<(u32, u32)>,
}

impl<'a> Image<'a> {
    /// Parses the headers of `data`, which must be the whole image in virtual layout, as
    /// loaded at address `base` (so that absolute pointers stored in the image, which the
    /// loader has relocated to `base`, can be turned back into RVAs).
    ///
    /// # Errors
    ///
    /// Returns an error if the headers are not a valid 64-bit PE or the image is truncated.
    pub fn new(data: &'a [u8], base: u64) -> Result<Self, ImageError> {
        let (sections, exception_dir, size_of_image) = parse_headers(data)?;
        if data.len() < size_of_image {
            return Err(ImageError::Truncated {
                wanted: size_of_image,
                have: data.len(),
            });
        }
        Ok(Self {
            data,
            base,
            sections,
            exception_dir,
        })
    }

    /// Views a module that is loaded in this process.
    ///
    /// # Errors
    ///
    /// Returns an error if the headers are not a valid 64-bit PE.
    ///
    /// # Safety
    ///
    /// `module` must be the base address of a loaded PE image that stays loaded (and is not
    /// unmapped) for the whole `'static` lifetime of the result: it is never unloaded in this
    /// process while the module's code can still be running, which holds for the engine's
    /// own DLLs.
    pub unsafe fn from_loaded_module(module: *const u8) -> Result<Image<'static>, ImageError> {
        /// Headers always fit in the first page of a loaded image.
        const HEADER_PAGE: usize = 0x1000;
        // SAFETY: the first page of a loaded image is always mapped and readable.
        let headers = unsafe { std::slice::from_raw_parts(module, HEADER_PAGE) };
        let (_, _, size_of_image) = parse_headers(headers)?;
        // SAFETY: a loaded image is mapped for `SizeOfImage` bytes, all of them readable.
        let data = unsafe { std::slice::from_raw_parts(module, size_of_image) };
        Image::new(data, module as u64)
    }

    /// The address RVA 0 has.
    #[must_use]
    pub const fn base(&self) -> u64 {
        self.base
    }

    /// The image bytes in virtual layout.
    #[must_use]
    pub const fn bytes(&self) -> &'a [u8] {
        self.data
    }

    /// All sections.
    #[must_use]
    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    /// The section containing `rva`.
    #[must_use]
    pub fn section_at(&self, rva: u32) -> Option<&Section> {
        self.sections.iter().find(|s| s.contains(rva))
    }

    /// Whether `rva` lies in an executable section.
    #[must_use]
    pub fn is_code(&self, rva: u32) -> bool {
        self.section_at(rva).is_some_and(Section::is_executable)
    }

    /// Converts an absolute address that points into this image to an RVA.
    #[must_use]
    pub fn rva_of(&self, address: u64) -> Option<u32> {
        let rva = address.checked_sub(self.base)?;
        let rva = u32::try_from(rva).ok()?;
        (usize::try_from(rva).ok()? < self.data.len()).then_some(rva)
    }

    /// `len` bytes at `rva`.
    #[must_use]
    pub fn slice(&self, rva: u32, len: usize) -> Option<&'a [u8]> {
        let start = usize::try_from(rva).ok()?;
        self.data.get(start..start.checked_add(len)?)
    }

    /// A little-endian `u32` at `rva`.
    #[must_use]
    pub fn u32_at(&self, rva: u32) -> Option<u32> {
        Some(u32::from_le_bytes(self.slice(rva, 4)?.try_into().ok()?))
    }

    /// A little-endian `u64` at `rva`.
    #[must_use]
    pub fn u64_at(&self, rva: u32) -> Option<u64> {
        Some(u64::from_le_bytes(self.slice(rva, 8)?.try_into().ok()?))
    }

    /// The NUL-terminated string at `rva`, at most `max` bytes long (excluding the NUL).
    #[must_use]
    pub fn cstr_at(&self, rva: u32, max: usize) -> Option<&'a [u8]> {
        let start = usize::try_from(rva).ok()?;
        let window = self.data.get(start..)?;
        let window = window.get(..window.len().min(max.saturating_add(1)))?;
        let end = memchr::memchr(0, window)?;
        window.get(..end)
    }

    /// The bytes of the exception directory (`.pdata`), if the image has one.
    #[must_use]
    pub fn exception_directory(&self) -> Option<&'a [u8]> {
        let (rva, size) = self.exception_dir?;
        self.slice(rva, usize::try_from(size).ok()?)
    }
}

/// Sections, the exception directory (RVA, size) and `SizeOfImage`.
type Headers = (Vec<Section>, Option<(u32, u32)>, usize);

fn parse_headers(data: &[u8]) -> Result<Headers, ImageError> {
    let dos = ImageDosHeader::parse(data).map_err(ImageError::Headers)?;
    let mut offset = dos.nt_headers_offset().into();
    let (nt, directories) =
        ImageNtHeaders64::parse(data, &mut offset).map_err(ImageError::Headers)?;
    let table = nt.sections(data, offset).map_err(ImageError::Headers)?;
    let sections = table
        .iter()
        .map(|s| Section {
            name: s.name,
            rva: s.virtual_address.get(object::LittleEndian),
            size: s.virtual_size.get(object::LittleEndian),
            characteristics: s.characteristics.get(object::LittleEndian).0,
        })
        .collect();
    let exception_dir = directories
        .get(IMAGE_DIRECTORY_ENTRY_EXCEPTION)
        .map(|d| {
            (
                d.virtual_address.get(object::LittleEndian),
                d.size.get(object::LittleEndian),
            )
        })
        .filter(|&(rva, size)| rva != 0 && size != 0);
    let size_of_image = usize::try_from(nt.optional_header().size_of_image()).unwrap_or(usize::MAX);
    Ok((sections, exception_dir, size_of_image))
}

#[cfg(test)]
mod tests {
    use super::{Image, ImageError};

    #[test]
    fn rejects_data_that_is_not_a_pe_image() {
        assert!(matches!(
            Image::new(&[0; 64], 0),
            Err(ImageError::Headers(_))
        ));
        assert!(matches!(Image::new(b"MZ", 0), Err(ImageError::Headers(_))));
    }
}
