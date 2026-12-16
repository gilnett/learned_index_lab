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

/// Portable branchless lower bound for small sorted slices (`len <= 16`)
/// and standard `partition_point` for larger slices.
#[inline]
fn lower_bound_scalar(slice: &[u64], target: u64) -> usize {
    if slice.len() <= 16 {
        let mut count = 0usize;
        for &x in slice {
            count += usize::from(x < target);
        }
        count
    } else {
        slice.partition_point(|&x| x < target)
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn lower_bound_avx2(slice: &[u64], target: u64) -> usize {
    use std::arch::x86_64::{
        __m256i, _mm256_castsi256_pd, _mm256_cmpgt_epi64, _mm256_loadu_si256, _mm256_movemask_pd,
        _mm256_set1_epi64x, _mm256_xor_si256,
    };

    const SIGN_BIT: u64 = 1u64 << 63;
    let bias = _mm256_set1_epi64x(SIGN_BIT as i64);
    let target_biased = _mm256_set1_epi64x((target ^ SIGN_BIT) as i64);

    let len = slice.len();
    let ptr = slice.as_ptr();
    let mut i = 0usize;

    while i + 4 <= len {
        // SAFETY: `i + 4 <= len` guarantees 4 contiguous `u64` values (32 bytes) are readable
        // from `ptr.add(i)`. `_mm256_loadu_si256` permits arbitrary byte alignment.
        let chunk = unsafe { _mm256_loadu_si256(ptr.add(i) as *const __m256i) };
        let chunk_biased = _mm256_xor_si256(chunk, bias);
        let cmp = _mm256_cmpgt_epi64(target_biased, chunk_biased);
        let mask = _mm256_movemask_pd(_mm256_castsi256_pd(cmp)) as u32;
        if mask != 0b1111 {
            return i + mask.count_ones() as usize;
        }
        i += 4;
    }

    let mut count = i;
    while count < len && slice[count] < target {
        count += 1;
    }
    count
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn lower_bound_neon(slice: &[u64], target: u64) -> usize {
    use std::arch::aarch64::{vcltq_u64, vdupq_n_u64, vgetq_lane_u64, vld1q_u64};

    let vtarget = vdupq_n_u64(target);
    let len = slice.len();
    let ptr = slice.as_ptr();
    let mut i = 0usize;

    while i + 2 <= len {
        // SAFETY: `i + 2 <= len` guarantees 2 contiguous `u64` values are readable from `ptr.add(i)`.
        let chunk = unsafe { vld1q_u64(ptr.add(i)) };
        let cmp = vcltq_u64(chunk, vtarget);
        let lane0 = (vgetq_lane_u64::<0>(cmp) & 1) as usize;
        let lane1 = (vgetq_lane_u64::<1>(cmp) & 1) as usize;
        let step = lane0 + lane1;
        if step < 2 {
            return i + step;
        }
        i += 2;
    }

    let mut count = i;
    while count < len && slice[count] < target {
        count += 1;
    }
    count
}

/// Returns the first index in sorted `slice` whose value is `>= target` (or `slice.len()`).
///
/// Uses AVX2 on x86_64 or NEON on AArch64 for short/medium bounded corridors (`<= 64` keys),
/// and falls back to branchless linear scan (`<= 16`) or `partition_point` (`> 64`).
#[inline]
pub fn lower_bound_local(slice: &[u64], target: u64) -> usize {
    if slice.is_empty() {
        return 0;
    }

    if slice.len() > 64 {
        return slice.partition_point(|&x| x < target);
    }

    #[cfg(target_arch = "x86_64")]
    {
        if slice.len() >= 4 && std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: AVX2 support was verified at runtime by `is_x86_feature_detected!("avx2")`.
            return unsafe { lower_bound_avx2(slice, target) };
        }
    }

    #[cfg(target_arch = "aarch64")]
    {
        if slice.len() >= 2 && std::arch::is_aarch64_feature_detected!("neon") {
            // SAFETY: NEON support was verified at runtime by `is_aarch64_feature_detected!("neon")`.
            return unsafe { lower_bound_neon(slice, target) };
        }
    }

    lower_bound_scalar(slice, target)
}

/// Returns the index of `target` in sorted `slice`, if present.
#[inline]
pub fn find_local(slice: &[u64], target: u64) -> Option<usize> {
    let idx = lower_bound_local(slice, target);
    if idx < slice.len() && slice[idx] == target {
        Some(idx)
    } else {
        None
    }
}

/// Finds the largest segment index within `segments[low..=high]` such that `segment.key <= target`
/// (returning `low` if `segments[low].key > target`).
#[inline]
pub fn find_segment_simd(segments: &[Segment], low: usize, high: usize, target: u64) -> usize {
    if segments.is_empty() || low >= segments.len() {
        return 0;
    }
    let clamped_high = high.min(segments.len() - 1);
    if low >= clamped_high {
        return low;
    }

    let window = &segments[low..=clamped_high];
    if window.len() <= 32 {
        let mut count_le = 0usize;
        for seg in window {
            count_le += usize::from(seg.key <= target);
        }
        if count_le == 0 {
            low
        } else {
            low + count_le - 1
        }
    } else {
        let local_idx = match window.binary_search_by_key(&target, |s| s.key) {
            Ok(i) => i,
            Err(0) => 0,
            Err(i) => i - 1,
        };
        low + local_idx
    }
}
