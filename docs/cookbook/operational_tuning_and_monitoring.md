# Recipe 5: Operational Tuning, Monitoring & Production Checklist

This recipe provides concrete rules for tuning \\(\varepsilon\\) against hardware cache lines, monitoring segment degradation in production, and selecting the optimal index architecture.

---

## 1. Hardware Cache-Line Alignment for ε

On x86_64 and ARM64 architectures, CPU cache lines are 64 bytes wide (storing exactly eight 64-bit `u64` keys).

The local search window size is \\(2\varepsilon + 1\\) keys. Choosing \\(\varepsilon\\) as a multiple of 8 aligns the search window to physical cache lines:

| \\(\varepsilon\\) | Window Keys (\\(2\varepsilon + 1\\)) | Window Size (B) | Aligned 64 B Lines | Worst-Case Unaligned 64 B Lines | Cache Tier |
| :---: | ---: | ---: | ---: | ---: | :--- |
| 8 | 17 | 136 | 3 | 4 | L1 Data Cache |
| 16 | 33 | 264 | 5 | 6 | L1 / L2 Cache |
| 32 | 65 | 520 | 9 | 10 | L2 Cache |
| 64 | 129 | 1,032 | 17 | 18 | L2 / L3 Cache |

---

## 2. Key Metrics & Alerting Thresholds

When operating learned indexes in production storage layers, track these runtime metrics:

```mermaid
flowchart TD
    Build["PgmIndex::build()"] --> Metric1["Compression Ratio: N / S"]
    Metric1 --> Check{"N / S >= 50?"}
    Check -->|"Yes (Healthy)"| Healthy["Optimal Linear Fit: L1/L2 Residency"]
    Check -->|"No (Degraded)"| Degraded["High Distribution Curvature / Noise"]
    Degraded --> Action["Action: Increase ε or switch to Multilevel / Eytzinger"]
```

### Health Metrics Reference

| Metric | API Call | Interpretation | Recommended Action |
| :--- | :--- | :--- | :--- |
| Compression Ratio | `pgm.compression_ratio()` | Average keys per linear segment (`N / S`) | Increase \\(\varepsilon\\) or evaluate `BTreeMap` / `EytzingerSearch` if `N / S` drops low |
| Index Metadata Size | `pgm.metadata_bytes()` | Metadata bytes excluding raw key buffer | Switch to `MultilevelPgmIndex` or `AdaptivePgmIndex` with `memory_budget_bytes` |
| Lookup Latency | Application histogram | Compare against baseline on target distribution | Measure with `cargo run --release -- --runs 10` on representative data |

---

## 3. Production Deployment Checklist

Before deploying learned index pipelines to production, verify each invariant:

- [ ] **Input Sortedness Guarantee**: Data buffer is validated with `slice.windows(2).all(|w| w[0] <= w[1])` prior to index construction.
- [ ] **Zero-Drop Compaction**: In LSM compactions, 2-way merges verify that total key count matches `initial_len + batch_len`.
- [ ] **Thread-Safe Architecture**: Shared query indexes are wrapped in `Arc` without surrounding mutexes on query hot paths.
- [ ] **Duplicate Key Plateau Bounding**: Datasets with high frequencies of identical keys are protected by the \\(\Delta x = 0\\) absorption mechanics.
- [ ] **Memory Ceiling Verification**: Ensure auxiliary buffer allocation during double-buffered compaction does not exceed host RAM capacity.
