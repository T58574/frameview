//! GPU texture management and caching for thumbnails and full-resolution view.

use becomeimage_codecs::{
    ImageDecoder, MediaCategory, MediaItem, PreloadBuffer, ThumbnailCache, ThumbnailRecord,
};
use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MAX_CACHED_TEXTURES: usize = 400;

#[derive(Default)]
pub struct TextureManager {
    /// Cached textures: (path, size_tag) -> (mtime, TextureHandle)
    /// size_tag = target_size for thumbnails, 0 for full-resolution
    textures: HashMap<(PathBuf, u32), (u64, TextureHandle)>,
}

impl TextureManager {
    pub fn new() -> Self {
        Self {
            textures: HashMap::new(),
        }
    }

    /// Clear all loaded textures (e.g. when switching directory)
    pub fn clear(&mut self) {
        self.textures.clear();
    }

    /// Prune textures if cache exceeds limit
    pub fn prune_if_needed(&mut self) {
        if self.textures.len() > MAX_CACHED_TEXTURES {
            // Keep roughly half
            let keys: Vec<(PathBuf, u32)> = self.textures.keys().cloned().collect();
            for key in keys.into_iter().take(MAX_CACHED_TEXTURES / 2) {
                self.textures.remove(&key);
            }
        }
    }

    /// Retrieves an existing GPU thumbnail texture or decodes & uploads it.
    pub fn get_or_load_thumbnail(
        &mut self,
        ctx: &egui::Context,
        item: &MediaItem,
        target_size: u32,
        db_cache: &Option<ThumbnailCache>,
    ) -> Option<TextureHandle> {
        let key = (item.path.clone(), target_size);

        // Check in-memory GPU texture cache
        if let Some((mtime, handle)) = self.textures.get(&key)
            && *mtime == item.modified_timestamp_secs
        {
            return Some(handle.clone());
        }

        // Try reading from persistent redb cache
        if let Some(db) = db_cache
            && let Some(record) = db.get(&item.path, item.modified_timestamp_secs, target_size)
        {
            let color_image = ColorImage::from_rgba_unmultiplied(
                [record.width as usize, record.height as usize],
                &record.rgba8,
            );
            let handle = ctx.load_texture(
                format!("thumb_{}_{}", item.path.display(), target_size),
                color_image,
                TextureOptions::LINEAR,
            );
            self.prune_if_needed();
            self.textures.insert(key, (item.modified_timestamp_secs, handle.clone()));
            return Some(handle);
        }

        // On miss: decode media
        match item.category {
            MediaCategory::Image => {
                if let Ok(decoded) = ImageDecoder::decode_file(&item.path) {
                    let w = decoded.width.min(target_size);
                    let h = decoded.height.min(target_size);

                    let record = ThumbnailRecord {
                        width: w,
                        height: h,
                        orig_width: decoded.width,
                        orig_height: decoded.height,
                        rgba8: decoded.rgba8.clone(),
                    };

                    // Save to redb cache
                    if let Some(db) = db_cache {
                        let _ = db.insert(&item.path, item.modified_timestamp_secs, target_size, &record);
                    }

                    let color_image = ColorImage::from_rgba_unmultiplied(
                        [decoded.width as usize, decoded.height as usize],
                        &decoded.rgba8,
                    );
                    let handle = ctx.load_texture(
                        format!("thumb_{}_{}", item.path.display(), target_size),
                        color_image,
                        TextureOptions::LINEAR,
                    );
                    self.prune_if_needed();
                    self.textures.insert(key, (item.modified_timestamp_secs, handle.clone()));
                    return Some(handle);
                }
            }
            MediaCategory::Audio => {
                // If audio has embedded cover art, try to extract it
                if let Ok(meta) = becomeimage_audio::extract_metadata(&item.path)
                    && let Some(cover) = meta.cover_art
                    && let Ok(decoded) = ImageDecoder::decode_bytes(&cover.data, None)
                {
                    let color_image = ColorImage::from_rgba_unmultiplied(
                        [decoded.width as usize, decoded.height as usize],
                        &decoded.rgba8,
                    );
                    let handle = ctx.load_texture(
                        format!("thumb_audio_{}", item.path.display()),
                        color_image,
                        TextureOptions::LINEAR,
                    );
                    self.prune_if_needed();
                    self.textures.insert(key, (item.modified_timestamp_secs, handle.clone()));
                    return Some(handle);
                }
                // Generate sleek procedural audio card placeholder
                let handle = self.create_solid_badge_texture(ctx, [128, 128], Color32::from_rgb(0x1a, 0x3d, 0x54));
                self.textures.insert(key, (item.modified_timestamp_secs, handle.clone()));
                return Some(handle);
            }
            MediaCategory::Video => {
                // Procedural video card placeholder
                let handle = self.create_solid_badge_texture(ctx, [128, 128], Color32::from_rgb(0x28, 0x22, 0x3d));
                self.textures.insert(key, (item.modified_timestamp_secs, handle.clone()));
                return Some(handle);
            }
        }

        None
    }

    /// Retrieves or decodes the full-resolution image texture for single-media view.
    pub fn get_or_load_full_image(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        preload_buffer: &PreloadBuffer,
    ) -> Option<TextureHandle> {
        let key = (path.to_path_buf(), 0);

        if let Some((_mtime, handle)) = self.textures.get(&key) {
            return Some(handle.clone());
        }

        // Try preload cache
        let decoded = if let Some(buf) = preload_buffer.get_cached(path) {
            Some(buf)
        } else {
            ImageDecoder::decode_file(path).ok().map(Arc::new)
        };

        if let Some(img) = decoded {
            let color_image = ColorImage::from_rgba_unmultiplied(
                [img.width as usize, img.height as usize],
                &img.rgba8,
            );
            let handle = ctx.load_texture(
                format!("full_{}", path.display()),
                color_image,
                TextureOptions::LINEAR,
            );
            self.prune_if_needed();
            self.textures.insert(key, (0, handle.clone()));
            return Some(handle);
        }

        None
    }

    fn create_solid_badge_texture(
        &self,
        ctx: &egui::Context,
        size: [usize; 2],
        color: Color32,
    ) -> TextureHandle {
        let pixels = vec![color; size[0] * size[1]];
        let color_image = ColorImage {
            size,
            pixels,
        };
        ctx.load_texture("badge_solid", color_image, TextureOptions::NEAREST)
    }
}
