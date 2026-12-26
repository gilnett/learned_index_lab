# Statistical Benchmarks & Comparative Analysis (v0.5.0)

This document presents reproducible 10-run statistical results across 5 search paradigms:
1. `std::collections::BTreeMap`: Rust standard library pointer-based dynamic search tree.
2. `Flat slice::binary_search`: In-situ contiguous sorted slice binary search.
3. `EytzingerSearch`: 1-based complete binary tree array layout with branchless traversal.
4. `PgmIndex`: Piecewise Geometric Model learned index with SIMD/branchless local corridor search.
5. `MultilevelPgmIndex`: Hierarchical recursive PGM-Index with $O(h \cdot \log \epsilon)$ descent.

---

## Benchmark Methodology

- **Hardware & Build**: x86_64 Windows, Rust `--release` mode (AVX2 runtime dispatch active for `PgmIndex` and `MultilevelPgmIndex`).
- **Dataset Size**: `1,000,000` keys (`u64`, `7.629 MiB` raw contiguous buffer).
- **Queries**: `100,000` lookups per run (`50%` hits, `50%` internal misses within $[k_0, k_{N-1}]$).
- **Workload Distributions (7 suites)**:
  - Synthetic profiles: Dense Sequential Time-Series ($\epsilon = 32$), Uniform Sparse Random ($\epsilon = 16$), Heavy-Tailed Lognormal ($\epsilon = 16$).
  - SOSD-inspired synthetic profiles (`src/bench/dataset.rs`): OpenStreetMap Cell IDs (`osm`, $\epsilon = 16$), Wikipedia Timestamps (`wiki`, $\epsilon = 32$), Book ISBNs (`books`, $\epsilon = 16$), Amazon Book Sales (`amzn`, $\epsilon = 16$). External binary SOSD files are supported via `--sosd-file <PATH>` (`MmapKeys`).
- **Repetitions**: `10` isolated runs per target per suite (`70` independent runs per target overall).
- **Cache Isolation**: `32 MiB` cache eviction barrier (`clear_cpu_cache()`) executed before each build and lookup phase.
- **Speed Ratio Definition**: `BTreeMap Mean Total Latency / Target Mean Total Latency`.
- **Reproducibility Command**: `cargo run --release -- --runs 10`.

---

## Memory Model Distinction: Metadata vs. Total Resident Memory

All memory values are reported in IEC `MiB` (`1 MiB = 1,048,576 bytes`) with 3 decimal places.

| Structure | Raw Data Buffer (MiB) | Index Metadata Min (MiB) | Index Metadata Max (MiB) | Total Memory Min (MiB) | Total Memory Max (MiB) | Mutation Model |
| :--- | ---: | ---: | ---: | ---: | ---: | :--- |
| Flat Slice | 7.629 | 0.000 | 0.000 | 7.629 | 7.629 | Read-only |
| Eytzinger | 7.629 | 7.629 | 7.629 | 15.259 | 15.259 | Read-only (rebuild) |
| PgmIndex | 7.629 | 0.003 | 1.500 | 7.632 | 9.129 | Batch merge $O(N + M)$ |
| MultilevelPgmIndex | 7.629 | 0.002 | 1.320 | 7.631 | 8.949 | Batch merge $O(N + M)$ |
| BTreeMap | 0.000 | 45.776 | 45.776 | 45.776 | 45.776 | Dynamic in-place $O(\log N)$ |

`BTreeMap` embeds keys directly inside heap-allocated B-Tree nodes (`45.776 MiB` total). `PgmIndex` and `MultilevelPgmIndex` index an external or owned sorted slice (`7.629 MiB`), so total resident memory is `7.629 MiB` plus metadata.

---

## Detailed Results by Distribution (10 Runs per Target)

### 1. Dense Sequential Time-Series ($\epsilon = 32$)

Segments: `PgmIndex = 93`, `MultilevelPgmIndex = 94`.

| Target | Build Time (ms) | Hit Latency (ns) | Miss Latency (ns) | Lower Bound (ns) | Index Metadata (MiB) | Mean Total Latency (ns) | Speed Ratio vs BTreeMap |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| BTreeMap | 72.65 | 286.9 | 324.5 | 311.5 | 45.776 | 307.6 | 1.00x |
| Flat Slice | 0.00 | 183.5 | 174.6 | 197.7 | 0.000 | 185.3 | 1.66x |
| Eytzinger | 5.46 | 139.8 | 131.9 | 138.7 | 7.629 | 136.8 | 2.25x |
| PGM-Index | 6.69 | 122.0 | 107.3 | 160.3 | 0.003 | 129.9 | 2.37x |
| Multilevel PGM | 6.70 | 167.1 | 154.7 | 253.1 | 0.002 | 191.7 | 1.60x |

The nearly linear CDF fits into 93 segments (`0.003 MiB`), keeping the segment array within L1 cache.

---

### 2. Uniform Sparse Random Keys ($\epsilon = 16$)

Segments: `PgmIndex = 1,416`, `MultilevelPgmIndex = 1,417`.

| Target | Build Time (ms) | Hit Latency (ns) | Miss Latency (ns) | Lower Bound (ns) | Index Metadata (MiB) | Mean Total Latency (ns) | Speed Ratio vs BTreeMap |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| BTreeMap | 67.90 | 245.2 | 254.3 | 248.0 | 45.776 | 249.2 | 1.00x |
| Flat Slice | 0.00 | 180.5 | 175.1 | 172.9 | 0.000 | 176.2 | 1.41x |
| Eytzinger | 5.78 | 130.8 | 125.8 | 129.0 | 7.629 | 128.5 | 1.94x |
| PGM-Index | 7.33 | 125.5 | 117.2 | 141.4 | 0.047 | 128.0 | 1.95x |
| Multilevel PGM | 7.24 | 139.1 | 138.5 | 191.3 | 0.032 | 156.3 | 1.59x |

`PGM-Index` (`128.0 ns`) and `Eytzinger` (`128.5 ns`) record nearly identical mean total latency on uniform random keys.

---

### 3. Heavy-Tailed Lognormal Distribution ($\epsilon = 16$)

Segments: `PgmIndex = 475`, `MultilevelPgmIndex = 478`.

| Target | Build Time (ms) | Hit Latency (ns) | Miss Latency (ns) | Lower Bound (ns) | Index Metadata (MiB) | Mean Total Latency (ns) | Speed Ratio vs BTreeMap |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| BTreeMap | 73.79 | 299.4 | 312.8 | 336.4 | 45.776 | 316.2 | 1.00x |
| Flat Slice | 0.00 | 235.9 | 225.1 | 229.3 | 0.000 | 230.1 | 1.37x |
| Eytzinger | 6.19 | 201.3 | 164.6 | 160.8 | 7.629 | 175.5 | 1.80x |
| PGM-Index | 6.43 | 165.2 | 155.8 | 175.1 | 0.012 | 165.4 | 1.91x |
| Multilevel PGM | 6.55 | 169.9 | 181.8 | 261.2 | 0.010 | 204.3 | 1.55x |

Streaming PLA compresses the lognormal curve into 475 segments (`0.012 MiB`). `Eytzinger` records lower `lower_bound` latency (`160.8 ns` vs `175.1 ns`).

---

### 4. SOSD OpenStreetMap Profile (`osm`, $\epsilon = 16$)

Segments: `PgmIndex = 4,145`, `MultilevelPgmIndex = 4,151`.

| Target | Build Time (ms) | Hit Latency (ns) | Miss Latency (ns) | Lower Bound (ns) | Index Metadata (MiB) | Mean Total Latency (ns) | Speed Ratio vs BTreeMap |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| BTreeMap | 73.51 | 289.8 | 301.3 | 303.5 | 45.776 | 298.2 | 1.00x |
| Flat Slice | 0.00 | 191.6 | 199.2 | 185.7 | 0.000 | 192.2 | 1.55x |
| Eytzinger | 5.65 | 165.8 | 167.8 | 163.9 | 7.629 | 165.8 | 1.80x |
| PGM-Index | 6.21 | 171.0 | 156.6 | 177.1 | 0.188 | 168.2 | 1.77x |
| Multilevel PGM | 5.97 | 164.2 | 165.9 | 214.1 | 0.095 | 181.4 | 1.64x |

`Eytzinger` (`165.8 ns`) and `PGM-Index` (`168.2 ns`) perform closely on clustered spatial keys.

---

### 5. SOSD Wikipedia Timestamps Profile (`wiki`, $\epsilon = 32$)

Segments: `PgmIndex = 6,593`, `MultilevelPgmIndex = 6,595`.

| Target | Build Time (ms) | Hit Latency (ns) | Miss Latency (ns) | Lower Bound (ns) | Index Metadata (MiB) | Mean Total Latency (ns) | Speed Ratio vs BTreeMap |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| BTreeMap | 38.51 | 131.1 | 128.9 | 131.9 | 45.776 | 130.6 | 1.00x |
| Flat Slice | 0.00 | 251.2 | 236.0 | 267.2 | 0.000 | 251.5 | 0.52x |
| Eytzinger | 5.97 | 185.7 | 166.8 | 169.2 | 7.629 | 173.9 | 0.75x |
| PGM-Index | 5.51 | 154.5 | 170.0 | 193.3 | 0.188 | 172.6 | 0.76x |
| Multilevel PGM | 5.93 | 174.7 | 217.3 | 246.2 | 0.149 | 212.7 | 0.61x |

Micro-bursts and duplicate plateaus increase segment count to 6,593, making `BTreeMap` faster (`130.6 ns`) than both `PGM-Index` (`172.6 ns`) and `Eytzinger` (`173.9 ns`).

---

### 6. SOSD Books Profile (`books`, $\epsilon = 16$)

Segments: `PgmIndex = 55,167`, `MultilevelPgmIndex = 57,652`.

| Target | Build Time (ms) | Hit Latency (ns) | Miss Latency (ns) | Lower Bound (ns) | Index Metadata (MiB) | Mean Total Latency (ns) | Speed Ratio vs BTreeMap |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| BTreeMap | 12.46 | 41.7 | 29.6 | 47.8 | 45.776 | 39.7 | 1.00x |
| Flat Slice | 0.00 | 73.8 | 28.2 | 87.9 | 0.000 | 63.3 | 0.63x |
| Eytzinger | 6.03 | 79.3 | 37.2 | 101.0 | 7.629 | 72.5 | 0.55x |
| PGM-Index | 3.53 | 88.4 | 68.6 | 293.6 | 1.500 | 150.2 | 0.26x |
| Multilevel PGM | 3.89 | 128.4 | 101.6 | 209.8 | 1.320 | 146.6 | 0.27x |

Extreme Pareto steps generate 55,167 segments (`1.500 MiB`), pushing the segment table into L2/L3 cache. `BTreeMap` (`39.7 ns`) and `Flat Slice` (`63.3 ns`) outperform linear models on this distribution.

---

### 7. SOSD Amazon Profile (`amzn`, $\epsilon = 16$)

Segments: `PgmIndex = 2,002`, `MultilevelPgmIndex = 2,004`.

| Target | Build Time (ms) | Hit Latency (ns) | Miss Latency (ns) | Lower Bound (ns) | Index Metadata (MiB) | Mean Total Latency (ns) | Speed Ratio vs BTreeMap |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| BTreeMap | 70.92 | 286.7 | 299.4 | 295.8 | 45.776 | 293.9 | 1.00x |
| Flat Slice | 0.00 | 201.9 | 196.5 | 188.7 | 0.000 | 195.7 | 1.50x |
| Eytzinger | 5.41 | 146.0 | 120.9 | 123.5 | 7.629 | 130.1 | 2.26x |
| PGM-Index | 6.07 | 144.3 | 145.0 | 169.2 | 0.047 | 152.8 | 1.92x |
| Multilevel PGM | 6.49 | 171.1 | 174.3 | 268.9 | 0.046 | 204.8 | 1.44x |

`Eytzinger` (`130.1 ns`) records the lowest mean total latency on the stepped `amzn` profile, while `PGM-Index` uses `0.047 MiB` of index metadata.

---

## Consolidated 70-Run Grand Summary (All 7 Suites)

| Target | Build Time (ms) | Hit Latency (ns) | Miss Latency (ns) | Lower Bound (ns) | Index Metadata (MiB) | Mean Total Latency (ns) | Speed Ratio vs BTreeMap | Total Memory (MiB) |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| BTreeMap | 58.54 | 225.8 | 235.8 | 239.3 | 45.776 | 233.6 | 1.00x | 45.776 |
| Flat Slice | 0.00 | 188.3 | 176.4 | 189.9 | 0.000 | 184.9 | 1.26x | 7.629 |
| Eytzinger | 5.79 | 149.8 | 130.7 | 140.9 | 7.629 | 140.5 | 1.66x | 15.259 |
| PGM-Index | 5.97 | 138.7 | 131.5 | 187.2 | 0.283 | 152.5 | 1.53x | 7.912 |
| Multilevel PGM | 6.11 | 159.2 | 162.0 | 234.9 | 0.236 | 185.4 | 1.26x | 7.865 |

---

## Zipfian Skewed Query Workloads (10 Runs, `--query-dist zipf --zipf-skew 1.2`)

### Dense Time-Series (`--suite dense --query-dist zipf --zipf-skew 1.2 --runs 10`)

| Target | Build Time (ms) | Hit Latency (ns) | Miss Latency (ns) | Lower Bound (ns) | Index Metadata (MiB) | Mean Total Latency (ns) | Speed Ratio vs BTreeMap |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| BTreeMap | 74.55 | 128.8 | 319.5 | 134.7 | 45.776 | 194.3 | 1.00x |
| Flat Slice | 0.00 | 106.8 | 183.7 | 97.7 | 0.000 | 129.4 | 1.50x |
| Eytzinger | 5.78 | 103.2 | 164.6 | 100.4 | 7.629 | 122.7 | 1.58x |
| PGM-Index | 6.79 | 82.9 | 136.3 | 97.2 | 0.003 | 105.5 | 1.84x |
| Multilevel PGM | 6.92 | 102.1 | 157.7 | 119.9 | 0.002 | 126.6 | 1.54x |

### SOSD Books (`--suite books --query-dist zipf --zipf-skew 1.2 --runs 10`)

| Target | Build Time (ms) | Hit Latency (ns) | Miss Latency (ns) | Lower Bound (ns) | Index Metadata (MiB) | Mean Total Latency (ns) | Speed Ratio vs BTreeMap |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| BTreeMap | 11.90 | 16.0 | 29.7 | 19.5 | 45.776 | 21.7 | 1.00x |
| Flat Slice | 0.00 | 48.2 | 28.1 | 46.4 | 0.000 | 40.9 | 0.53x |
| Eytzinger | 5.82 | 58.1 | 33.8 | 58.5 | 7.629 | 50.1 | 0.43x |
| PGM-Index | 3.64 | 60.5 | 66.6 | 70.9 | 1.500 | 66.0 | 0.33x |
| Multilevel PGM | 3.69 | 102.6 | 103.8 | 69.9 | 1.320 | 92.1 | 0.24x |

---

## Batch Ingestion & Zero-Copy `mmap` Measurements

### Batch Ingestion (10 Runs, `1,000,000` Base Keys + `100,000` Sorted Batch Keys, $\epsilon = 16$)

Command: `cargo run --release -- --batch --batch-size 100000` (averaged over 10 consecutive runs).

| Target | Mean Batch Duration (ms) | Mean Throughput (keys/s) | Resulting Segments |
| :--- | ---: | ---: | ---: |
| BTreeMap (in-place) | 12.20 | 8,209,514 | N/A |
| PGM (merge + streaming) | 7.29 | 13,739,277 | 428 |
| Multilevel PGM (merge) | 7.12 | 14,082,042 | 429 |

### Zero-Copy `mmap` SOSD Loader (`--sosd-file`)

On a `1,000,000`-key linear binary SOSD file (`7.629 MiB` payload + `8 B` header), `MmapKeys::open` + `BorrowedPgmIndex::build(&mapped, 16)` completed in `3.81 ms` (`1` segment) without copying the `u64` array onto the heap.

---

## Objective Findings

1. **No single structure leads across all workloads**: `PGM-Index` leads on smooth/linear distributions (`129.9 ns` on Dense, `105.5 ns` on Zipf Dense), `BTreeMap` leads on heavy-tailed Pareto and bursty distributions (`39.7 ns` on Books, `21.7 ns` on Zipf Books, `130.6 ns` on Wiki-TS), and `Eytzinger` records the lowest 70-run consolidated mean latency (`140.5 ns`).
2. **Total memory vs. metadata**: `PGM-Index` averages `0.283 MiB` of index metadata vs `45.776 MiB` for `BTreeMap`, but retaining the `7.629 MiB` raw key buffer yields a total resident memory of `7.912 MiB` (`5.79x` smaller than `BTreeMap`).
3. **Multilevel crossover point**: At $N = 10^6$, `MultilevelPgmIndex` (`185.4 ns`) carries higher descent overhead than single-level `PgmIndex` (`152.5 ns`). Recursive indexing targets larger datasets ($N > 10^7$) where flat segment tables exceed L3 cache capacity.

---

## Academic References

- **SOSD Benchmark Suite**: Marcus, R., Kipf, A., van Renen, A., Tatarakis, M., Sheng, C., & Kraska, T. (2020). *"SOSD: A Benchmark for Learned Indexes"*. VLDB / [arXiv:1908.07009](https://arxiv.org/abs/1908.07009) · [GitHub learnedsystems/SOSD](https://github.com/learnedsystems/SOSD)
- **PGM-Index**: Ferragina, P., & Vinciguerra, G. (2020). *"The PGM-index: a fully-dynamic compressed learned index with provable worst-case bounds"*. PVLDB 13(8): 1162–1175 · [PVLDB PDF](https://www.vldb.org/pvldb/vol13/p1162-ferragina.pdf) · [arXiv:1910.06169](https://arxiv.org/abs/1910.06169)
- **Eytzinger Layout**: Khuong, P.-V., & Morin, P. (2017). *"Array Layouts for Comparison-Based Searching"*. ACM JEA 22: 1–39 · [arXiv:1509.05053](https://arxiv.org/abs/1509.05053)
- **Bourbon (LSM-Tree Learned Index)**: Dai, Y., Xu, Y., Ganesan, A., Alagappan, R., Kroth, B., Arpaci-Dusseau, A., & Arpaci-Dusseau, R. (2020). *"From WiscKey to Bourbon: A Learned Index for Log-Structured Merge Trees"*. [USENIX OSDI 2020](https://www.usenix.org/conference/osdi20/presentation/dai)
- **PLEX (Self-Tuning Learned Indexes)**: Stoian, M., Kipf, A., Marcus, R., & Kraska, T. (2021). *"PLEX: Towards Practical Learned Indexing"*. [arXiv:2108.05117](https://arxiv.org/abs/2108.05117)
