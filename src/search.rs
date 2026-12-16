//! SIMD-vectorized and branchless local search primitives for bounded corridors.

use crate::pgm::Segment;

/// Standard x86_64 and AArch64 hardware cache line size in bytes.
pub const CACHE_LINE_BYTES: usize = 64;

/// Computes the hardware-aligned epsilon so that `2 * epsilon * size_of::<T>() <= 2 * CACHE_LINE_BYTES`.
#[inline]
pub const fn cache_aligned_epsilon<T>() -> usize {
    let elem_size = std::mem::size_of::<T>();
    if elem_size == 0 {
        return 1;
    }
    let eps = CACHE_LINE_BYTES / elem_size;
    if eps == 0 { 1 } else { eps }
}

/// Returns the first index in `slice` whose value is `>= target` (or `slice.len()`).
pub fn lower_bound_local(_slice: &[u64], _target: u64) -> usize {
    unimplemented!("TDD stub: implemented in PR 4")
}

/// Returns the index of `target` in sorted `slice`, if present.
pub fn find_local(_slice: &[u64], _target: u64) -> Option<usize> {
    unimplemented!("TDD stub: implemented in PR 4")
}

/// Finds the responsible segment index within `segments[low..=high]` such that `segment.key <= target`.
pub fn find_segment_simd(_segments: &[Segment], _low: usize, _high: usize, _target: u64) -> usize {
    unimplemented!("TDD stub: implemented in PR 4")
}
