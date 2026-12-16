//! Zero-copy memory-mapped SOSD binary dataset loader and borrowed PGM index.

use crate::pgm::Segment;
use std::ops::{Deref, RangeBounds};
use std::path::Path;

#[derive(Debug)]
pub enum MmapError {
    Io(std::io::Error),
    EmptyFile,
    TruncatedHeader,
    SizeOverflow,
    SizeMismatch { expected: u64, actual: u64 },
    UnalignedPayload,
    UnsortedData,
    InvalidPath,
}

/// Read-only zero-copy memory-mapped view over a sorted SOSD binary `u64` dataset.
#[derive(Debug)]
pub struct MmapKeys {
    _private: (),
}

impl MmapKeys {
    /// Opens and validates an SOSD binary dataset (`u64` LE count header + `N` sorted `u64` keys).
    pub fn open<P: AsRef<Path>>(_path: P) -> Result<Self, MmapError> {
        unimplemented!("TDD stub: implemented in PR 5")
    }

    pub fn as_slice(&self) -> &[u64] {
        unimplemented!("TDD stub: implemented in PR 5")
    }

    pub fn len(&self) -> usize {
        self.as_slice().len()
    }

    pub fn is_empty(&self) -> bool {
        self.as_slice().is_empty()
    }
}

impl Drop for MmapKeys {
    fn drop(&mut self) {}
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
    pub fn build(_data: &'a [u64], _epsilon: usize) -> Self {
        unimplemented!("TDD stub: implemented in PR 5")
    }

    pub fn find(&self, _target: u64) -> Option<usize> {
        unimplemented!("TDD stub: implemented in PR 5")
    }

    pub fn lower_bound(&self, _target: u64) -> usize {
        unimplemented!("TDD stub: implemented in PR 5")
    }

    pub fn range<R: RangeBounds<u64>>(&self, _bounds: R) -> &'a [u64] {
        unimplemented!("TDD stub: implemented in PR 5")
    }
}
