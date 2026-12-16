//! Concurrent MVCC PGM hierarchy with dynamic LSM write buffer and tombstones.

use crate::multilevel::MultilevelPgmIndex;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EntryState {
    Insert,
    Tombstone,
}

#[derive(Debug)]
struct VersionedView {
    snapshot: Arc<MultilevelPgmIndex>,
    frozen_buffer: Arc<BTreeMap<u64, EntryState>>,
    active_buffer: BTreeMap<u64, EntryState>,
}

/// Concurrent read-write learned index combining an immutable `MultilevelPgmIndex` snapshot
/// with a double-buffered LSM write buffer supporting insertions, tombstone deletions, and
/// out-of-band 2-way streaming PLA compaction.
#[derive(Debug)]
pub struct ConcurrentPgmIndex {
    state: RwLock<VersionedView>,
    compaction_lock: Mutex<()>,
    epsilon: usize,
    flush_threshold: usize,
    generation: AtomicU64,
}

impl ConcurrentPgmIndex {
    pub fn new(initial_sorted_keys: Vec<u64>, epsilon: usize, flush_threshold: usize) -> Self {
        let eps = epsilon.max(1);
        let threshold = flush_threshold.max(1);
        let snapshot = Arc::new(MultilevelPgmIndex::build(initial_sorted_keys, eps));
        Self {
            state: RwLock::new(VersionedView {
                snapshot,
                frozen_buffer: Arc::new(BTreeMap::new()),
                active_buffer: BTreeMap::new(),
            }),
            compaction_lock: Mutex::new(()),
            epsilon: eps,
            flush_threshold: threshold,
            generation: AtomicU64::new(0),
        }
    }

    /// Checks whether `key` is currently present, consulting active and frozen write buffers
    /// before executing a lock-free lookup on the immutable `MultilevelPgmIndex` snapshot.
    pub fn contains(&self, key: u64) -> bool {
        let snapshot = {
            let guard = self.state.read().unwrap_or_else(|e| e.into_inner());
            if let Some(&entry) = guard.active_buffer.get(&key) {
                return entry == EntryState::Insert;
            }
            if let Some(&entry) = guard.frozen_buffer.get(&key) {
                return entry == EntryState::Insert;
            }
            Arc::clone(&guard.snapshot)
        };

        snapshot.find(key).is_some()
    }

    /// Inserts `key` into the active write buffer, triggering compaction if `flush_threshold` is reached.
    pub fn insert(&self, key: u64) {
        let should_compact = {
            let mut guard = self.state.write().unwrap_or_else(|e| e.into_inner());
            guard.active_buffer.insert(key, EntryState::Insert);
            guard.active_buffer.len() >= self.flush_threshold
        };
        if should_compact {
            self.compact();
        }
    }

    /// Marks `key` as deleted using a tombstone in the active write buffer.
    pub fn delete(&self, key: u64) {
        let should_compact = {
            let mut guard = self.state.write().unwrap_or_else(|e| e.into_inner());
            guard.active_buffer.insert(key, EntryState::Tombstone);
            guard.active_buffer.len() >= self.flush_threshold
        };
        if should_compact {
            self.compact();
        }
    }

    /// Ingests a sorted batch of keys into the active write buffer and compacts into a new snapshot.
    pub fn ingest_batch(&self, sorted_batch: &[u64]) {
        if sorted_batch.is_empty() {
            return;
        }
        {
            let mut guard = self.state.write().unwrap_or_else(|e| e.into_inner());
            for &key in sorted_batch {
                guard.active_buffer.insert(key, EntryState::Insert);
            }
        }
        self.compact();
    }

    /// Compacts buffered inserts and tombstones into a new immutable `MultilevelPgmIndex` snapshot
    /// outside the reader lock, then swaps the active generation atomically.
    pub fn compact(&self) {
        let _compaction_guard = self
            .compaction_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner());

        let (base_snapshot, delta) = {
            let mut guard = self.state.write().unwrap_or_else(|e| e.into_inner());
            if guard.active_buffer.is_empty() {
                return;
            }
            let frozen = Arc::new(std::mem::take(&mut guard.active_buffer));
            guard.frozen_buffer = Arc::clone(&frozen);
            (Arc::clone(&guard.snapshot), frozen)
        };

        // 2-way merge outside the state lock: readers and new writers proceed unblocked.
        let base = &base_snapshot.data;
        let mut merged = Vec::with_capacity(base.len() + delta.len());
        let mut i = 0usize;
        let mut delta_iter = delta.iter().peekable();

        while i < base.len() {
            let b_key = base[i];
            match delta_iter.peek() {
                Some(&(&d_key, &d_state)) if d_key < b_key => {
                    if d_state == EntryState::Insert {
                        merged.push(d_key);
                    }
                    delta_iter.next();
                }
                Some(&(&d_key, &d_state)) if d_key == b_key => {
                    // Consume all duplicate occurrences of b_key in base.
                    while i < base.len() && base[i] == b_key {
                        i += 1;
                    }
                    if d_state == EntryState::Insert {
                        merged.push(d_key);
                    }
                    delta_iter.next();
                }
                _ => {
                    merged.push(b_key);
                    i += 1;
                }
            }
        }

        for (&d_key, &d_state) in delta_iter {
            if d_state == EntryState::Insert {
                merged.push(d_key);
            }
        }

        let new_snapshot = Arc::new(MultilevelPgmIndex::build(merged, self.epsilon));

        {
            let mut guard = self.state.write().unwrap_or_else(|e| e.into_inner());
            guard.snapshot = new_snapshot;
            guard.frozen_buffer = Arc::new(BTreeMap::new());
            self.generation.fetch_add(1, Ordering::Release);
        }
    }

    /// Monotonically increasing snapshot generation counter incremented on each compaction.
    #[inline]
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// Approximate count of keys (base snapshot length plus pending buffer entries).
    pub fn len_approx(&self) -> usize {
        let guard = self.state.read().unwrap_or_else(|e| e.into_inner());
        guard.snapshot.data.len() + guard.active_buffer.len() + guard.frozen_buffer.len()
    }
}
