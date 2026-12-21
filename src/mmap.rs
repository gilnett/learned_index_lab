//! Zero-copy memory-mapped SOSD binary dataset loader and borrowed PGM index.
//!
//! Uses direct OS FFI (`CreateFileMappingW`/`MapViewOfFile` on Windows, `mmap`/`munmap` on Unix)
//! so the crate preserves zero external dependencies while validating untrusted binary inputs.

use crate::pgm::{Segment, build_segments};
use crate::search::{find_local, lower_bound_local};
use std::ffi::c_void;
use std::fs::{self, File};
use std::io::{self, Read};
use std::ops::{Bound, Deref, RangeBounds};
use std::path::Path;
use std::ptr;

#[derive(Debug)]
pub enum MmapError {
    Io(io::Error),
    EmptyFile,
    TruncatedHeader,
    SizeOverflow,
    SizeMismatch { expected: u64, actual: u64 },
    UnalignedPayload,
    UnsortedData,
    InvalidPath,
}

impl From<io::Error> for MmapError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

impl std::fmt::Display for MmapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::EmptyFile => write!(f, "SOSD dataset file is empty"),
            Self::TruncatedHeader => write!(f, "SOSD dataset header is truncated (< 8 bytes)"),
            Self::SizeOverflow => write!(f, "SOSD dataset key count overflows byte size"),
            Self::SizeMismatch { expected, actual } => {
                write!(
                    f,
                    "SOSD file size mismatch: expected {expected} bytes, got {actual} bytes"
                )
            }
            Self::UnalignedPayload => {
                write!(f, "SOSD payload length is not a multiple of 8 bytes")
            }
            Self::UnsortedData => {
                write!(
                    f,
                    "SOSD dataset keys are not sorted in non-decreasing order"
                )
            }
            Self::InvalidPath => write!(f, "SOSD dataset path is not a regular file"),
        }
    }
}

impl std::error::Error for MmapError {}

#[cfg(windows)]
mod os {
    use super::*;
    use std::os::windows::io::AsRawHandle;

    const PAGE_READONLY: u32 = 0x02;
    const FILE_MAP_READ: u32 = 0x0004;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateFileMappingW(
            h_file: *mut c_void,
            lp_attributes: *const c_void,
            fl_protect: u32,
            dw_maximum_size_high: u32,
            dw_maximum_size_low: u32,
            lp_name: *const u16,
        ) -> *mut c_void;

        fn MapViewOfFile(
            h_file_mapping_object: *mut c_void,
            dw_desired_access: u32,
            dw_file_offset_high: u32,
            dw_file_offset_low: u32,
            dw_number_of_bytes_to_map: usize,
        ) -> *mut c_void;

        fn UnmapViewOfFile(lp_base_address: *const c_void) -> i32;
        fn CloseHandle(h_object: *mut c_void) -> i32;
    }

    #[derive(Debug)]
    pub struct RawMapping {
        pub ptr: *const u8,
        mapping_handle: *mut c_void,
        _file: File,
    }

    impl RawMapping {
        pub fn map_readonly(file: File, len: usize) -> Result<Self, io::Error> {
            // SAFETY: `file.as_raw_handle()` is a valid open file handle for the duration of
            // `CreateFileMappingW`. Null attributes and name request an anonymous read-only mapping.
            let mapping_handle = unsafe {
                CreateFileMappingW(
                    file.as_raw_handle(),
                    ptr::null(),
                    PAGE_READONLY,
                    0,
                    0,
                    ptr::null(),
                )
            };
            if mapping_handle.is_null() {
                return Err(io::Error::last_os_error());
            }

            // SAFETY: `mapping_handle` is valid and non-null; `len` matches the validated file size.
            let view = unsafe { MapViewOfFile(mapping_handle, FILE_MAP_READ, 0, 0, len) };
            if view.is_null() {
                let err = io::Error::last_os_error();
                // SAFETY: `mapping_handle` was created above and is no longer used.
                unsafe {
                    let _ = CloseHandle(mapping_handle);
                }
                return Err(err);
            }

            Ok(Self {
                ptr: view as *const u8,
                mapping_handle,
                _file: file,
            })
        }
    }

    impl Drop for RawMapping {
        fn drop(&mut self) {
            if !self.ptr.is_null() {
                // SAFETY: `self.ptr` was returned by `MapViewOfFile` and has not been unmapped yet.
                unsafe {
                    let _ = UnmapViewOfFile(self.ptr as *const c_void);
                }
            }
            if !self.mapping_handle.is_null() {
                // SAFETY: `self.mapping_handle` was created by `CreateFileMappingW`.
                unsafe {
                    let _ = CloseHandle(self.mapping_handle);
                }
            }
        }
    }
}

#[cfg(unix)]
mod os {
    use super::*;
    use std::os::fd::AsRawFd;

    const PROT_READ: i32 = 1;
    const MAP_PRIVATE: i32 = 2;

    unsafe extern "C" {
        fn mmap(
            addr: *mut c_void,
            len: usize,
            prot: i32,
            flags: i32,
            fd: i32,
            offset: i64,
        ) -> *mut c_void;
        fn munmap(addr: *mut c_void, len: usize) -> i32;
    }

    #[derive(Debug)]
    pub struct RawMapping {
        pub ptr: *const u8,
        pub len: usize,
        _file: File,
    }

    impl RawMapping {
        pub fn map_readonly(file: File, len: usize) -> Result<Self, io::Error> {
            // SAFETY: `file.as_raw_fd()` is valid; `len > 0` was validated before calling.
            let view = unsafe {
                mmap(
                    ptr::null_mut(),
                    len,
                    PROT_READ,
                    MAP_PRIVATE,
                    file.as_raw_fd(),
                    0,
                )
            };
            if view as usize == usize::MAX {
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                ptr: view as *const u8,
                len,
                _file: file,
            })
        }
    }

    impl Drop for RawMapping {
        fn drop(&mut self) {
            if !self.ptr.is_null() && self.len > 0 {
                // SAFETY: `self.ptr` and `self.len` come directly from a successful `mmap` call.
                unsafe {
                    let _ = munmap(self.ptr as *mut c_void, self.len);
                }
            }
        }
    }
}

/// Read-only zero-copy memory-mapped view over a sorted SOSD binary `u64` dataset.
#[derive(Debug)]
pub struct MmapKeys {
    mapping: os::RawMapping,
    count: usize,
}

// SAFETY: `MmapKeys` exposes only an immutable `&[u64]` view over a read-only OS mapping.
unsafe impl Send for MmapKeys {}
// SAFETY: Concurrent shared reads over an immutable read-only OS mapping are race-free.
unsafe impl Sync for MmapKeys {}

impl MmapKeys {
    /// Opens and validates an SOSD binary dataset (`u64` LE count header + `N` sorted `u64` keys).
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, MmapError> {
        let path_ref = path.as_ref();
        let meta = fs::metadata(path_ref)?;
        if !meta.is_file() {
            return Err(MmapError::InvalidPath);
        }

        let file_len = meta.len();
        if file_len == 0 {
            return Err(MmapError::EmptyFile);
        }
        if file_len < 8 {
            return Err(MmapError::TruncatedHeader);
        }

        let mut file = File::open(path_ref)?;
        let mut header = [0u8; 8];
        file.read_exact(&mut header)?;
        let count_u64 = u64::from_le_bytes(header);

        let payload_bytes = count_u64.checked_mul(8).ok_or(MmapError::SizeOverflow)?;
        let expected_bytes = payload_bytes
            .checked_add(8)
            .ok_or(MmapError::SizeOverflow)?;

        if !(file_len - 8).is_multiple_of(8) {
            return Err(MmapError::UnalignedPayload);
        }
        if file_len != expected_bytes {
            return Err(MmapError::SizeMismatch {
                expected: expected_bytes,
                actual: file_len,
            });
        }

        let map_len = usize::try_from(file_len).map_err(|_| MmapError::SizeOverflow)?;
        let count = usize::try_from(count_u64).map_err(|_| MmapError::SizeOverflow)?;

        let mapping = os::RawMapping::map_readonly(file, map_len)?;
        if !(mapping.ptr as usize).is_multiple_of(std::mem::align_of::<u64>()) {
            return Err(MmapError::UnalignedPayload);
        }

        let mapped = Self { mapping, count };

        if !mapped.as_slice().windows(2).all(|w| w[0] <= w[1]) {
            return Err(MmapError::UnsortedData);
        }

        Ok(mapped)
    }

    #[inline]
    pub fn as_slice(&self) -> &[u64] {
        if self.count == 0 {
            return &[];
        }
        // SAFETY: `self.mapping.len == 8 + self.count * 8` and `self.mapping.ptr` is 8-byte
        // aligned, so `self.mapping.ptr.add(8)` is properly aligned and valid for `self.count`
        // readable `u64` elements for the lifetime of `self`.
        unsafe {
            let keys_ptr = self.mapping.ptr.add(8) as *const u64;
            std::slice::from_raw_parts(keys_ptr, self.count)
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.count
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

impl Drop for MmapKeys {
    fn drop(&mut self) {
        // `self.mapping` drops automatically and releases the OS mapping and file handle.
    }
}

impl Deref for MmapKeys {
    type Target = [u64];

    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}

impl AsRef<[u64]> for MmapKeys {
    fn as_ref(&self) -> &[u64] {
        self.as_slice()
    }
}

/// Zero-copy PGM index borrowing an external sorted slice (e.g. from `MmapKeys`).
#[derive(Debug, Clone)]
pub struct BorrowedPgmIndex<'a> {
    pub epsilon: usize,
    pub segments: Vec<Segment>,
    pub data: &'a [u64],
}

impl<'a> BorrowedPgmIndex<'a> {
    pub fn build(data: &'a [u64], epsilon: usize) -> Self {
        assert!(epsilon >= 1, "Epsilon must be >= 1");
        let segments = build_segments(data, epsilon);
        Self {
            epsilon,
            segments,
            data,
        }
    }

    #[inline]
    pub fn find(&self, target: u64) -> Option<usize> {
        let n = self.data.len();
        if n == 0 || target < self.data[0] || target > self.data[n - 1] {
            return None;
        }

        let seg_idx = match self.segments.binary_search_by_key(&target, |s| s.key) {
            Ok(idx) => idx,
            Err(0) => 0,
            Err(idx) => idx - 1,
        };

        let seg = &self.segments[seg_idx];
        let dx = target.saturating_sub(seg.key) as f64;
        let approx = (seg.intercept + seg.slope * dx).round() as isize;

        let eps = self.epsilon as isize;
        let max_idx = (n - 1) as isize;
        let low = approx.saturating_sub(eps).clamp(0, max_idx) as usize;
        let high = approx.saturating_add(eps).clamp(0, max_idx) as usize;

        if low > high {
            return None;
        }

        find_local(&self.data[low..=high], target).map(|offset| low + offset)
    }

    #[inline]
    pub fn lower_bound(&self, target: u64) -> usize {
        let n = self.data.len();
        if n == 0 || target <= self.data[0] {
            return 0;
        }
        if target > self.data[n - 1] {
            return n;
        }

        let seg_idx = match self.segments.binary_search_by_key(&target, |s| s.key) {
            Ok(idx) => idx,
            Err(0) => 0,
            Err(idx) => idx - 1,
        };

        let seg = &self.segments[seg_idx];
        let dx = target.saturating_sub(seg.key) as f64;
        let approx = (seg.intercept + seg.slope * dx).round() as isize;

        let eps = self.epsilon as isize;
        let max_idx = (n - 1) as isize;
        let low = approx.saturating_sub(eps).clamp(0, max_idx) as usize;
        let high = approx.saturating_add(eps).clamp(0, max_idx) as usize;

        if low <= high {
            let slice = &self.data[low..=high];
            let offset = lower_bound_local(slice, target);
            if offset > 0 && offset < slice.len() {
                return low + offset;
            }
            if offset == 0 && (low == 0 || self.data[low - 1] < target) {
                return low;
            }
            if offset == slice.len() {
                if high == n - 1 {
                    return n;
                }
                if self.data[high + 1] >= target {
                    return high + 1;
                }
            }
        }

        if target <= self.data[low] {
            self.data[..low].partition_point(|&x| x < target)
        } else {
            high + 1 + self.data[high + 1..].partition_point(|&x| x < target)
        }
    }

    pub fn range<R: RangeBounds<u64>>(&self, bounds: R) -> &'a [u64] {
        if self.data.is_empty() {
            return &[];
        }

        let start_idx = match bounds.start_bound() {
            Bound::Included(&start) => self.lower_bound(start),
            Bound::Excluded(&start) => {
                let mut idx = self.lower_bound(start);
                while idx < self.data.len() && self.data[idx] == start {
                    idx += 1;
                }
                idx
            }
            Bound::Unbounded => 0,
        };

        let end_idx = match bounds.end_bound() {
            Bound::Included(&end) => {
                let mut idx = self.lower_bound(end);
                while idx < self.data.len() && self.data[idx] == end {
                    idx += 1;
                }
                idx
            }
            Bound::Excluded(&end) => self.lower_bound(end),
            Bound::Unbounded => self.data.len(),
        };

        if start_idx >= end_idx || start_idx >= self.data.len() {
            &[]
        } else {
            &self.data[start_idx..end_idx.min(self.data.len())]
        }
    }
}
