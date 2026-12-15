use learned_index_lab::{AdaptiveConfig, AdaptiveError, AdaptivePgmIndex};

#[test]
#[ignore = "TDD: implemented in PR 6"]
fn test_adaptive_epsilon_security_invalid_configs_rejected() {
    let data = vec![10, 20, 30, 40, 50];

    let zero_min = AdaptiveConfig {
        min_epsilon: 0,
        max_epsilon: 32,
        memory_budget_bytes: None,
        curvature_threshold: 0.5,
    };
    assert_eq!(
        AdaptivePgmIndex::build(data.clone(), zero_min).unwrap_err(),
        AdaptiveError::ZeroMinEpsilon
    );

    let inverted = AdaptiveConfig {
        min_epsilon: 32,
        max_epsilon: 8,
        memory_budget_bytes: None,
        curvature_threshold: 0.5,
    };
    assert_eq!(
        AdaptivePgmIndex::build(data.clone(), inverted).unwrap_err(),
        AdaptiveError::InvalidEpsilonRange { min: 32, max: 8 }
    );

    for bad_thresh in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.1] {
        let cfg = AdaptiveConfig {
            min_epsilon: 4,
            max_epsilon: 32,
            memory_budget_bytes: None,
            curvature_threshold: bad_thresh,
        };
        assert_eq!(
            AdaptivePgmIndex::build(data.clone(), cfg).unwrap_err(),
            AdaptiveError::InvalidCurvatureThreshold
        );
    }
}

#[test]
#[ignore = "TDD: implemented in PR 6"]
fn test_adaptive_epsilon_mixed_curvature_parity_and_budget() {
    // Region 1: perfectly linear; Region 2: strongly curved quadratic + step gaps
    let mut data = Vec::with_capacity(6_000);
    for i in 0..3_000u64 {
        data.push(i * 10);
    }
    let base = *data.last().unwrap() + 10;
    for i in 0..3_000u64 {
        data.push(base + i * i + (i % 17) * 5);
    }
    data.sort_unstable();

    let budget = 8_192usize;
    let cfg = AdaptiveConfig {
        min_epsilon: 4,
        max_epsilon: 64,
        memory_budget_bytes: Some(budget),
        curvature_threshold: 0.25,
    };

    let idx = AdaptivePgmIndex::build(data.clone(), cfg).expect("adaptive build should succeed");
    let report = idx.pareto_report();
    assert_eq!(report.num_keys, data.len());
    assert!(report.min_epsilon_used >= cfg.min_epsilon);
    assert!(report.max_epsilon_used <= cfg.max_epsilon);
    assert!(
        idx.metadata_bytes() <= budget || report.max_epsilon_used == cfg.max_epsilon,
        "memory budget must be honored or bounded by max_epsilon"
    );

    // Exact parity on present and absent keys
    for &k in data.iter().step_by(17) {
        let found = idx.find(k).expect("key must be found");
        assert_eq!(data[found], k);
        assert_eq!(idx.lower_bound(k), data.partition_point(|&x| x < k));
        let absent = k.saturating_add(1);
        assert_eq!(
            idx.lower_bound(absent),
            data.partition_point(|&x| x < absent)
        );
    }
    assert_eq!(idx.range(data[100]..=data[150]), &data[100..=150]);
}
