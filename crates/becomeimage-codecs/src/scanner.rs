use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaCategory {
    Image,
    Video,
    Audio,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaItem {
    pub path: PathBuf,
    pub category: MediaCategory,
    pub file_size: u64,
    pub modified_timestamp_secs: u64,
}

pub fn is_supported_extension(ext: &str) -> Option<MediaCategory> {
    let lower = ext.to_ascii_lowercase();
    match lower.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "tiff" | "tif" | "tga" | "webp" | "ico"
        | "pnm" | "qoi" | "jxl" | "avif" | "avifs" | "exr" | "hdr" | "heic" | "heif" | "hif" => {
            Some(MediaCategory::Image)
        }
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "ts" | "m4v" | "3gp" => {
            Some(MediaCategory::Video)
        }
        "mp3" | "flac" | "ogg" | "wav" | "aac" | "m4a" | "ape" => Some(MediaCategory::Audio),
        _ => None,
    }
}

pub fn scan_directory<P: AsRef<Path>>(dir: P, recursive: bool) -> Vec<MediaItem> {
    let mut items = Vec::new();
    scan_dir_internal(dir.as_ref(), recursive, &mut items);
    // Sort by modified timestamp descending (newest first, as in Windows Photos)
    items.sort_by(|a, b| b.modified_timestamp_secs.cmp(&a.modified_timestamp_secs));
    items
}

fn scan_dir_internal(dir: &Path, recursive: bool, items: &mut Vec<MediaItem>) {
    let read_dir = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => return,
    };

    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if recursive {
                scan_dir_internal(&path, true, items);
            }
        } else if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
            if let Some(category) = is_supported_extension(ext) {
                let metadata = entry.metadata().ok();
                let file_size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
                let modified_timestamp_secs = metadata
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);

                items.push(MediaItem {
                    path,
                    category,
                    file_size,
                    modified_timestamp_secs,
                });
            }
        }
    }
}
