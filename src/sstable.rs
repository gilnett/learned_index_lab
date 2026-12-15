//! Zero-copy SSTable block index codec (Bourbon model) and columnar zone-map pruning.

use crate::pgm::PgmIndex;
use std::ops::RangeInclusive;

pub const MAGIC: [u8; 4] = *b"PGM1";
pub const SCHEMA_VERSION: u16 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SstableError {
    TruncatedHeader,
    InvalidMagic([u8; 4]),
    UnsupportedVersion(u16),
    SegmentCountOverflow,
    TruncatedPayload,
    ChecksumMismatch { expected: u32, actual: u32 },
    NonFiniteFloat,
    ZeroEpsilon,
}

pub struct BlockIndexWriter;

impl BlockIndexWriter {
    pub fn encode_pgm(_index: &PgmIndex) -> Vec<u8> {
        unimplemented!("TDD stub: implemented in PR 7")
    }
}

/// Zero-copy borrowed view over a serialized SSTable PGM block index.
#[derive(Debug, Clone, Copy)]
pub struct SstableBlockIndex<'a> {
    _bytes: &'a [u8],
}

impl<'a> SstableBlockIndex<'a> {
    pub fn from_bytes(_bytes: &'a [u8]) -> Result<Self, SstableError> {
        unimplemented!("TDD stub: implemented in PR 7")
    }

    pub fn epsilon(&self) -> usize {
        unimplemented!("TDD stub: implemented in PR 7")
    }

    pub fn num_keys(&self) -> usize {
        unimplemented!("TDD stub: implemented in PR 7")
    }

    pub fn num_segments(&self) -> usize {
        unimplemented!("TDD stub: implemented in PR 7")
    }

    pub fn predict_block_range(&self, _target: u64) -> RangeInclusive<usize> {
        unimplemented!("TDD stub: implemented in PR 7")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockDescriptor {
    pub block_id: u32,
    pub min_key: u64,
    pub max_key: u64,
    pub byte_offset: u64,
    pub compressed_size: u32,
}

#[derive(Debug, Clone)]
pub struct ColumnarBlockIndex {
    _blocks: Vec<BlockDescriptor>,
}

impl ColumnarBlockIndex {
    pub fn new(_blocks: Vec<BlockDescriptor>, _epsilon: usize) -> Self {
        unimplemented!("TDD stub: implemented in PR 7")
    }

    pub fn locate_candidate_blocks(&self, _target_key: u64) -> &[BlockDescriptor] {
        unimplemented!("TDD stub: implemented in PR 7")
    }
}
