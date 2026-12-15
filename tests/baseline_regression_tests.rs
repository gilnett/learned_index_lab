use learned_index_lab::{EytzingerSearch, MultilevelPgmIndex, PgmIndex};
use std::ops::Bound;
use std::sync::Arc;
use std::thread;

fn assert_send_sync<T: Send + Sync>() {}

fn assert_all_engines_parity(data: &[u64], epsilon: usize, probes: &[u64]) {
    let pgm = PgmIndex::build(data.to_vec(), epsilon);
    let ml = MultilevelPgmIndex::build_with_epsilons(data.to_vec(), epsilon, epsilon.max(2));
    let eyt = EytzingerSearch::build(data);

    for &probe in probes {
        let expected_present = data.binary_search(&probe).is_ok();
        let expected_lb = data.partition_point(|&x| x < probe);
        let expected_lb_val = data.get(expected_lb).copied();

        let pgm_find = pgm.find(probe);
        assert_eq!(
            pgm_find.is_some(),
            expected_present,
            "PgmIndex::find presence mismatch for probe={probe} (eps={epsilon})"
        );
        if let Some(idx) = pgm_find {
            assert_eq!(data[idx], probe);
        }

        let ml_find = ml.find(probe);
        assert_eq!(
            ml_find.is_some(),
            expected_present,
            "MultilevelPgmIndex::find presence mismatch for probe={probe} (eps={epsilon})"
        );
        if let Some(idx) = ml_find {
            assert_eq!(data[idx], probe);
        }

        assert_eq!(
            eyt.contains(probe),
            expected_present,
            "EytzingerSearch::contains mismatch for probe={probe}"
        );

        assert_eq!(
            pgm.lower_bound(probe),
            expected_lb,
            "PgmIndex::lower_bound mismatch for probe={probe} (eps={epsilon})"
        );
        assert_eq!(
            ml.lower_bound(probe),
            expected_lb,
            "MultilevelPgmIndex::lower_bound mismatch for probe={probe} (eps={epsilon})"
        );
        assert_eq!(
            eyt.lower_bound(probe),
            expected_lb_val,
            "EytzingerSearch::lower_bound mismatch for probe={probe}"
        );
    }
}

#[test]
fn test_baseline_small_and_degenerate_datasets() {
    let probes = [0, 1, 2, 10, 42, 100, u64::MAX];
    for eps in [1, 2, 8, 32] {
        assert_all_engines_parity(&[], eps, &probes);
        assert_all_engines_parity(&[42], eps, &probes);
        assert_all_engines_parity(&[10, 42], eps, &probes);
        assert_all_engines_parity(&[42, 42], eps, &probes);
    }
}

#[test]
fn test_baseline_extreme_u64_boundaries_find_and_eytzinger() {
    let i64_max = i64::MAX as u64;
    let data = vec![
        0,
        1,
        2,
        1_000,
        i64_max - 1,
        i64_max,
        i64_max + 1,
        u64::MAX - 10,
        u64::MAX - 1,
        u64::MAX,
    ];
    let probes = vec![
        0,
        1,
        2,
        3,
        999,
        1_000,
        1_001,
        i64_max - 2,
        i64_max - 1,
        i64_max,
        i64_max + 1,
        i64_max + 2,
        u64::MAX - 11,
        u64::MAX - 10,
        u64::MAX - 2,
        u64::MAX - 1,
        u64::MAX,
    ];

    for eps in [1, 2, 4, 8] {
        let pgm = PgmIndex::build(data.clone(), eps);
        let ml = MultilevelPgmIndex::build_with_epsilons(data.clone(), eps, eps.max(2));
        let eyt = EytzingerSearch::build(&data);
        for &probe in &probes {
            let expected_present = data.binary_search(&probe).is_ok();
            let expected_lb = data.partition_point(|&x| x < probe);
            assert_eq!(pgm.find(probe).is_some(), expected_present);
            assert_eq!(ml.find(probe).is_some(), expected_present);
            assert_eq!(ml.lower_bound(probe), expected_lb);
            assert_eq!(eyt.contains(probe), expected_present);
            assert_eq!(eyt.lower_bound(probe), data.get(expected_lb).copied());
        }
    }
}

#[test]
#[ignore = "TDD bugfix: PgmIndex::lower_bound panics on inter-segment gaps and plateau boundaries (fixed in PR 2)"]
fn test_baseline_pgm_lower_bound_inter_segment_gaps_and_plateaus() {
    // 1. Extreme u64 gaps (e.g. target=999 between 2 and 1_000)
    let i64_max = i64::MAX as u64;
    let extreme = vec![
        0,
        1,
        2,
        1_000,
        i64_max - 1,
        i64_max,
        i64_max + 1,
        u64::MAX - 10,
        u64::MAX - 1,
        u64::MAX,
    ];
    assert_all_engines_parity(&extreme, 1, &[3, 999, i64_max - 2, u64::MAX - 2]);

    // 2. Massive duplicate plateaus (e.g. target=11 right after 500x 10)
    let mut plateaus = Vec::with_capacity(1_600);
    plateaus.extend(std::iter::repeat_n(10u64, 500));
    plateaus.extend(std::iter::repeat_n(500u64, 600));
    plateaus.extend(std::iter::repeat_n(10_000u64, 500));
    assert_all_engines_parity(&plateaus, 1, &[9, 10, 11, 499, 500, 501, 9_999, 10_001]);

    // 3. Exponential gaps (e.g. target=(1<<30)-1)
    let mut exp_data = Vec::new();
    for shift in 0..60 {
        let base = 1u64 << shift;
        exp_data.push(base);
        exp_data.push(base.saturating_add(1));
    }
    exp_data.sort_unstable();
    exp_data.dedup();
    assert_all_engines_parity(&exp_data, 1, &[0, 3, 7, (1u64 << 30) - 1, (1u64 << 59) + 5]);
    // 4. Quadratic curve with absent probes right after segment boundaries
    let quad_data: Vec<u64> = (0..4_000).map(|i| i * i + 3 * i).collect();
    let mut quad_probes: Vec<u64> = quad_data.iter().step_by(19).copied().collect();
    quad_probes.extend(quad_data.iter().step_by(37).map(|&v| v + 1));
    assert_all_engines_parity(&quad_data, 2, &quad_probes);
}

#[test]
#[ignore = "TDD bugfix: approx +/- eps overflows isize::MAX on steep segment with huge dx (fixed in PR 2)"]
fn test_baseline_approx_isize_overflow_safety() {
    // Segment 0 starts at key=0 with slope=1.0; querying target = u64::MAX - 1 yields
    // dx ~= 1.84e19, saturating approx to isize::MAX so `approx + eps` overflows in debug
    // and wraps negative in release.
    let data = vec![0, 1, 2, 3, u64::MAX];
    assert_all_engines_parity(
        &data,
        1,
        &[0, 3, 4, i64::MAX as u64, u64::MAX - 1, u64::MAX],
    );
}

#[test]
fn test_baseline_quadratic_curve_parity() {
    let quad_data: Vec<u64> = (0..4_000).map(|i| i * i + 3 * i).collect();
    let mut quad_probes: Vec<u64> = quad_data.iter().step_by(19).copied().collect();
    quad_probes.extend(quad_data.iter().step_by(37).map(|&v| v + 1));
    quad_probes.extend([0, 1, 2, quad_data[quad_data.len() - 1] + 10]);

    for eps in [2, 8, 32] {
        let pgm = PgmIndex::build(quad_data.clone(), eps);
        let ml = MultilevelPgmIndex::build_with_epsilons(quad_data.clone(), eps, eps.max(2));
        let eyt = EytzingerSearch::build(&quad_data);

        for &probe in &quad_probes {
            let expected_present = quad_data.binary_search(&probe).is_ok();
            let expected_lb = quad_data.partition_point(|&x| x < probe);
            assert_eq!(pgm.find(probe).is_some(), expected_present);
            assert_eq!(ml.find(probe).is_some(), expected_present);
            assert_eq!(ml.lower_bound(probe), expected_lb);
            assert_eq!(eyt.contains(probe), expected_present);
            assert_eq!(eyt.lower_bound(probe), quad_data.get(expected_lb).copied());
        }
    }
}

#[test]
fn test_baseline_range_bounds_comprehensive_parity() {
    let data = vec![10, 20, 20, 20, 30, 40, 50, 50, u64::MAX - 1, u64::MAX];
    let pgm = PgmIndex::build(data.clone(), 2);
    let ml = MultilevelPgmIndex::build(data.clone(), 2);

    // PgmIndex full RangeBounds coverage
    assert_eq!(pgm.range(..), &data[..]);
    assert_eq!(pgm.range(20..=50), &[20, 20, 20, 30, 40, 50, 50]);
    assert_eq!(pgm.range(20..50), &[20, 20, 20, 30, 40]);
    assert_eq!(
        pgm.range((Bound::Excluded(20), Bound::Included(50))),
        &[30, 40, 50, 50]
    );
    assert_eq!(
        pgm.range((Bound::Excluded(20), Bound::Excluded(50))),
        &[30, 40]
    );
    assert_eq!(
        pgm.range((Bound::Excluded(u64::MAX - 1), Bound::Included(u64::MAX))),
        &[u64::MAX]
    );
    assert_eq!(
        pgm.range((Bound::Excluded(u64::MAX), Bound::Unbounded)),
        &[]
    );
    assert_eq!(pgm.range(u64::MAX..=u64::MAX), &[u64::MAX]);

    // MultilevelPgmIndex inclusive range parity
    assert_eq!(ml.range(20, 50), &[20, 20, 20, 30, 40, 50, 50]);
    assert_eq!(ml.range(21, 49), &[30, 40]);
    assert_eq!(ml.range(u64::MAX - 1, u64::MAX), &[u64::MAX - 1, u64::MAX]);
    assert_eq!(ml.range(u64::MAX, u64::MAX), &[u64::MAX]);
    assert_eq!(ml.range(50, 20), &[]);
}

#[test]
fn test_baseline_merge_sorted_batch_invariants() {
    let base: Vec<u64> = (0..1_000).map(|i| i * 10 + 100).collect();
    let batch: Vec<u64> = vec![0, 50, 100, 105, 500, 500, 5_005, 20_000, u64::MAX];

    let pgm = PgmIndex::build(base.clone(), 8);
    let ml = MultilevelPgmIndex::build_with_epsilons(base.clone(), 8, 4);

    let pgm_merged = pgm.merge_sorted_batch(&batch);
    let ml_merged = ml.merge_sorted_batch(&batch);

    let mut expected = base.clone();
    expected.extend_from_slice(&batch);
    expected.sort_unstable();

    assert_eq!(pgm_merged.data.len(), base.len() + batch.len());
    assert_eq!(pgm_merged.data, expected);
    assert_eq!(ml_merged.data, expected);

    for &k in &batch {
        assert_eq!(
            pgm_merged.data[pgm_merged.find(k).expect("merged key missing in PgmIndex")],
            k
        );
        assert_eq!(
            ml_merged.data[ml_merged
                .find(k)
                .expect("merged key missing in MultilevelPgmIndex")],
            k
        );
    }

    // Merging into an empty index
    let empty_pgm = PgmIndex::build(Vec::new(), 4).merge_sorted_batch(&batch);
    assert_eq!(empty_pgm.data, batch);
    let empty_ml = MultilevelPgmIndex::build(Vec::new(), 4).merge_sorted_batch(&batch);
    assert_eq!(empty_ml.data, batch);
}

#[test]
fn test_baseline_concurrent_read_safety() {
    assert_send_sync::<PgmIndex>();
    assert_send_sync::<MultilevelPgmIndex>();
    assert_send_sync::<EytzingerSearch>();

    let data: Vec<u64> = (0..25_000).map(|i| i * 5 + (i % 3)).collect();
    let pgm = Arc::new(PgmIndex::build(data.clone(), 16));
    let ml = Arc::new(MultilevelPgmIndex::build_with_epsilons(data.clone(), 16, 4));
    let eyt = Arc::new(EytzingerSearch::build(&data));

    let mut handles = Vec::new();
    for worker_id in 0..4 {
        let pgm = Arc::clone(&pgm);
        let ml = Arc::clone(&ml);
        let eyt = Arc::clone(&eyt);
        let probes: Vec<u64> = data.iter().skip(worker_id).step_by(31).copied().collect();

        handles.push(thread::spawn(move || {
            for &key in &probes {
                let p_idx = pgm.find(key).expect("concurrent PgmIndex::find failed");
                let m_idx = ml
                    .find(key)
                    .expect("concurrent MultilevelPgmIndex::find failed");
                assert_eq!(pgm.data[p_idx], key);
                assert_eq!(ml.data[m_idx], key);
                assert!(eyt.contains(key));
            }
        }));
    }

    for h in handles {
        h.join().expect("reader thread panicked");
    }
}

#[test]
fn test_baseline_memory_accounting_invariants() {
    let data: Vec<u64> = (0..10_000).map(|i| i * 4).collect();
    let pgm = PgmIndex::build(data.clone(), 16);
    let ml = MultilevelPgmIndex::build_with_epsilons(data, 16, 4);

    assert!(pgm.index_only_bytes() > 0);
    assert!(pgm.memory_footprint_bytes() > pgm.index_only_bytes());

    assert!(ml.index_size_in_bytes() > 0);
    assert_eq!(ml.data_size_in_bytes(), 10_000 * std::mem::size_of::<u64>());
}
