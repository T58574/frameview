use becomeimage_codecs::cache::{ThumbnailCache, ThumbnailRecord};
use becomeimage_codecs::scanner::{scan_directory, MediaCategory};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};
use tempfile::tempdir;

#[test]
fn scanner_identifies_media_and_respects_recursive_flag() {
    let dir = tempdir().expect("create temp dir");
    let sub = dir.path().join("sub");
    fs::create_dir(&sub).unwrap();

    let img1 = dir.path().join("photo1.jpg");
    let vid1 = dir.path().join("video1.mp4");
    let aud1 = dir.path().join("song1.flac");
    let txt = dir.path().join("ignore.txt");
    let img2 = sub.join("nested.png");

    fs::write(&img1, b"fake jpg").unwrap();
    fs::write(&vid1, b"fake mp4").unwrap();
    fs::write(&aud1, b"fake flac").unwrap();
    fs::write(&txt, b"ignore me").unwrap();
    fs::write(&img2, b"nested png").unwrap();

    // Flat scan
    let flat_items = scan_directory(dir.path(), false);
    assert_eq!(flat_items.len(), 3, "Flat scan should find 3 media items");
    assert!(flat_items.iter().any(|i| i.category == MediaCategory::Image));
    assert!(flat_items.iter().any(|i| i.category == MediaCategory::Video));
    assert!(flat_items.iter().any(|i| i.category == MediaCategory::Audio));
    assert!(!flat_items.iter().any(|i| i.path == img2));

    // Recursive scan
    let recursive_items = scan_directory(dir.path(), true);
    assert_eq!(recursive_items.len(), 4, "Recursive scan should find 4 media items");
    assert!(recursive_items.iter().any(|i| i.path == img2));
}

#[test]
fn redb_cache_stores_and_retrieves_thumbnails_with_timestamp_invalidation() {
    let dir = tempdir().expect("create temp dir");
    let db_path = dir.path().join("thumbnails.redb");

    let cache = ThumbnailCache::open(&db_path).expect("open redb cache");

    let test_path = dir.path().join("sample.jpg");
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();

    let record = ThumbnailRecord {
        width: 128,
        height: 96,
        orig_width: 1920,
        orig_height: 1080,
        rgba8: vec![255; 128 * 96 * 4],
    };

    // Store in cache
    cache.insert(&test_path, now, 128, &record).expect("insert thumbnail");

    // Retrieve matching timestamp
    let cached = cache.get(&test_path, now, 128);
    assert!(cached.is_some(), "Should retrieve cached record");
    let hit = cached.unwrap();
    assert_eq!(hit.width, 128);
    assert_eq!(hit.height, 96);
    assert_eq!(hit.orig_width, 1920);

    // Stale timestamp (simulating file modification) -> cache miss
    let stale = cache.get(&test_path, now + 10, 128);
    assert!(stale.is_none(), "Modified file must invalidate cache key");
}

#[test]
fn test_rejects_corrupted_record_with_mismatched_byte_length() {
    // Construct bytes with width=160, height=160, but rgba8 of 10 bytes instead of 102,400
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&160_u32.to_le_bytes());
    bytes.extend_from_slice(&160_u32.to_le_bytes());
    bytes.extend_from_slice(&1920_u32.to_le_bytes());
    bytes.extend_from_slice(&1080_u32.to_le_bytes());
    bytes.extend_from_slice(&[0_u8; 10]); // Mismatched!

    let parsed = ThumbnailRecord::from_bytes(&bytes);
    assert!(parsed.is_none(), "Corrupted record with mismatched length must be rejected");
}
