use learned_index_lab::ConcurrentPgmIndex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;

#[test]
fn test_concurrent_lsm_insert_delete_tombstone_and_reinsert() {
    let idx = ConcurrentPgmIndex::new(vec![10, 20, 30, 40, 50], 4, 4);
    assert!(idx.contains(30));
    assert!(!idx.contains(25));

    // Insert into write buffer
    idx.insert(25);
    assert!(idx.contains(25));

    // Tombstone masks key present in immutable base snapshot
    idx.delete(30);
    assert!(!idx.contains(30));

    // Compact must physically drop tombstoned key and never resurrect it
    let gen_before = idx.generation();
    idx.compact();
    assert!(idx.generation() > gen_before);
    assert!(!idx.contains(30));
    assert!(idx.contains(25));

    // Re-insert previously deleted key
    idx.insert(30);
    assert!(idx.contains(30));
    idx.compact();
    assert!(idx.contains(30));

    // Batch ingestion
    idx.ingest_batch(&[15, 35, 55, 65]);
    for k in [10, 15, 20, 25, 30, 35, 40, 50, 55, 65] {
        assert!(
            idx.contains(k),
            "key {k} must be visible after ingest_batch"
        );
    }
}

#[test]
fn test_concurrent_mvcc_security_stress_readers_writers_and_tombstones() {
    let base: Vec<u64> = (0..2_000).map(|i| i * 2).collect();
    let idx = Arc::new(ConcurrentPgmIndex::new(base, 8, 256));
    let done = Arc::new(AtomicBool::new(false));
    let start_barrier = Arc::new(Barrier::new(9));

    // 8 reader threads continuously querying during writes & compactions
    let mut readers = Vec::new();
    for tid in 0..8u64 {
        let idx = Arc::clone(&idx);
        let done = Arc::clone(&done);
        let barrier = Arc::clone(&start_barrier);
        readers.push(thread::spawn(move || {
            barrier.wait();
            let mut ops = 0usize;
            loop {
                // Key 0 is never deleted
                assert!(idx.contains(0));
                let probe = (tid * 100) + 1;
                let _ = idx.contains(probe);
                ops += 1;
                if done.load(Ordering::Acquire) {
                    break;
                }
            }
            ops
        }));
    }

    // Release all 8 readers simultaneously with the writer
    start_barrier.wait();

    // Writer thread: inserts odd keys, deletes selected even keys, compacts repeatedly
    for i in 1..2_000u64 {
        idx.insert(i * 2 + 1);
        if i % 10 == 0 && i < 1_000 {
            idx.delete(i * 2);
        }
        if i % 500 == 0 {
            idx.compact();
        }
    }
    idx.compact();

    done.store(true, Ordering::Release);
    for h in readers {
        let ops = h.join().expect("reader thread panicked during compaction");
        assert!(ops > 0);
    }

    // Post-compaction consistency: deleted keys must remain absent, inserted keys present
    for i in 1..2_000u64 {
        assert!(idx.contains(i * 2 + 1));
        if i % 10 == 0 && i < 1_000 {
            assert!(
                !idx.contains(i * 2),
                "tombstoned key {} resurrected after compaction",
                i * 2
            );
        }
    }
}
