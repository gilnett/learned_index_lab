# Summary

[Introduction](README.md)

# Architecture & Production

- [Code Architecture & Memory Layout](architecture/code_architecture_and_memory_layout.md)
- [Production Architecture & Real-World Applications](architecture/use_cases_and_production.md)

# Theoretical Foundations

- [Theoretical Foundations Index](theory/README.md)
  - [CDF Approximation in Learned Indexes](theory/cdf_learned_index.md)
  - [Optimal Streaming Piecewise Linear Approximation (PLA)](theory/streaming_pla.md)
  - [Bounded Local Search & Error Corridors](theory/bounded_local_search.md)
  - [Hierarchical Multilevel PGM-Index](theory/hierarchical_multilevel_pgm.md)
  - [Epsilon Tuning & Hardware Cache Hierarchy](theory/epsilon_tuning_and_cache.md)
  - [SIMD Local Search & Adaptive Epsilon (v0.5.0)](theory/v05_simd_and_adaptive_epsilon.md)
  - [Duplicate Keys & Plateaus in Streaming PLA](theory/duplicate_keys_handling.md)
  - [Batch Merge & Streaming PLA Rebuild](theory/batch_merge_rebuild.md)
  - [Cache-Conscious Eytzinger Layout](theory/eytzinger_layout.md)
  - [Learned Index Comparative Landscape](theory/learned_index_landscape.md)

# Integration Cookbook

- [Integration Cookbook](cookbook/README.md)
  - [Recipe 1: Point Lookups, Predecessors & Range Scans](cookbook/point_and_range_queries.md)
  - [Recipe 2: Concurrent Multi-Threaded Read Scaling](cookbook/concurrent_reads.md)
  - [Recipe 3: LSM SSTable Double-Buffering & Compaction](cookbook/lsm_sstable_double_buffering.md)
  - [Recipe 4: Columnar Block Indexing & Zone Map Pruning](cookbook/columnar_block_zone_maps.md)
  - [Recipe 5: Operational Tuning, Monitoring & Checklist](cookbook/operational_tuning_and_monitoring.md)
  - [Recipe 6: v0.5.0 Production Modules (mmap, SSTable Codec & Concurrent Index)](cookbook/v05_mmap_sstable_and_concurrent.md)

# Benchmarks

- [Statistical Benchmarks & Comparative Analysis](benchmarks/statistical_benchmarks.md)

# Historical Archives

- [v0.4.2 Archive](history/README_v0.4.2.md)
- [v0.4.1 Archive](history/README_v0.4.1.md)
- [v0.4.0 Archive](history/README_v0.4.0.md)
- [v0.3.1 Archive](history/README_v0.3.1.md)
- [v0.3.0 Archive](history/README_v0.3.0.md)
- [v0.2.1 Archive](history/README_v0.2.1.md)
- [v0.2.0 Archive](history/README_v0.2.0.md)
- [v0.1.1 Archive](history/README_v0.1.1.md)
