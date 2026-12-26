# Learned Index Lab: Modern Search Paradigms in Rust

[![CI](https://github.com/gilnett/learned_index_lab/actions/workflows/ci.yml/badge.svg)](https://github.com/gilnett/learned_index_lab/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/learned_index_lab.svg)](https://crates.io/crates/learned_index_lab)
[![Docs](https://img.shields.io/badge/Docs-mdBook-blue.svg)](https://gilnett.github.io/learned_index_lab/)
[![Docs.rs](https://docs.rs/learned_index_lab/badge.svg)](https://docs.rs/learned_index_lab)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](https://opensource.org/licenses/Apache-2.0)
[![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-gilnett-FFDD00?style=flat&logo=buymeacoffee&logoColor=black)](https://buymeacoffee.com/gilnett)
[![GitHub Sponsors](https://img.shields.io/badge/Sponsor-gilnett-EA4AAA?style=flat&logo=githubsponsors&logoColor=white)](https://github.com/sponsors/gilnett)

A zero-dependency Rust implementation and comparative benchmark suite for **Piecewise Geometric Model (PGM)** learned index structures.

This repository evaluates mathematical function approximations of Empirical Cumulative Distribution Functions (CDFs) against standard pointer trees (`BTreeMap`), contiguous binary search (`slice::binary_search`), and cache-conscious breadth-first search (`EytzingerSearch`).

> [!NOTE]
> **Academic Attribution & Safety Scope**: Learned Indexes were introduced by Kraska et al. (SIGMOD 2018). The PGM-index was formalized by Ferragina and Vinciguerra (PVLDB 2020). The Eytzinger layout was formalized by Khuong and Morin (ACM JEA 2017). SSTable block indexing follows Bourbon (Dai et al., OSDI 2020) and local curvature tuning follows PLEX (Stoian et al., 2021). The core library has zero external crate dependencies; isolated, audited `unsafe` blocks are restricted to optional runtime-dispatched SIMD intrinsics (`src/search.rs`) and OS read-only memory-mapping FFI (`src/mmap.rs`).

---

## Public Index Structures (v0.5.0)

| Structure | Module | Primary Role | Mutability Model |
| :--- | :--- | :--- | :--- |
| `PgmIndex` | `pgm` | Single-level streaming PLA with bounded SIMD/branchless local search | Immutable / 2-way batch merge |
| `MultilevelPgmIndex` | `multilevel` | Recursive segment hierarchy with $O(h \cdot \log \epsilon)$ descent | Immutable / 2-way batch merge |
| `EytzingerSearch` | `eytzinger` | 1-based level-order binary search layout with branchless traversal | Immutable (rebuild required) |
| `MmapKeys` / `BorrowedPgmIndex` | `mmap` | Zero-copy OS memory-mapped SOSD binary loader and borrowed index | Read-only zero-copy |
| `AdaptivePgmIndex` | `adaptive` | Curvature-driven local epsilon tuning with optional memory budget | Immutable |
| `SstableBlockIndex` / `ColumnarBlockIndex` | `sstable` | Versioned CRC32 binary block index codec and columnar zone maps | Read-only zero-copy |
| `ConcurrentPgmIndex` | `concurrent` | MVCC immutable snapshots paired with a double-buffered LSM write buffer | Concurrent insert, delete, compact |

---

## Architectural Comparison (1,000,000 `u64` Keys)

Raw key buffer size for 1,000,000 `u64` values is `7.629 MiB` (`1,000,000 × 8 B`).

| Structure | Layout | Lookup Complexity | Index Metadata Min (MiB) | Index Metadata Max (MiB) | Total Memory Min (MiB) | Total Memory Max (MiB) |
| :--- | :--- | :--- | ---: | ---: | ---: | ---: |
| Flat Slice | Contiguous slice | $O(\log N)$ | 0.000 | 0.000 | 7.629 | 7.629 |
| Eytzinger | 1-based array | $O(\log N)$ | 7.629 | 7.629 | 15.259 | 15.259 |
| PgmIndex | Linear segments | $O(\log S + \log \epsilon)$ | 0.003 | 1.500 | 7.632 | 9.129 |
| MultilevelPgmIndex | Recursive PGM tree | $O(h \cdot \log \epsilon)$ | 0.002 | 1.320 | 7.631 | 8.949 |
| BTreeMap | Heap nodes | $O(\log N)$ | 45.776 | 45.776 | 45.776 | 45.776 |

---

## Benchmark Summary (v0.5.0 Consolidated 70-Run Results)

Measured on x86_64 Windows in `--release` mode across all 7 workload suites (3 synthetic distributions + 4 SOSD-inspired synthetic distribution profiles, 10 isolated runs per target per suite = 70 runs per target, with a 32 MiB cache eviction barrier between phases). Speed Ratio is computed on Mean Total Latency (`BTreeMap / Target`).

| Target | Build Time (ms) | Hit Latency (ns) | Miss Latency (ns) | Lower Bound (ns) | Index Metadata (MiB) | Mean Total Latency (ns) | Speed Ratio vs BTreeMap | Total Memory (MiB) |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| BTreeMap | 58.54 | 225.8 | 235.8 | 239.3 | 45.776 | 233.6 | 1.00x | 45.776 |
| Flat Slice | 0.00 | 188.3 | 176.4 | 189.9 | 0.000 | 184.9 | 1.26x | 7.629 |
| Eytzinger | 5.79 | 149.8 | 130.7 | 140.9 | 7.629 | 140.5 | 1.66x | 15.259 |
| PGM-Index | 5.97 | 138.7 | 131.5 | 187.2 | 0.283 | 152.5 | 1.53x | 7.912 |
| Multilevel PGM | 6.11 | 159.2 | 162.0 | 234.9 | 0.236 | 185.4 | 1.26x | 7.865 |

### Observed Trade-Offs
- **PGM-Index** recorded the lowest mean latency on smooth and moderately clustered suites (Dense Time-Series: `129.9 ns`, `2.37x` vs `BTreeMap`; Uniform: `128.0 ns`, `1.95x`; Lognormal: `165.4 ns`, `1.91x`) with `0.283 MiB` average metadata (`7.912 MiB` total memory vs `45.776 MiB` for `BTreeMap`).
- **BTreeMap** recorded the lowest mean latency on irregular and heavy-tailed Pareto suites (SOSD Books: `39.7 ns` vs `150.2 ns` for `PGM-Index`; SOSD Wiki-TS: `130.6 ns` vs `172.6 ns`), where high segment counts reduce linear approximation efficiency.
- **Eytzinger** recorded the lowest consolidated 70-run mean latency (`140.5 ns`, `1.66x` vs `BTreeMap`) and lowest mean `lower_bound` latency (`140.9 ns`), at the cost of a full duplicate `7.629 MiB` tree buffer.
- **Flat Slice** requires `0.00 ms` build time and `0.000 MiB` metadata overhead with `184.9 ns` consolidated mean latency.

Full per-distribution breakdowns, Zipfian workloads, batch ingestion (10-run averages), and memory-mapped SOSD loading results are documented in [docs/benchmarks/statistical_benchmarks.md](docs/benchmarks/statistical_benchmarks.md).

---

## Reproducibility & Verification

```bash
# Clone the repository
git clone https://github.com/gilnett/learned_index_lab.git
cd learned_index_lab

# Run the unit, integration, and doc test suite with thread isolation
cargo test --release -- --test-threads=1

# Run the full 10-run release benchmark across all 7 suites and 5 targets
cargo run --release -- --runs 10

# Run isolated targets or specific suites (including Zipfian query skew)
cargo run --release -- --target multilevel,pgm --runs 10
cargo run --release -- --suite dense --query-dist zipf --zipf-skew 1.2 --runs 10

# Index an external binary SOSD dataset via zero-copy mmap
cargo run --release -- --sosd-file path/to/osm_cellids.bin

# Run the batch ingestion and rebuild benchmark (SSTable merge vs BTreeMap in-place)
cargo run --release -- --batch --batch-size 100000
```

---

## Documentation Index

> Read the interactive documentation portal on **[Learned Index Lab mdBook](https://gilnett.github.io/learned_index_lab/)** (MathJax and Mermaid enabled).

- **Theoretical Foundations**:
  - [CDF Approximation in Learned Indexes](docs/theory/cdf_learned_index.md): Empirical CDF regression formulation.
  - [Optimal Streaming PLA](docs/theory/streaming_pla.md): Single-pass bounded slope corridor algorithm.
  - [Duplicate Keys & Plateaus](docs/theory/duplicate_keys_handling.md): Error corridor absorption and segment splitting mechanics.
  - [Epsilon Tuning & Cache Hierarchy](docs/theory/epsilon_tuning_and_cache.md): 64-byte cache line alignment and Pareto sizing.
  - [Hierarchical Multilevel PGM](docs/theory/hierarchical_multilevel_pgm.md): Recursive segment indexing ($O(h \cdot \log \epsilon)$).
  - [SIMD Local Search & Adaptive Epsilon (v0.5.0)](docs/theory/v05_simd_and_adaptive_epsilon.md): AVX2/NEON corridor scans, cache-aligned constructors, and PLEX curvature tuning.
  - [Batch Merge & Streaming Rebuild](docs/theory/batch_merge_rebuild.md): Two-way sorted merge and $O(N + M)$ streaming PLA rebuild.
  - [Eytzinger Layout](docs/theory/eytzinger_layout.md): Complete binary tree array with branchless traversal.
  - [Bounded Local Search](docs/theory/bounded_local_search.md): In-register ALU bounds and local verification.
  - [Learned Index Landscape & SOTA Comparison](docs/theory/learned_index_landscape.md): Comparative analysis of PGM, RMI, ALEX, RadixSpline, FITing-Tree, and B+Tree.
  - [Theory Index & Full Papers](docs/theory/README.md): Overview with direct links to academic publications.
- **Benchmarks & Performance**:
  - [Statistical Benchmarks (10-Run Matrix)](docs/benchmarks/statistical_benchmarks.md): Per-suite 10-run results, Zipfian workloads, batch ingestion, and `mmap` measurements.
- **Integration Cookbook & Practical Recipes**:
  - [Integration Cookbook Overview](docs/cookbook/README.md): Architecture invariants and recipe directory.
  - [Point & Range Queries](docs/cookbook/point_and_range_queries.md): Exact lookups (`find`), predecessor search (`lower_bound`), and zero-copy range scans (`range`).
  - [Concurrent Read Scaling](docs/cookbook/concurrent_reads.md): Multi-threaded read execution using `Arc<PgmIndex>`.
  - [LSM SSTable Double-Buffering](docs/cookbook/lsm_sstable_double_buffering.md): Background compaction and pointer swapping in LSM engines.
  - [Columnar Block Zone Maps](docs/cookbook/columnar_block_zone_maps.md): Sparse block indexing for Parquet / ClickHouse block pruning.
  - [Operational Tuning & Monitoring](docs/cookbook/operational_tuning_and_monitoring.md): Cache line sizing, `compression_ratio()`, `metadata_bytes()`, and checklist.
  - [v0.5.0 Production Modules: mmap, SSTable Codec & Concurrent Index](docs/cookbook/v05_mmap_sstable_and_concurrent.md): Recipes for `MmapKeys`, `BorrowedPgmIndex`, `SstableBlockIndex`, `ColumnarBlockIndex`, and `ConcurrentPgmIndex`.
- **Architecture & Internal Design**:
  - [Code Architecture & Memory Layout Guide](docs/architecture/code_architecture_and_memory_layout.md): Internal Rust implementation, cache line alignment, and ALU arithmetic prediction.
  - [Production Architecture & Real-World Use Cases](docs/architecture/use_cases_and_production.md): OLAP columnar zone maps, LSM-Tree NVMe cache residency, and decision matrices.
- **Historical Archives**:
  - [v0.3.1 Documentation Archive](docs/history/README_v0.3.1.md)
  - [v0.2.0 Documentation Archive](docs/history/README_v0.2.0.md)
  - [v0.1.1 Documentation Archive](docs/history/README_v0.1.1.md)

---

## References

### Documentation & API Reference
- **[Learned Index Lab mdBook](https://gilnett.github.io/learned_index_lab/)**: Interactive web documentation portal.
- **[Docs.rs API Reference](https://docs.rs/learned_index_lab)**: Generated Rust API documentation.

### Technical Articles
- **[Why We've Been Indexing Data Wrong for 50 Years: Replacing B-Trees with Math in Rust](https://dev.to/gilnett/why-weve-been-indexing-data-wrong-for-50-years-replacing-b-trees-with-math-in-rust-nch)**
- **[Learned Indexes in Rust v0.2: Answering Reddit, Adding Range Queries, and Beating B-Trees](https://dev.to/gilnett/learned-indexes-in-rust-v02-answering-reddit-adding-range-queries-and-beating-pd6)**

### Seminal Research Papers
- **Kraska et al. (2018)**: *"The Case for Learned Index Structures"* (ACM SIGMOD 2018) – [arXiv:1712.01208](https://arxiv.org/abs/1712.01208) · [PDF](https://arxiv.org/pdf/1712.01208)
- **Ferragina & Vinciguerra (2020)**: *"The PGM-index: a fully-dynamic compressed learned index with provable worst-case bounds"* (PVLDB 2020) – [PVLDB PDF](https://www.vldb.org/pvldb/vol13/p1162-ferragina.pdf) · [arXiv:1910.06169](https://arxiv.org/abs/1910.06169)
- **Khuong & Morin (2017)**: *"Array Layouts for Comparison-Based Searching"* (ACM JEA 2017) – [arXiv:1509.05053](https://arxiv.org/abs/1509.05053) · [PDF](https://arxiv.org/pdf/1509.05053)
- **Marcus, Kipf, van Renen, Stoian, Kemper & Kraska (2020)**: *"SOSD: A Benchmark for Learned Indexes"* (VLDB 2020) – [arXiv:1908.07009](https://arxiv.org/abs/1908.07009) · [GitHub learnedsystems/SOSD](https://github.com/learnedsystems/SOSD)
- **Dai, Shen, Wang, Ding, Kraska & Mattis (2020)**: *"From WiscKey to Bourbon: A Learned Index for Log-Structured Merge Trees"* (USENIX OSDI 2020) – [USENIX OSDI 2020](https://www.usenix.org/conference/osdi20/presentation/dai)
- **Stoian, Kipf, Marcus & Kraska (2021)**: *"PLEX: Towards Practical Learned Indexing"* – [arXiv:2108.05117](https://arxiv.org/abs/2108.05117) · [PDF](https://arxiv.org/pdf/2108.05117)

### Reference Codebases
- **[gvinciguerra/PGM-index](https://github.com/gvinciguerra/PGM-index)**: Official C++ reference implementation ([pgm.di.unipi.it](https://pgm.di.unipi.it/)).
- **[std::collections::BTreeMap](https://doc.rust-lang.org/std/collections/struct.BTreeMap.html)** and **[slice::binary_search](https://doc.rust-lang.org/std/primitive.slice.html#method.binary_search)**.

---

## License

Licensed under the Apache License, Version 2.0 ([LICENSE](LICENSE) or [http://www.apache.org/licenses/LICENSE-2.0](http://www.apache.org/licenses/LICENSE-2.0)).
