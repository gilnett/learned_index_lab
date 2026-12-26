# Learned Index Lab Documentation

Welcome to the **Learned Index Lab** documentation portal — a zero-dependency Rust implementation and comparative benchmark suite for **Piecewise Geometric Model (PGM)** learned index structures.

## Core Structures (v0.5.0)

- **`PgmIndex`**: Single-pass optimal streaming Piecewise Linear Approximation (PLA) with strict \\(\epsilon\\) error bounds and SIMD/branchless local search.
- **`MultilevelPgmIndex`**: Hierarchical recursive PGM index reducing lookup complexity to \\(O(h \cdot \log \epsilon)\\) for large-scale datasets.
- **`EytzingerSearch`**: Cache-conscious breadth-first binary search layout without approximation error.
- **`MmapKeys` & `BorrowedPgmIndex`**: Zero-copy OS memory-mapped SOSD binary dataset loader and borrowed index view.
- **`AdaptivePgmIndex`**: Curvature-driven local \\(\epsilon\\) tuning (PLEX principles) with optional memory budget enforcement.
- **`SstableBlockIndex` & `ColumnarBlockIndex`**: Versioned CRC32 zero-copy SSTable block index codec (Bourbon model) and columnar block zone maps.
- **`ConcurrentPgmIndex`**: Concurrent read-write hierarchy combining immutable `MultilevelPgmIndex` snapshots with a double-buffered LSM write buffer and tombstones.

## Documentation Map

- **[Architecture & Production](./architecture/code_architecture_and_memory_layout.md)**: Internal Rust memory layout, cache-line alignment, and production deployment patterns.
- **[Theoretical Foundations](./theory/README.md)**: Mathematical foundations of CDF approximation, streaming PLA, SIMD/adaptive tuning, error corridors, and \\(\epsilon\\) sizing.
- **[Integration Cookbook](./cookbook/README.md)**: Practical production recipes for point/range queries, concurrent reads, LSM SSTables, zone maps, and v0.5.0 storage modules.
- **[Statistical Benchmarks](./benchmarks/statistical_benchmarks.md)**: Reproducible 10-run latency, memory, Zipfian, batch ingestion, and `mmap` comparisons.
- **[Historical Archives](./history/README_v0.3.1.md)**: Frozen snapshots of previous major release READMEs.

---

## Crate & Project Links

- **[GitHub Repository](https://github.com/gilnett/learned_index_lab)**: Source code, issue tracker, and releases.
- **[Crates.io](https://crates.io/crates/learned_index_lab)**: Published Rust crate package.
- **[Docs.rs API Reference](https://docs.rs/learned_index_lab)**: Generated `rustdoc` API documentation.
- **[License (Apache-2.0)](https://opensource.org/licenses/Apache-2.0)**: Open-source license terms.

---

## References

### Technical Articles
- **[Why We've Been Indexing Data Wrong for 50 Years: Replacing B-Trees with Math in Rust](https://dev.to/gilnett/why-weve-been-indexing-data-wrong-for-50-years-replacing-b-trees-with-math-in-rust-nch)**
- **[Learned Indexes in Rust v0.2: Answering Reddit, Adding Range Queries, and Beating B-Trees](https://dev.to/gilnett/learned-indexes-in-rust-v02-answering-reddit-adding-range-queries-and-beating-pd6)**

### Seminal Research Papers
- **Kraska et al. (2018)**: *"The Case for Learned Index Structures"* (ACM SIGMOD 2018) – [arXiv:1712.01208](https://arxiv.org/abs/1712.01208) · [PDF](https://arxiv.org/pdf/1712.01208)
- **Ferragina & Vinciguerra (2020)**: *"The PGM-index: a fully-dynamic compressed learned index with provable worst-case bounds"* (PVLDB 2020) – [PVLDB PDF](https://www.vldb.org/pvldb/vol13/p1162-ferragina.pdf) · [arXiv:1910.06169](https://arxiv.org/abs/1910.06169)
- **Khuong & Morin (2017)**: *"Array Layouts for Comparison-Based Searching"* (ACM JEA 2017) – [arXiv:1509.05053](https://arxiv.org/abs/1509.05053) · [PDF](https://arxiv.org/pdf/1509.05053)
- **Marcus, Kipf et al. (2020)**: *"SOSD: A Benchmark for Learned Indexes"* (VLDB 2020) – [arXiv:1908.07009](https://arxiv.org/abs/1908.07009) · [GitHub learnedsystems/SOSD](https://github.com/learnedsystems/SOSD)
- **Dai et al. (2020)**: *"From WiscKey to Bourbon: A Learned Index for Log-Structured Merge Trees"* (USENIX OSDI 2020) – [USENIX OSDI 2020](https://www.usenix.org/conference/osdi20/presentation/dai)
- **Stoian et al. (2021)**: *"PLEX: Towards Practical Learned Indexing"* – [arXiv:2108.05117](https://arxiv.org/abs/2108.05117) · [PDF](https://arxiv.org/pdf/2108.05117)

### Reference Codebases & Storage Systems
- **[gvinciguerra/PGM-index](https://github.com/gvinciguerra/PGM-index)** ([pgm.di.unipi.it](https://pgm.di.unipi.it/))
- **[std::collections::BTreeMap](https://doc.rust-lang.org/std/collections/struct.BTreeMap.html)** · **[slice::binary_search](https://doc.rust-lang.org/std/primitive.slice.html#method.binary_search)**
- **[Algorithmica: Eytzinger Binary Search](https://en.algorithmica.org/hpc/data-structures/binary-search/)**
- **[facebook/rocksdb](https://github.com/facebook/rocksdb)** ([BlockBasedTable format](https://github.com/facebook/rocksdb/wiki/Rocksdb-BlockBasedTable-Format)) · **[duckdb/duckdb](https://github.com/duckdb/duckdb)** · **[ClickHouse/ClickHouse](https://github.com/ClickHouse/ClickHouse)** · **[apache/parquet-format](https://github.com/apache/parquet-format)** · **[scylladb/scylladb](https://github.com/scylladb/scylladb)** · **[google/leveldb](https://github.com/google/leveldb)**
