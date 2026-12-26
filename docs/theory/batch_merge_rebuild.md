# Batch Merge & Streaming PLA Rebuild

## Overview

A fundamental trade-off exists between dynamic in-place mutation structures (like `std::collections::BTreeMap` or B+Trees) and immutable learned structures relying on batch rebuilds.

* **Dynamic Trees (`BTreeMap`)**: Support granular, low-latency point insertions (\\(O(\log N)\\) per key). Keys are inserted into multi-key nodes without rewriting the rest of the dataset.
* **Learned Structures (`PgmIndex`)**: Are strictly immutable once built. Updates require a two-way merge of the existing sorted data with the new batch, followed by a full single-pass streaming PLA reconstruction (\\(O(N + M)\\)).

This design mirrors the immutable SSTable compaction architecture used in LSM-tree storage engines (e.g. RocksDB, LevelDB, ScyllaDB), where writes are buffered in memory and flushed periodically in large sequential runs.

---

## Algorithmic Mechanics

1. **Two-Way Sorted Merge (\\(O(N + M)\\))**:
   Given existing sorted data of size \\(N\\) and an incoming sorted batch of size \\(M\\), two pointers merge both inputs into a single contiguous destination buffer. Sequential traversal allows the CPU prefetcher to operate at full memory bus bandwidth.

2. **Single-Pass Streaming PLA (\\(O(N + M)\\))**:
   The merged buffer is streamed into the optimal convex hull slope corridor algorithm. Each element is evaluated once, producing the minimal optimal set of segments satisfying error tolerance \\(\pm \epsilon\\).

---

## Engineering Trade-Offs: Batch Merge vs. In-Place B-Tree

| Workload Dimension | Dynamic In-Place B-Tree (`BTreeMap`) | Batch Merge + Streaming PLA (`PgmIndex`) |
| :--- | :--- | :--- |
| Point Updates (\\(M = 1\\)) | \\(O(\log N)\\) localized node update | \\(O(N)\\) full buffer rewrite |
| Small Batches (\\(M \ll N\\)) | \\(O(M \log N)\\) localized node edits | \\(O(N + M)\\) full array rewrite |
| Large Compactions (\\(M \approx N\\)) | \\(O(M \log(N + M))\\) pointer traversals | \\(O(N + M)\\) contiguous sequential merge |
| Transient Memory During Write | Node-by-node allocation | \\(2 \times (N + M)\\) double-buffering during merge |
| Post-Merge Total Memory (1M keys) | 45.776 MiB | 7.632 MiB – 9.129 MiB |
| Concurrent Read Interference | Requires locks or copy-on-write tree | Lock-free immutable snapshot reads |

---

## Key Architectural Takeaways

1. **Write Amplification on Small Batches**:
   For workloads with frequent single-key random updates, `BTreeMap` avoids full-buffer rewrites. Rebuilding a PGM index for small \\(M\\) re-scans unchanged regions.

2. **Transient Double-Buffering Overhead**:
   Merging a dataset of size \\(N\\) with a batch \\(M\\) requires allocating a contiguous buffer of size \\((N + M) \times 8\text{ bytes}\\). During the merge, both the old buffer and the new buffer reside simultaneously in memory.

3. **Target Use Case**:
   Batch merge and streaming rebuild fit write-rare analytical workloads (OLAP) and LSM-tree compaction stages where updates arrive in large, pre-sorted blocks. For mixed concurrent read/write workloads, `ConcurrentPgmIndex` buffers inserts and tombstones between compactions.
