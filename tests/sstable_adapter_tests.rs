use learned_index_lab::sstable::{MAGIC, SCHEMA_VERSION};
use learned_index_lab::{
    BlockDescriptor, BlockIndexWriter, ColumnarBlockIndex, PgmIndex, SstableBlockIndex,
    SstableError,
};

#[test]
#[ignore = "TDD: implemented in PR 7"]
fn test_sstable_roundtrip_unaligned_zero_copy_and_columnar_pruning() {
    let data: Vec<u64> = (0..5_000).map(|i| i * 9 + (i / 100) * 50).collect();
    let pgm = PgmIndex::build(data.clone(), 8);
    let encoded = BlockIndexWriter::encode_pgm(&pgm);

    // Security: intentionally place payload at +1 byte unaligned offset
    let mut unaligned = vec![0xAAu8];
    unaligned.extend_from_slice(&encoded);
    let view = SstableBlockIndex::from_bytes(&unaligned[1..])
        .expect("unaligned valid SSTable buffer must deserialize safely");

    assert_eq!(view.epsilon(), 8);
    assert_eq!(view.num_keys(), data.len());
    assert_eq!(view.num_segments(), pgm.segments.len());

    for (pos, &key) in data.iter().enumerate().step_by(13) {
        let range = view.predict_block_range(key);
        assert!(
            range.contains(&pos),
            "predicted range {:?} must contain true position {} for key {}",
            range,
            pos,
            key
        );
    }

    // ColumnarBlockIndex zone map pruning
    let blocks: Vec<BlockDescriptor> = (0..128)
        .map(|id| BlockDescriptor {
            block_id: id,
            min_key: (id as u64) * 10_000,
            max_key: (id as u64) * 10_000 + 9_999,
            byte_offset: (id as u64) * 4096,
            compressed_size: 4096,
        })
        .collect();
    let columnar = ColumnarBlockIndex::new(blocks, 4);
    let candidates = columnar.locate_candidate_blocks(425_000);
    assert!(candidates.iter().any(|b| b.block_id == 42));
}

#[test]
#[ignore = "TDD: implemented in PR 7"]
fn test_sstable_security_corrupted_headers_overflow_and_nan_rejection() {
    let pgm = PgmIndex::build((0..100).map(|i| i * 5).collect(), 4);
    let valid = BlockIndexWriter::encode_pgm(&pgm);
    assert_eq!(&valid[0..4], &MAGIC);
    assert_eq!(u16::from_le_bytes([valid[4], valid[5]]), SCHEMA_VERSION);

    // 1. Truncated header
    assert_eq!(
        SstableBlockIndex::from_bytes(&valid[..8]).unwrap_err(),
        SstableError::TruncatedHeader
    );

    // 2. Invalid magic
    let mut bad_magic = valid.clone();
    bad_magic[0] = b'X';
    assert!(matches!(
        SstableBlockIndex::from_bytes(&bad_magic),
        Err(SstableError::InvalidMagic(_))
    ));

    // 3. Unsupported schema version
    let mut bad_ver = valid.clone();
    bad_ver[4..6].copy_from_slice(&99u16.to_le_bytes());
    assert_eq!(
        SstableBlockIndex::from_bytes(&bad_ver).unwrap_err(),
        SstableError::UnsupportedVersion(99)
    );

    // 4. Segment count overflow (num_segments = u64::MAX)
    let mut overflow = valid.clone();
    overflow[20..28].copy_from_slice(&u64::MAX.to_le_bytes());
    assert_eq!(
        SstableBlockIndex::from_bytes(&overflow).unwrap_err(),
        SstableError::SegmentCountOverflow
    );

    // 5. Single-bit flip in payload detected by checksum
    let mut flipped = valid.clone();
    let last_idx = flipped.len() - 1;
    flipped[last_idx] ^= 0x01;
    assert!(matches!(
        SstableBlockIndex::from_bytes(&flipped),
        Err(SstableError::ChecksumMismatch { .. })
    ));

    // 6. Truncated payload
    assert!(matches!(
        SstableBlockIndex::from_bytes(&valid[..valid.len() - 4]),
        Err(SstableError::TruncatedPayload)
    ));
}
