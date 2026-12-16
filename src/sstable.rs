//! Zero-copy SSTable block index codec (Bourbon model) and columnar zone-map pruning.

use crate::pgm::PgmIndex;
use std::ops::RangeInclusive;

pub const MAGIC: [u8; 4] = *b"PGM1";
pub const SCHEMA_VERSION: u16 = 1;
const HEADER_LEN: usize = 32;
const SEGMENT_BYTES: usize = 24;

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

impl std::fmt::Display for SstableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TruncatedHeader => write!(f, "SSTable block index header is truncated"),
            Self::InvalidMagic(m) => write!(f, "invalid SSTable magic bytes: {m:?}"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported SSTable schema version: {v}"),
            Self::SegmentCountOverflow => write!(f, "SSTable segment count overflows byte size"),
            Self::TruncatedPayload => write!(f, "SSTable block index payload length mismatch"),
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "SSTable checksum mismatch: expected 0x{expected:08x}, got 0x{actual:08x}"
                )
            }
            Self::NonFiniteFloat => {
                write!(
                    f,
                    "SSTable segment contains non-finite floating-point value"
                )
            }
            Self::ZeroEpsilon => write!(f, "SSTable epsilon must be >= 1"),
        }
    }
}

impl std::error::Error for SstableError {}

/// Standard IEEE 802.3 CRC32 (zero dependencies).
fn crc32_ieee(slices: &[&[u8]]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for slice in slices {
        for &byte in *slice {
            crc ^= byte as u32;
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
    }
    !crc
}

pub struct BlockIndexWriter;

impl BlockIndexWriter {
    /// Encodes a `PgmIndex` (metadata segments only) into a versioned, checksummed binary buffer.
    pub fn encode_pgm(index: &PgmIndex) -> Vec<u8> {
        let num_segments = index.segments.len() as u64;
        let num_keys = index.data.len() as u64;
        let epsilon = u32::try_from(index.epsilon).unwrap_or(u32::MAX);

        let total_len = HEADER_LEN + index.segments.len() * SEGMENT_BYTES;
        let mut out = Vec::with_capacity(total_len);

        out.extend_from_slice(&MAGIC); // 0..4
        out.extend_from_slice(&SCHEMA_VERSION.to_le_bytes()); // 4..6
        out.extend_from_slice(&0u16.to_le_bytes()); // 6..8 (flags)
        out.extend_from_slice(&epsilon.to_le_bytes()); // 8..12
        out.extend_from_slice(&num_keys.to_le_bytes()); // 12..20
        out.extend_from_slice(&num_segments.to_le_bytes()); // 20..28
        out.extend_from_slice(&0u32.to_le_bytes()); // 28..32 (checksum placeholder)

        for seg in &index.segments {
            out.extend_from_slice(&seg.key.to_le_bytes());
            out.extend_from_slice(&seg.slope.to_le_bytes());
            out.extend_from_slice(&seg.intercept.to_le_bytes());
        }

        let checksum = crc32_ieee(&[&out[0..28], &out[HEADER_LEN..]]);
        out[28..32].copy_from_slice(&checksum.to_le_bytes());
        out
    }
}

/// Zero-copy borrowed view over a serialized SSTable PGM block index.
///
/// Decodes little-endian fields directly via `from_le_bytes` so arbitrarily aligned
/// byte slices are supported safely without pointer casts.
#[derive(Debug, Clone, Copy)]
pub struct SstableBlockIndex<'a> {
    payload: &'a [u8],
    epsilon: usize,
    num_keys: usize,
    num_segments: usize,
}

impl<'a> SstableBlockIndex<'a> {
    pub fn from_bytes(bytes: &'a [u8]) -> Result<Self, SstableError> {
        if bytes.len() < HEADER_LEN {
            return Err(SstableError::TruncatedHeader);
        }

        let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if magic != MAGIC {
            return Err(SstableError::InvalidMagic(magic));
        }

        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != SCHEMA_VERSION {
            return Err(SstableError::UnsupportedVersion(version));
        }

        let epsilon_u32 = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        if epsilon_u32 == 0 {
            return Err(SstableError::ZeroEpsilon);
        }

        let num_keys_u64 = u64::from_le_bytes([
            bytes[12], bytes[13], bytes[14], bytes[15], bytes[16], bytes[17], bytes[18], bytes[19],
        ]);
        let num_segments_u64 = u64::from_le_bytes([
            bytes[20], bytes[21], bytes[22], bytes[23], bytes[24], bytes[25], bytes[26], bytes[27],
        ]);
        let expected_crc = u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]);

        let payload_len_u64 = num_segments_u64
            .checked_mul(SEGMENT_BYTES as u64)
            .ok_or(SstableError::SegmentCountOverflow)?;
        let total_len_u64 = payload_len_u64
            .checked_add(HEADER_LEN as u64)
            .ok_or(SstableError::SegmentCountOverflow)?;
        let total_len =
            usize::try_from(total_len_u64).map_err(|_| SstableError::SegmentCountOverflow)?;
        let num_segments =
            usize::try_from(num_segments_u64).map_err(|_| SstableError::SegmentCountOverflow)?;
        let num_keys =
            usize::try_from(num_keys_u64).map_err(|_| SstableError::SegmentCountOverflow)?;

        if bytes.len() != total_len {
            return Err(SstableError::TruncatedPayload);
        }

        let payload = &bytes[HEADER_LEN..];
        let actual_crc = crc32_ieee(&[&bytes[0..28], payload]);
        if actual_crc != expected_crc {
            return Err(SstableError::ChecksumMismatch {
                expected: expected_crc,
                actual: actual_crc,
            });
        }

        // Validate every floating-point segment parameter is finite.
        for seg_idx in 0..num_segments {
            let (_, slope, intercept) = Self::read_segment_raw(payload, seg_idx);
            if !slope.is_finite() || !intercept.is_finite() {
                return Err(SstableError::NonFiniteFloat);
            }
        }

        Ok(Self {
            payload,
            epsilon: epsilon_u32 as usize,
            num_keys,
            num_segments,
        })
    }

    #[inline]
    fn read_segment_raw(payload: &[u8], idx: usize) -> (u64, f64, f64) {
        let base = idx * SEGMENT_BYTES;
        let key = u64::from_le_bytes([
            payload[base],
            payload[base + 1],
            payload[base + 2],
            payload[base + 3],
            payload[base + 4],
            payload[base + 5],
            payload[base + 6],
            payload[base + 7],
        ]);
        let slope = f64::from_le_bytes([
            payload[base + 8],
            payload[base + 9],
            payload[base + 10],
            payload[base + 11],
            payload[base + 12],
            payload[base + 13],
            payload[base + 14],
            payload[base + 15],
        ]);
        let intercept = f64::from_le_bytes([
            payload[base + 16],
            payload[base + 17],
            payload[base + 18],
            payload[base + 19],
            payload[base + 20],
            payload[base + 21],
            payload[base + 22],
            payload[base + 23],
        ]);
        (key, slope, intercept)
    }

    #[inline]
    pub fn epsilon(&self) -> usize {
        self.epsilon
    }

    #[inline]
    pub fn num_keys(&self) -> usize {
        self.num_keys
    }

    #[inline]
    pub fn num_segments(&self) -> usize {
        self.num_segments
    }

    /// Predicts the inclusive index corridor `[low..=high]` containing `target` (if present).
    pub fn predict_block_range(&self, target: u64) -> RangeInclusive<usize> {
        if self.num_keys == 0 || self.num_segments == 0 {
            return 0..=0;
        }

        // Binary search over serialized segments without allocating.
        let mut lo = 0usize;
        let mut hi = self.num_segments;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let (seg_key, _, _) = Self::read_segment_raw(self.payload, mid);
            if seg_key <= target {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let seg_idx = lo.saturating_sub(1);
        let (seg_key, slope, intercept) = Self::read_segment_raw(self.payload, seg_idx);

        let dx = target.saturating_sub(seg_key) as f64;
        let approx = (intercept + slope * dx).round() as isize;
        let eps = self.epsilon as isize;
        let max_idx = (self.num_keys - 1) as isize;

        let low = approx.saturating_sub(eps).clamp(0, max_idx) as usize;
        let high = approx.saturating_add(eps).clamp(0, max_idx) as usize;
        low..=high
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
    sparse_index: PgmIndex,
    blocks: Vec<BlockDescriptor>,
}

impl ColumnarBlockIndex {
    pub fn new(blocks: Vec<BlockDescriptor>, epsilon: usize) -> Self {
        let boundary_keys: Vec<u64> = blocks.iter().map(|b| b.min_key).collect();
        let sparse_index = PgmIndex::build(boundary_keys, epsilon.max(1));
        Self {
            sparse_index,
            blocks,
        }
    }

    pub fn locate_candidate_blocks(&self, target_key: u64) -> &[BlockDescriptor] {
        if self.blocks.is_empty() {
            return &[];
        }
        let lb = self.sparse_index.lower_bound(target_key);
        let candidate_idx = lb.saturating_sub(1);
        let end = (candidate_idx + 2).min(self.blocks.len());
        &self.blocks[candidate_idx..end]
    }
}
