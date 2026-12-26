# Recipe 6: v0.5.0 Production Modules (`mmap`, SSTable Codec & Concurrent Index)

This recipe covers the three storage-oriented modules added in `v0.5.0`. All patterns below are compiled and verified in `tests/cookbook_recipes_tests.rs`.

---

## 1. Zero-Copy Memory-Mapped SOSD Datasets (`MmapKeys` + `BorrowedPgmIndex`)

`MmapKeys::open` maps a binary SOSD dataset (`u64` little-endian key count followed by `N` sorted `u64` keys) read-only using direct OS FFI (`CreateFileMappingW`/`MapViewOfFile` on Windows, `mmap`/`munmap` on Unix) with zero external crate dependencies. It validates regular-file type, header length, integer overflow (`checked_mul(8)` / `checked_add(8)`), payload alignment, exact file size, and sortedness before exposing `&[u64]`.

```rust
use learned_index_lab::{BorrowedPgmIndex, MmapError, MmapKeys};

pub fn query_mapped_sosd(path: &str, target: u64) -> Result<Option<usize>, MmapError> {
    let mapped = MmapKeys::open(path)?;
    // Zero heap copy of the u64 key array
    let index = BorrowedPgmIndex::build(&mapped, 16);
    Ok(index.find(target))
}
```

---

## 2. Versioned Zero-Copy SSTable Block Index & Columnar Zone Maps

`BlockIndexWriter::encode_pgm` serializes segment metadata into a versioned binary format (`PGM1`, `schema_version = 1`, IEEE CRC32 checksum). `SstableBlockIndex::from_bytes` validates magic bytes, version, non-zero epsilon, segment count overflow, payload length, CRC32 checksum, and finite floating-point parameters, and supports arbitrarily aligned `&[u8]` buffers via `from_le_bytes`.

```rust
use learned_index_lab::{
    BlockDescriptor, BlockIndexWriter, ColumnarBlockIndex, PgmIndex, SstableBlockIndex,
    SstableError,
};

pub fn encode_and_predict(keys: Vec<u64>, target: u64) -> Result<std::ops::RangeInclusive<usize>, SstableError> {
    let pgm = PgmIndex::build(keys, 8);
    let encoded = BlockIndexWriter::encode_pgm(&pgm);
    let view = SstableBlockIndex::from_bytes(&encoded)?;
    Ok(view.predict_block_range(target))
}

pub fn prune_blocks(blocks: Vec<BlockDescriptor>, target_key: u64) -> Vec<u32> {
    let index = ColumnarBlockIndex::new(blocks, 4);
    index
        .locate_candidate_blocks(target_key)
        .iter()
        .map(|b| b.block_id)
        .collect()
}
```

---

## 3. Concurrent Read-Write Index with LSM Write Buffer (`ConcurrentPgmIndex`)

`ConcurrentPgmIndex` pairs an immutable `Arc<MultilevelPgmIndex>` snapshot with an active and frozen write buffer supporting `insert`, tombstone `delete`, `ingest_batch`, and out-of-band `compact`. Readers consult active and frozen deltas first and then query the immutable snapshot outside any lock; compaction physically drops tombstones during the 2-way merge before atomically swapping the active generation.

```rust
use learned_index_lab::ConcurrentPgmIndex;

pub fn update_and_compact() {
    let index = ConcurrentPgmIndex::new(vec![10, 20, 30, 40], 4, 128);
    index.insert(25);
    index.delete(30);
    index.compact();

    assert!(index.contains(25));
    assert!(!index.contains(30));
}
```
