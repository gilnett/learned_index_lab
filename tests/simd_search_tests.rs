use learned_index_lab::search::{
    CACHE_LINE_BYTES, cache_aligned_epsilon, find_local, find_segment_simd, lower_bound_local,
};
use learned_index_lab::{MultilevelPgmIndex, PgmIndex, Segment};

#[test]
fn test_cache_aligned_epsilon_constant_invariants() {
    let eps_u64 = cache_aligned_epsilon::<u64>();
    assert_eq!(CACHE_LINE_BYTES, 64);
    assert_eq!(eps_u64, 8);
    assert!(2 * eps_u64 * std::mem::size_of::<u64>() <= 2 * CACHE_LINE_BYTES);
}

#[test]
#[ignore = "TDD: implemented in PR 4"]
fn test_simd_local_search_parity_across_lengths_and_unaligned_subslices() {
    for len in 0..=65 {
        let base: Vec<u64> = (0..len).map(|i| (i as u64) * 3 + 10).collect();

        // Check both aligned slice and intentionally shifted sub-slices (unaligned SIMD loads)
        for offset in 0..=3usize {
            if offset > base.len() {
                continue;
            }
            let slice = &base[offset..];
            let mut probes: Vec<u64> = slice.to_vec();
            probes.extend([0, 9, 10, 11, 50, 200, u64::MAX]);

            for &target in &probes {
                let expected_lb = slice.partition_point(|&x| x < target);
                let expected_find = slice.binary_search(&target).ok();

                assert_eq!(
                    lower_bound_local(slice, target),
                    expected_lb,
                    "lower_bound_local mismatch (len={}, offset={}, target={})",
                    slice.len(),
                    offset,
                    target
                );

                let actual_find = find_local(slice, target);
                assert_eq!(
                    actual_find.is_some(),
                    expected_find.is_some(),
                    "find_local presence mismatch (len={}, offset={}, target={})",
                    slice.len(),
                    offset,
                    target
                );
                if let Some(idx) = actual_find {
                    assert_eq!(slice[idx], target);
                }
            }
        }
    }
}

#[test]
#[ignore = "TDD: implemented in PR 4"]
fn test_simd_security_signed_unsigned_pivot_values() {
    // Security test: AVX2 _mm256_cmpgt_epi64 compares signed i64 values; missing the
    // 1u64 << 63 bias causes silent wrong results across i64::MAX / i64::MAX + 1.
    let i64_max = i64::MAX as u64;
    let data = [
        0,
        1,
        i64_max - 2,
        i64_max - 1,
        i64_max,
        i64_max + 1,
        i64_max + 2,
        u64::MAX - 1,
        u64::MAX,
    ];
    let probes = [
        0,
        1,
        2,
        i64_max - 3,
        i64_max - 1,
        i64_max,
        i64_max + 1,
        i64_max + 3,
        u64::MAX - 2,
        u64::MAX - 1,
        u64::MAX,
    ];

    for &target in &probes {
        let expected_lb = data.partition_point(|&x| x < target);
        assert_eq!(lower_bound_local(&data, target), expected_lb);
        assert_eq!(
            find_local(&data, target).is_some(),
            data.binary_search(&target).is_ok()
        );
    }
}

#[test]
#[ignore = "TDD: implemented in PR 4"]
fn test_simd_segment_key_search_and_cache_aligned_constructors() {
    let segments: Vec<Segment> = (0..32)
        .map(|i| Segment {
            key: (i as u64) * 100,
            slope: 1.0,
            intercept: 0.0,
        })
        .collect();

    for target in [0, 50, 100, 150, 1_500, 3_099, 3_100, 9_999] {
        let idx = find_segment_simd(&segments, 0, segments.len() - 1, target);
        assert!(segments[idx].key <= target);
        if idx + 1 < segments.len() {
            assert!(segments[idx + 1].key > target);
        }
    }

    let data: Vec<u64> = (0..10_000).map(|i| i * 7).collect();
    let pgm = PgmIndex::build_cache_aligned(data.clone());
    let ml = MultilevelPgmIndex::build_cache_aligned(data.clone());
    assert_eq!(pgm.epsilon, 8);
    assert_eq!(ml.epsilon, 8);
    assert_eq!(pgm.find(700), Some(100));
    assert_eq!(ml.find(700), Some(100));
}
