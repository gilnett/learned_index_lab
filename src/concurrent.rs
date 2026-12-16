//! Concurrent MVCC PGM hierarchy with dynamic LSM write buffer and tombstones.

#[derive(Debug)]
pub struct ConcurrentPgmIndex {
    _private: (),
}

impl ConcurrentPgmIndex {
    pub fn new(_initial_sorted_keys: Vec<u64>, _epsilon: usize, _flush_threshold: usize) -> Self {
        unimplemented!("TDD stub: implemented in PR 8")
    }

    pub fn contains(&self, _key: u64) -> bool {
        unimplemented!("TDD stub: implemented in PR 8")
    }

    pub fn insert(&self, _key: u64) {
        unimplemented!("TDD stub: implemented in PR 8")
    }

    pub fn delete(&self, _key: u64) {
        unimplemented!("TDD stub: implemented in PR 8")
    }

    pub fn ingest_batch(&self, _sorted_batch: &[u64]) {
        unimplemented!("TDD stub: implemented in PR 8")
    }

    pub fn compact(&self) {
        unimplemented!("TDD stub: implemented in PR 8")
    }

    pub fn generation(&self) -> u64 {
        unimplemented!("TDD stub: implemented in PR 8")
    }

    pub fn len_approx(&self) -> usize {
        unimplemented!("TDD stub: implemented in PR 8")
    }
}
