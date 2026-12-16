use learned_index_lab::{BorrowedPgmIndex, MmapError, MmapKeys};
use std::fs;
use std::path::PathBuf;

fn temp_file_path(name: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "learned_index_lab_{}_{}.bin",
        std::process::id(),
        name
    ));
    path
}

fn write_sosd_file(path: &PathBuf, keys: &[u64]) {
    let mut bytes = Vec::with_capacity(8 + keys.len() * 8);
    bytes.extend_from_slice(&(keys.len() as u64).to_le_bytes());
    for &k in keys {
        bytes.extend_from_slice(&k.to_le_bytes());
    }
    fs::write(path, bytes).expect("failed to write test SOSD file");
}

#[test]
#[ignore = "TDD: implemented in PR 5"]
fn test_mmap_valid_sosd_binary_and_borrowed_pgm_zero_copy() {
    let path = temp_file_path("valid_sosd");
    let keys: Vec<u64> = (0..4_096).map(|i| i * 13 + 7).collect();
    write_sosd_file(&path, &keys);

    let mapped = MmapKeys::open(&path).expect("valid SOSD file should map cleanly");
    assert_eq!(mapped.len(), keys.len());
    assert_eq!(mapped.as_slice(), keys.as_slice());

    let pgm = BorrowedPgmIndex::build(&mapped, 16);
    assert_eq!(pgm.data.as_ptr(), mapped.as_slice().as_ptr());
    assert_eq!(pgm.find(keys[0]), Some(0));
    assert_eq!(pgm.find(keys[2_000]), Some(2_000));
    assert_eq!(pgm.find(keys[4_095]), Some(4_095));
    assert_eq!(pgm.find(keys[100] + 1), None);
    assert_eq!(pgm.lower_bound(keys[500] - 1), 500);
    assert_eq!(pgm.range(keys[10]..=keys[20]), &keys[10..=20]);

    drop(pgm);
    drop(mapped);
    let _ = fs::remove_file(&path);
}

#[test]
#[ignore = "TDD: implemented in PR 5"]
fn test_mmap_security_malformed_truncated_overflow_and_unsorted_files() {
    // 1. Empty file
    let empty_path = temp_file_path("empty");
    fs::write(&empty_path, []).unwrap();
    assert!(matches!(
        MmapKeys::open(&empty_path),
        Err(MmapError::EmptyFile)
    ));
    let _ = fs::remove_file(&empty_path);

    // 2. Truncated header (< 8 bytes)
    let short_hdr = temp_file_path("short_hdr");
    fs::write(&short_hdr, [1, 2, 3, 4]).unwrap();
    assert!(matches!(
        MmapKeys::open(&short_hdr),
        Err(MmapError::TruncatedHeader)
    ));
    let _ = fs::remove_file(&short_hdr);

    // 3. Security: integer overflow in header count (N = u64::MAX / 8 + 1)
    let overflow_path = temp_file_path("overflow_count");
    let evil_count: u64 = (u64::MAX / 8) + 1;
    fs::write(&overflow_path, evil_count.to_le_bytes()).unwrap();
    assert!(matches!(
        MmapKeys::open(&overflow_path),
        Err(MmapError::SizeOverflow)
    ));
    let _ = fs::remove_file(&overflow_path);

    // 4. Truncated payload (header claims 100 keys, only 2 present)
    let trunc_path = temp_file_path("trunc_payload");
    let mut trunc_bytes = Vec::new();
    trunc_bytes.extend_from_slice(&100u64.to_le_bytes());
    trunc_bytes.extend_from_slice(&10u64.to_le_bytes());
    trunc_bytes.extend_from_slice(&20u64.to_le_bytes());
    fs::write(&trunc_path, trunc_bytes).unwrap();
    assert!(matches!(
        MmapKeys::open(&trunc_path),
        Err(MmapError::SizeMismatch { .. })
    ));
    let _ = fs::remove_file(&trunc_path);

    // 5. Trailing unaligned bytes
    let unaligned_path = temp_file_path("unaligned_payload");
    let mut unaligned_bytes = Vec::new();
    unaligned_bytes.extend_from_slice(&1u64.to_le_bytes());
    unaligned_bytes.extend_from_slice(&42u64.to_le_bytes());
    unaligned_bytes.push(0xFF);
    fs::write(&unaligned_path, unaligned_bytes).unwrap();
    assert!(matches!(
        MmapKeys::open(&unaligned_path),
        Err(MmapError::UnalignedPayload | MmapError::SizeMismatch { .. })
    ));
    let _ = fs::remove_file(&unaligned_path);

    // 6. Unsorted untrusted binary dataset
    let unsorted_path = temp_file_path("unsorted");
    write_sosd_file(&unsorted_path, &[10, 50, 30, 100]);
    assert!(matches!(
        MmapKeys::open(&unsorted_path),
        Err(MmapError::UnsortedData)
    ));
    let _ = fs::remove_file(&unsorted_path);

    // 7. Directory path rejected cleanly
    assert!(MmapKeys::open(std::env::temp_dir()).is_err());
}
