# Production Architecture & Real-World Applications

This document details practical integration patterns, performance trade-offs, and target use cases for learned index structures.

---

## Decision Matrix: Selecting the Right Index Structure

| Workload Characteristic | Candidate Structure | Rationale |
| :--- | :--- | :--- |
| Frequent in-place mutations / OLTP | `BTreeMap` / B+Tree | Supports dynamic concurrent writes, page splits, and transaction management directly in place. |
| Immutable / Read-heavy sorted datasets (\\(N \le 10^7\\)) | `PgmIndex` / `BorrowedPgmIndex` | Fits SSTables in LSM engines, Parquet columnar row groups, and memory-mapped static lookup tables. |
| Large datasets (\\(N > 10^7\\)) where segments exceed L3 | `MultilevelPgmIndex` | Recursive PGM tree provides \\(O(h \cdot \log \epsilon)\\) lookup without binary searching large segment arrays. |
| Mixed curvature with explicit memory budget | `AdaptivePgmIndex` | Tunes local \\(\epsilon\\) per segment based on slope variation and optional `memory_budget_bytes`. |
| Concurrent reads with buffered inserts and deletes | `ConcurrentPgmIndex` | Combines immutable `MultilevelPgmIndex` snapshots with a double-buffered LSM write buffer and tombstones. |
| Irregular distributions / heavy Pareto skew | `BTreeMap` / `EytzingerSearch` | Localized tree node caching and branchless binary search avoid segment count growth on step discontinuities. |
| Serialized SSTable block metadata | `SstableBlockIndex` / `ColumnarBlockIndex` | Versioned CRC32 zero-copy binary index and sparse block zone-map pruning. |
| Zero extra index memory allowed | `slice::binary_search` | In-situ search over pre-sorted data with `0.000 MiB` metadata overhead. |

---

## Production Applications

### 1. Columnar OLAP Engines ([ClickHouse](https://github.com/ClickHouse/ClickHouse), [DuckDB](https://github.com/duckdb/duckdb), [Apache Parquet](https://github.com/apache/parquet-format))
Analytical columnar engines process sorted row groups containing millions of records. Replacing conventional coarse zone maps with PGM linear segments enables sub-microsecond tuple filtering without disk or memory amplification.

### 2. LSM-Tree Storage Engines ([RocksDB](https://github.com/facebook/rocksdb), [ScyllaDB](https://github.com/scylladb/scylladb), [LevelDB](https://github.com/google/leveldb))
SSTables written to NVMe storage are strictly immutable. Replacing sparse block index tables with compact PGM models allows billions of key offsets to reside resident in CPU cache or RAM, ensuring exactly 1 physical I/O per query.

### 3. OS File System Cataloging & Forensic Indexing
Fast file catalogers (e.g. NTFS Master File Table / USN journal indexers) can index tens of millions of records in only a few kilobytes of RAM.

### 4. High-Throughput Network Routing (Forwarding Information Base)
At line rates exceeding 100 Gbps, IP forwarding tables must guarantee bounded lookup latency without saturating CPU cache lines.
