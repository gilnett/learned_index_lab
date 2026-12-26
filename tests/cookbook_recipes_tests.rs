use learned_index_lab::{
    AdaptiveConfig, AdaptivePgmIndex, BlockDescriptor as PublicBlockDescriptor, BlockIndexWriter,
    BorrowedPgmIndex, ColumnarBlockIndex as PublicColumnarBlockIndex, ConcurrentPgmIndex,
    MultilevelPgmIndex, PgmIndex, SstableBlockIndex,
};
use std::ops::Bound;
use std::sync::{Arc, RwLock};
use std::thread;

#[test]
fn test_cookbook_lsm_sstable_double_buffering_recipe() {
    struct LsmSstableEngine {
        active_index: RwLock<Arc<PgmIndex>>,
    }

    impl LsmSstableEngine {
        fn new(initial_sorted_keys: Vec<u64>, epsilon: usize) -> Self {
            Self {
                active_index: RwLock::new(Arc::new(PgmIndex::build(initial_sorted_keys, epsilon))),
            }
        }

        fn get(&self, key: u64) -> Option<usize> {
            let generation = {
                let guard = self.active_index.read().expect("Lock poisoned");
                Arc::clone(&guard)
            };
            generation.find(key)
        }

        fn scan(&self, start_key: u64, end_key: u64) -> Vec<u64> {
            let generation = {
                let guard = self.active_index.read().expect("Lock poisoned");
                Arc::clone(&guard)
            };
            generation.range(start_key..=end_key).to_vec()
        }

        fn compact_and_rebuild(&self, sorted_batch: &[u64]) {
            let current = {
                let guard = self.active_index.read().expect("Lock poisoned");
                Arc::clone(&guard)
            };
            let new_arc = Arc::new(current.merge_sorted_batch(sorted_batch));
            let mut guard = self.active_index.write().expect("Lock poisoned");
            *guard = new_arc;
        }
    }

    let engine = LsmSstableEngine::new(vec![10, 30, 50, 70], 4);
    assert_eq!(engine.get(30), Some(1));
    assert_eq!(engine.scan(20, 60), vec![30, 50]);

    engine.compact_and_rebuild(&[20, 40, 60]);
    assert_eq!(engine.scan(20, 60), vec![20, 30, 40, 50, 60]);
    assert!(engine.get(40).is_some());
}

#[test]
fn test_cookbook_columnar_block_zone_maps_recipe() {
    #[derive(Debug, Clone)]
    struct BlockDescriptor {
        block_id: u32,
        min_key: u64,
        max_key: u64,
    }

    struct ColumnarBlockIndex {
        sparse_index: PgmIndex,
        blocks: Vec<BlockDescriptor>,
    }

    impl ColumnarBlockIndex {
        fn new(blocks: Vec<BlockDescriptor>) -> Self {
            let boundary_keys: Vec<u64> = blocks.iter().map(|b| b.min_key).collect();
            let sparse_index = PgmIndex::build(boundary_keys, 8);
            Self {
                sparse_index,
                blocks,
            }
        }

        fn locate_candidate_blocks(&self, target_key: u64) -> &[BlockDescriptor] {
            let lb = self.sparse_index.lower_bound(target_key);
            let candidate_idx = lb.saturating_sub(1);
            let end = (candidate_idx + 2).min(self.blocks.len());
            &self.blocks[candidate_idx..end]
        }
    }

    let blocks: Vec<BlockDescriptor> = (0..100)
        .map(|i| BlockDescriptor {
            block_id: i,
            min_key: (i as u64) * 1_000,
            max_key: (i as u64) * 1_000 + 999,
        })
        .collect();

    let index = ColumnarBlockIndex::new(blocks);
    let candidates = index.locate_candidate_blocks(15_400);
    assert!(
        candidates
            .iter()
            .any(|b| b.block_id == 15 && b.min_key <= 15_400 && 15_400 <= b.max_key)
    );
}

#[test]
fn test_cookbook_operational_monitoring_and_api_parity() {
    let data: Vec<u64> = (0..10_000).map(|i| i * 10).collect();
    let pgm = PgmIndex::build(data.clone(), 16);
    let ml = MultilevelPgmIndex::build_with_epsilons(data.clone(), 16, 4);

    assert_eq!(pgm.metadata_bytes(), pgm.index_only_bytes());
    assert_eq!(ml.metadata_bytes(), ml.index_size_in_bytes());
    assert!(pgm.compression_ratio() > 100.0);
    assert!(ml.compression_ratio() > 100.0);

    // Empty index safety
    let empty_pgm = PgmIndex::build(Vec::new(), 8);
    let empty_ml = MultilevelPgmIndex::build(Vec::new(), 8);
    assert_eq!(empty_pgm.compression_ratio(), 0.0);
    assert_eq!(empty_ml.compression_ratio(), 0.0);

    // RangeBounds parity between PgmIndex::range and MultilevelPgmIndex::range_bounds
    assert_eq!(pgm.range(100..=500), ml.range_bounds(100..=500));
    assert_eq!(pgm.range(100..500), ml.range_bounds(100..500));
    assert_eq!(
        pgm.range((Bound::Excluded(100), Bound::Included(500))),
        ml.range_bounds((Bound::Excluded(100), Bound::Included(500)))
    );
    assert_eq!(pgm.range(..300), ml.range_bounds(..300));
    assert_eq!(pgm.range(99_950..), ml.range_bounds(99_950..));
}

#[test]
fn test_cookbook_concurrent_reads_recipe() {
    let data: Vec<u64> = (0..5_000).map(|i| i * 2).collect();
    let shared = Arc::new(PgmIndex::build(data, 16));
    let mut handles = Vec::new();
    for t in 0..4u64 {
        let idx = Arc::clone(&shared);
        handles.push(thread::spawn(move || {
            let mut hits = 0usize;
            for k in (t * 2..10_000).step_by(8) {
                if idx.find(k).is_some() {
                    hits += 1;
                }
            }
            hits
        }));
    }
    let total: usize = handles.into_iter().map(|h| h.join().unwrap()).sum();
    assert_eq!(total, 5_000);
}

#[test]
fn test_cookbook_point_and_range_queries_accessors_recipe() {
    let keys: Vec<u64> = (0..1_000).map(|i| i * 10).collect();
    let pgm = PgmIndex::build(keys.clone(), 32);
    let ml = MultilevelPgmIndex::build_with_epsilons(keys.clone(), 32, 16);

    assert!(!pgm.segments().is_empty());
    assert_eq!(pgm.data().len(), keys.len());
    assert_eq!(ml.data().len(), keys.len());

    let idx = pgm.find(500).expect("key 500 must exist");
    assert_eq!(pgm.data()[idx], 500);

    let lb = pgm.lower_bound(505);
    assert_eq!(pgm.data()[lb], 510);

    assert_eq!(pgm.range(200..250), &[200, 210, 220, 230, 240]);
    let (inv_start, inv_end) = (500, 200);
    assert_eq!(pgm.range(inv_start..inv_end), &[]);
}

#[test]
fn test_cookbook_v05_patterns_borrowed_adaptive_sstable_and_concurrent() {
    let keys: Vec<u64> = (0..2_000).map(|i| i * 5).collect();

    // Borrowed zero-copy PGM over an external slice
    let borrowed = BorrowedPgmIndex::build(&keys, 16);
    assert_eq!(borrowed.find(500), Some(100));
    assert_eq!(borrowed.range(50..=70), &[50, 55, 60, 65, 70]);

    // Adaptive PGM accessors
    let adaptive = AdaptivePgmIndex::build(
        keys.clone(),
        AdaptiveConfig {
            min_epsilon: 4,
            max_epsilon: 32,
            memory_budget_bytes: None,
            curvature_threshold: 0.25,
        },
    )
    .expect("adaptive build must succeed");
    assert!(!adaptive.segments().is_empty());
    assert_eq!(adaptive.data().len(), keys.len());
    assert_eq!(adaptive.find(500), Some(100));

    // SSTable zero-copy codec + ColumnarBlockIndex
    let pgm = PgmIndex::build(keys.clone(), 8);
    let encoded = BlockIndexWriter::encode_pgm(&pgm);
    let view = SstableBlockIndex::from_bytes(&encoded).expect("valid SSTable buffer");
    assert!(view.predict_block_range(500).contains(&100));

    let blocks: Vec<PublicBlockDescriptor> = (0..32)
        .map(|id| PublicBlockDescriptor {
            block_id: id,
            min_key: (id as u64) * 1_000,
            max_key: (id as u64) * 1_000 + 999,
            byte_offset: (id as u64) * 4096,
            compressed_size: 4096,
        })
        .collect();
    let columnar = PublicColumnarBlockIndex::new(blocks, 4);
    assert!(
        columnar
            .locate_candidate_blocks(12_500)
            .iter()
            .any(|b| b.block_id == 12)
    );

    // Concurrent MVCC index
    let concurrent = ConcurrentPgmIndex::new(vec![10, 20, 30, 40], 4, 8);
    concurrent.insert(25);
    concurrent.delete(30);
    concurrent.compact();
    assert!(concurrent.contains(25));
    assert!(!concurrent.contains(30));
}
