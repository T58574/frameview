use becomeimage_codecs::decoder::ImageDecoder;
use becomeimage_codecs::metadata::MetadataExtractor;
use becomeimage_codecs::preload::PreloadBuffer;
use image::{ImageBuffer, ImageFormat, Rgb, Rgba};
use std::io::Cursor;
use std::time::Duration;

fn create_synthetic_png(width: u32, height: u32) -> Vec<u8> {
    let img: ImageBuffer<Rgba<u8>, Vec<u8>> = ImageBuffer::from_pixel(width, height, Rgba([255, 0, 128, 255]));
    let mut buffer = Vec::new();
    img.write_to(&mut Cursor::new(&mut buffer), ImageFormat::Png).expect("encode png");
    buffer
}

fn create_synthetic_jpeg(width: u32, height: u32) -> Vec<u8> {
    let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_pixel(width, height, Rgb([10, 200, 30]));
    let mut buffer = Vec::new();
    img.write_to(&mut Cursor::new(&mut buffer), ImageFormat::Jpeg).expect("encode jpeg");
    buffer
}

#[test]
fn decodes_synthetic_png_and_jpeg_to_rgba8() {
    let png_bytes = create_synthetic_png(64, 48);
    let decoded_png = ImageDecoder::decode_bytes(&png_bytes, Some("png")).expect("decode png");
    assert_eq!(decoded_png.width, 64);
    assert_eq!(decoded_png.height, 48);
    assert_eq!(decoded_png.rgba8.len(), 64 * 48 * 4);
    assert_eq!(decoded_png.rgba8[0], 255);
    assert_eq!(decoded_png.rgba8[1], 0);
    assert_eq!(decoded_png.rgba8[2], 128);
    assert_eq!(decoded_png.rgba8[3], 255);

    let jpeg_bytes = create_synthetic_jpeg(32, 32);
    let decoded_jpeg = ImageDecoder::decode_bytes(&jpeg_bytes, Some("jpg")).expect("decode jpeg");
    assert_eq!(decoded_jpeg.width, 32);
    assert_eq!(decoded_jpeg.height, 32);
    assert_eq!(decoded_jpeg.rgba8.len(), 32 * 32 * 4);
}

#[test]
fn protects_against_decompression_bomb() {
    // Maliciously huge dimensions check
    let res = ImageDecoder::check_dimensions_safety(40_000, 40_000);
    assert!(res.is_err(), "Exceeding dimension safety boundary must return error");
}

#[test]
fn extracts_basic_metadata_correctly() {
    let png_bytes = create_synthetic_png(120, 80);
    let meta = MetadataExtractor::extract(&png_bytes, Some("png"));
    assert_eq!(meta.width, 120);
    assert_eq!(meta.height, 80);
    assert_eq!(meta.format.to_lowercase(), "png");
}

#[test]
fn preload_buffer_proactively_caches_adjacent_items() {
    let dir = tempfile::tempdir().expect("create temp dir");
    let file1 = dir.path().join("img1.png");
    let file2 = dir.path().join("img2.png");
    let file3 = dir.path().join("img3.png");

    std::fs::write(&file1, create_synthetic_png(10, 10)).unwrap();
    std::fs::write(&file2, create_synthetic_png(10, 10)).unwrap();
    std::fs::write(&file3, create_synthetic_png(10, 10)).unwrap();

    let playlist = vec![file1.clone(), file2.clone(), file3.clone()];
    let buffer = PreloadBuffer::new(4);

    // Focus on index 1 (img2)
    buffer.request_focus(&playlist, 1);

    // Give background worker brief time to decode adjacent files
    std::thread::sleep(Duration::from_millis(150));

    // img2 (current), img1 (prev), img3 (next) should now be in cache
    let cached2 = buffer.get_cached(&file2);
    assert!(cached2.is_some(), "Current focused image should be cached");

    let cached1 = buffer.get_cached(&file1);
    assert!(cached1.is_some(), "Previous image should be prefetched in preload buffer");

    let cached3 = buffer.get_cached(&file3);
    assert!(cached3.is_some(), "Next image should be prefetched in preload buffer");
}

#[test]
fn extracts_video_poster_with_procedural_fallback_and_caching() {
    let dir = tempfile::tempdir().expect("create temp dir");
    let video_file = dir.path().join("2026-10-25_19-17-06_iKGjo69PWOg.mp4");
    std::fs::write(&video_file, b"dummy video bytes").expect("write dummy video");

    let poster = becomeimage_codecs::extract_video_poster(&video_file, 256).expect("extract poster");
    assert!(poster.width > 0);
    assert!(poster.height > 0);
    assert_eq!(poster.rgba8.len(), (poster.width as usize) * (poster.height as usize) * 4);
    assert!(poster.width <= 256);
    assert!(poster.height <= 256);

    // Verify ThumbnailRecord creation and database caching
    let record = becomeimage_codecs::ThumbnailRecord {
        width: poster.width,
        height: poster.height,
        orig_width: poster.width,
        orig_height: poster.height,
        rgba8: poster.rgba8.clone(),
    };
    let cache_file = dir.path().join("thumb.db");
    let cache = becomeimage_codecs::ThumbnailCache::open(&cache_file).expect("open cache");
    cache.insert(&video_file, 1000, 256, &record).expect("insert record");

    let retrieved = cache.get(&video_file, 1000, 256).expect("get cached record");
    assert_eq!(retrieved.width, poster.width);
    assert_eq!(retrieved.height, poster.height);
    assert_eq!(retrieved.rgba8, poster.rgba8);
}
