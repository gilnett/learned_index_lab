# Learned Index Comparative Landscape & SOTA Analysis

Learned index structures replace or augment pointer-based hierarchical search trees by framing indexing as a cumulative distribution function (CDF) regression problem. Since the seminal proposal by Kraska et al. (2018), multiple distinct architectures have emerged, each navigating different microarchitectural trade-offs between theoretical guarantees, build speed, update mutability, and hardware cache alignment.

This document provides a comparative analysis of the primary learned and classical index designs.

---

## 1. High-Level Taxonomy Matrix

| Architecture | Seminal Publication | Model Representation | Lookup Complexity | Space Bound Guarantee | In-Place Write Support |
|:---|:---|:---|:---|:---|:---|
| **Classical B+Tree / `BTreeMap`** | Bayer & McCreight (1972); Comer (1979) | Multi-way pointer/node hierarchy | O(log_B N) | Worst-case 50% storage utilization | Fully dynamic (O(log_B N) rebalancing) |
| **RMI (Recursive Model Index)** | Kraska et al. (SIGMOD 2018) | Multi-stage staged regressions (Linear / Neural / Splines) | Variable / Empirical bounds | Heuristic (no formal worst-case bound) | Read-only (full retrain needed) |
| **FITing-Tree** | Galakatos et al. (SIGMOD 2019) | Piecewise linear segments indexed by classical B+Tree | O(log S + log ε) | Heuristic PLA bound | Dynamic via buffer / leaf shifts |
| **PGM-Index** | Ferragina & Vinciguerra (PVLDB 2020) | Optimal streaming PLA indexed recursively | O(h · log ε) or O(log S + log ε) | Provably optimal segment count for fixed ε | Read-heavy / Batch merge (O(N + M)) |
| **RadixSpline** | Kipf et al. (aiDM 2020) | Top radix lookup table + linear spline points | O(1 + log ε) | Bounded by spline points + 2^r radix table | Read-only (single-pass build) |
| **ALEX** | Ding et al. (SIGMOD 2020) | Adaptive gapped array nodes + linear models | O(log N) expected | Heuristic (subject to gap fragmentation) | Fully dynamic (in-node shifts & splits) |

---

## 2. Structural & Microarchitectural Profiles

### Classical B+Tree (`std::collections::BTreeMap`)
* **Core Philosophy**: Partition keys into fixed-size node pages connected by pointers. Rust's standard library implementation packs up to 11 keys and 12 children per internal node to optimize L1/L2 cache-line filling.
* **Hardware Profile**: Sequential node traversal across heap pages induces repeated pointer dereferences and cache misses when the tree exceeds the CPU cache hierarchy.
* **Key Advantage**: Distribution-agnostic robustness. Delivers predictable \\(O(\log N)\\) performance regardless of non-linear plateaus, extreme Pareto skew, or adversarial patterns. Unmatched support for concurrent writes via page-level latch crabbing.
* **Primary Bottleneck**: Index metadata footprint (\\(15\%\text{–}30\%\\) of total storage) and lack of arithmetic rank interpolation.

### RMI (Recursive Model Index)
* **Core Philosophy**: A directed acyclic graph of models organized in layers (typically 2 to 3 stages). The root model maps an input key to a child model in layer 1, which progressively narrows the prediction corridor until the leaf model estimates the exact array offset.
* **Hardware Profile**: Very fast arithmetic execution when models fit in CPU registers and L1 cache. Often executes in sub-10ns when simple linear or polynomial models are used.
* **Key Advantage**: Ultra-low lookup latency on smooth, continuous, and predictable distributions (e.g. uniform or Gaussian).
* **Primary Bottleneck**: Non-deterministic worst-case bounds. If an irregular key cluster diverges from the regression, the local search window can expand significantly, degrading to linear scan or wide binary search. High training overhead and lack of in-place mutation.

### RadixSpline
* **Core Philosophy**: Fits a greedy linear spline with error bound \\(\varepsilon\\) during a single sequential scan, and layers a direct radix lookup table indexing the top \\(r\\) bits of spline segment keys.
* **Hardware Profile**: The top radix lookup operates in \\(O(1)\\) with a single array indexation, eliminating binary search over spline anchors. The remaining window is verified with binary search within the bounded corridor \\([-\varepsilon, +\varepsilon]\\).
* **Key Advantage**: Extremely fast single-pass build time with integer-only radix indexing. Predictable flat memory layout.
* **Primary Bottleneck**: Radix sensitivity. Highly skewed keys sharing identical leading bit patterns degrade the radix table's selectivity, forcing larger spline intervals or excessive radix table memory allocation (\\(2^r \times \text{pointer size}\\)).

### ALEX (Adaptive Learned Index)
* **Core Philosophy**: Blends learned linear models with gapped arrays inside dynamic tree nodes. Models predict target slots within gapped memory buffers, absorbing incoming insertions without immediate structural shifts.
* **Hardware Profile**: High cache locality for in-memory read-write workloads. When gaps fill, nodes split or expand dynamically.
* **Key Advantage**: Efficient dynamic insertions and updates within an in-memory learned architecture, outperforming B+Trees on mixed read/write workloads under gentle distributions.
* **Primary Bottleneck**: Memory fragmentation caused by vacant gap slots. Degrades under non-uniform insertion bursts, triggering costly node expansions and structural rebalancing.

### PGM-Index (`learned_index_lab`)
* **Core Philosophy**: Uses optimal streaming piecewise linear approximation (PLA) to compute the minimal number of segments \\(S\\) covering \\(N\\) keys within a deterministic vertical error corridor \\(\pm \varepsilon\\). The resulting segment anchors can themselves be indexed recursively.
* **Hardware Profile**: Each segment is represented by a 24-byte struct (`key: u64`, `slope: f64`, `intercept: f64`). Local search executes within a bounded slice (\\(2\varepsilon + 1\\) keys) using SIMD (AVX2/NEON) or branchless scans.
* **Key Advantage**: Provable worst-case guarantees for both lookup time (\\(O(\log S + \log \varepsilon)\\)) and segment count optimality (Ferragina & Vinciguerra, 2020), with low metadata overhead (`0.003 MiB` to `1.500 MiB` per million keys across tested workloads vs `45.776 MiB` total for `BTreeMap`).
* **Primary Bottleneck**: Immutable base data array. Dynamic writes require out-of-place LSM-tree buffering (`ConcurrentPgmIndex`) or two-way batch merges (\\(O(N + M)\\)). Slower than `BTreeMap` on heavy-tailed Pareto distributions (e.g. SOSD Books) where non-linear steps increase segment counts.

---

## 3. Detailed Trade-off Matrix

| Metric / Dimension | B+Tree / `BTreeMap` | RMI | ALEX | RadixSpline | PGM-Index |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Deterministic Error Bound | Exact page boundaries | No (heuristic fallback) | No (gapped offsets) | Yes (\\(\pm \varepsilon\\)) | Yes (\\(\pm \varepsilon\\) provable) |
| Segment Count Optimality | N/A | Heuristic | Heuristic | Greedy heuristic | Provably optimal for fixed \\(\varepsilon\\) |
| Build Time Complexity | \\(O(N \log N)\\) | \\(O(N \cdot \text{epochs})\\) | \\(O(N \log N)\\) | \\(O(N)\\) single pass | \\(O(N)\\) single pass |
| Index Metadata (% of raw data) | 15.0% – 30.0% | 0.1% – 1.0% | 10.0% – 25.0% | 0.1% – 1.0% | 0.04% – 19.7% (workload-dependent) |
| In-Place Insertions | Native (\\(O(\log N)\\)) | Not supported | Native (\\(O(\log N)\\)) | Not supported | Out-of-place LSM buffer / batch merge (\\(O(N + M)\\)) |
| Concurrent Writes | Fine-grained latches | None | Node locks | None | Double-buffered MVCC snapshots (`ConcurrentPgmIndex`) |
| Extreme Skew Resilience | Distribution-agnostic | Sensitive | Moderate | Sensitive to shared prefixes | Sensitive to step discontinuities |
| Primary Hardware Bottleneck | Pointer chasing / DRAM | ALU / model evaluation | Cache & node shifts | Radix table / memory | Segment lookup + local corridor scan |

---

## 4. Workload Decision Guide

Select the indexing structure tailored to workload constraints:

1. **High-Frequency In-Place Updates & Transactions (OLTP)**:
   * **Recommendation**: **Classical B+Tree / `BTreeMap`**.
   * *Reasoning*: Unmatched page-level locking, predictable tree balance, and zero overhead for out-of-order writes.

2. **In-Memory Mixed Read/Write with Regular Key Distributions**:
   * **Recommendation**: **ALEX**.
   * *Reasoning*: Combines learned prediction with gapped array insertion buffers, delivering high write throughput without periodic full rebuilds.

3. **Ultra-Fast Ingestion / Ephemeral Columnar Row Groups**:
   * **Recommendation**: **RadixSpline**.
   * *Reasoning*: Constructing the index requires only a single sequential pass with direct radix table population, ideal for short-lived immutable batches.

4. **Immutable SSTables, Parquet Footers, Memory-Constrained Systems**:
   * **Recommendation**: `PgmIndex` / `SstableBlockIndex` (`learned_index_lab`).
   * *Reasoning*: Low metadata footprint (`0.003 MiB` to `0.283 MiB` mean across tested suites vs `45.776 MiB` total for `BTreeMap`) and deterministic worst-case bounds suit read-heavy immutable storage layers.

5. **Heavy-Tailed, Non-Linear Key Distributions (e.g. Pareto, Power-Law Books)**:
   * **Recommendation**: Classical B+Tree / `BTreeMap` or `EytzingerSearch`.
   * *Reasoning*: In our 10-run SOSD Books benchmark, `BTreeMap` recorded `39.7 ns` mean latency vs `150.2 ns` for `PGM-Index` when severe clustering increases segment counts.

---

## Academic References

* **Kraska, T., Beutel, A., Chi, E. H., Dean, J., & Polyzotis, N. (2018)**: *"The Case for Learned Index Structures"*, ACM SIGMOD, pp. 489–504.
* **Ferragina, P., & Vinciguerra, G. (2020)**: *"The PGM-index: a fully-dynamic compressed learned index with provable worst-case bounds"*, PVLDB 13(8): 1162–1175.
* **Ding, J., Min, D., Yu, H., & Kraska, T. (2020)**: *"ALEX: An Updatable Adaptive Learned Index"*, ACM SIGMOD, pp. 969–984.
* **Kipf, A., Marcus, R., van Renen, A., Stoian, M., Kemper, A., Kraska, T., & Neumann, T. (2020)**: *"RadixSpline: a single-pass learned index"*, aiDM@SIGMOD, pp. 5:1–5:8.
* **Galakatos, A., Markovitch, M., Binnig, C., Fonseca, R., & Kraska, T. (2019)**: *"FITing-Tree: A Data-aware Index Structure"*, ACM SIGMOD, pp. 1189–1206.
* **Bayer, R., & McCreight, E. (1972)**: *"Organization and Maintenance of Large Ordered Indices"*, Acta Informatica 1(3): 173–189.
