use crate::date_utils::{format_human_date, timestamp_to_year};
use crate::texture_manager::TextureManager;
use becomeimage_audio::CarAudioStateMachine;
use becomeimage_codecs::{
    scan_directory, ImageDecoder, ImageMetadata, MediaCategory, MediaItem, MetadataExtractor,
    PreloadBuffer, ThumbnailCache, ThumbnailRecord,
};
use becomeimage_core::{PortablePaths, Settings};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Gallery,
    SingleViewer(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    DateDescending,
    DateAscending,
    NameAscending,
    NameDescending,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateGroup {
    pub date_label: String,
    pub year: u32,
    pub items: Vec<usize>, // Indices into state.media_items
}

/// Active video playback session encapsulating background pipeline, frame channel, and texture.
pub struct VideoPlaybackSession {
    pub pipeline: becomeimage_video::VideoPipeline,
    pub frame_rx: crossbeam_channel::Receiver<becomeimage_video::VideoFrame>,
    pub current_frame_texture: Option<eframe::egui::TextureHandle>,
    pub frame_size: [u32; 2],
    pub duration: Duration,
}

pub struct AppState {
    pub view_mode: ViewMode,
    pub media_items: Vec<MediaItem>,
    pub filtered_indices: Vec<usize>,
    pub date_groups: Vec<DateGroup>,
    pub current_directory: Option<PathBuf>,
    pub folder_input: String,
    pub search_query: String,
    pub sort_order: SortOrder,
    pub grid_item_size: f32,
    pub settings: Settings,
    pub portable_paths: PortablePaths,
    pub preload_buffer: PreloadBuffer,
    pub thumbnail_cache: Option<ThumbnailCache>,
    pub texture_manager: TextureManager,
    pub sidebar_open: bool,
    pub show_settings_modal: bool,
    pub car_audio_state: CarAudioStateMachine,
    pub last_interaction: Instant,
    pub overlay_visible: bool,
    pub zoom: f32,
    pub pan_offset: [f32; 2],
    pub rotation_degrees: i32,
    pub selected_item_metadata: Option<ImageMetadata>,
    pub is_playing: bool,
    pub playback_position: Duration,
    pub video_session: Option<VideoPlaybackSession>,
}

impl AppState {
    pub fn new(paths: PortablePaths) -> Self {
        let settings = Settings::load_or_default(&paths.settings_file);
        let thumbnail_cache = ThumbnailCache::open(&paths.thumbnail_db_file).ok();
        let preload_buffer = PreloadBuffer::new(10);
        let car_audio_threshold = settings.car_audio_threshold_seconds;

        let car_audio_state = CarAudioStateMachine::new(std::time::Duration::from_secs_f64(car_audio_threshold));

        let mut state = Self {
            view_mode: ViewMode::Gallery,
            media_items: Vec::new(),
            filtered_indices: Vec::new(),
            date_groups: Vec::new(),
            current_directory: None,
            folder_input: String::new(),
            search_query: String::new(),
            sort_order: SortOrder::DateDescending,
            grid_item_size: 160.0,
            settings,
            portable_paths: paths,
            preload_buffer,
            thumbnail_cache,
            texture_manager: TextureManager::new(),
            sidebar_open: true,
            show_settings_modal: false,
            car_audio_state,
            last_interaction: Instant::now(),
            overlay_visible: true,
            zoom: 1.0,
            pan_offset: [0.0, 0.0],
            rotation_degrees: 0,
            selected_item_metadata: None,
            is_playing: false,
            playback_position: Duration::ZERO,
            video_session: None,
        };

        if let Some(ref last_dir) = state.settings.last_directory.clone() {
            let path = PathBuf::from(last_dir);
            if path.is_dir() {
                state.open_directory(&path);
            }
        }

        state
    }

    pub fn photos_count(&self) -> usize {
        self.media_items
            .iter()
            .filter(|i| i.category == MediaCategory::Image)
            .count()
    }

    pub fn videos_count(&self) -> usize {
        self.media_items
            .iter()
            .filter(|i| i.category == MediaCategory::Video)
            .count()
    }

    pub fn open_directory(&mut self, dir: &Path) {
        let dir_str = dir.to_string_lossy().to_string();
        self.current_directory = Some(dir.to_path_buf());
        self.settings.last_directory = Some(dir_str.clone());

        // Update recent directories list (max 8)
        self.settings.recent_directories.retain(|d| d != &dir_str);
        self.settings.recent_directories.insert(0, dir_str);
        if self.settings.recent_directories.len() > 8 {
            self.settings.recent_directories.truncate(8);
        }

        let _ = self.settings.save_to(&self.portable_paths.settings_file);

        // Clear GPU textures for old directory
        self.texture_manager.clear();

        self.media_items = scan_directory(dir, self.settings.recursive_scan);
        self.apply_filter_and_grouping();

        let playlist: Vec<PathBuf> = self.media_items.iter().map(|item| item.path.clone()).collect();
        if !playlist.is_empty() {
            self.preload_buffer.request_focus(&playlist, 0);
        }
    }

    pub fn open_file_directly(&mut self, file: &Path) {
        if let Some(parent) = file.parent() {
            self.open_directory(parent);
            if let Some(pos) = self.media_items.iter().position(|item| item.path == file) {
                self.open_single_view(pos);
            }
        }
    }

    pub fn apply_filter_and_grouping(&mut self) {
        let query = self.search_query.trim().to_lowercase();
        let mut indices: Vec<usize> = self
            .media_items
            .iter()
            .enumerate()
            .filter_map(|(idx, item)| {
                if query.is_empty() {
                    Some(idx)
                } else {
                    let file_name = item
                        .path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_lowercase();
                    if file_name.contains(&query) {
                        Some(idx)
                    } else {
                        None
                    }
                }
            })
            .collect();

        // Sort items according to sort order
        match self.sort_order {
            SortOrder::DateDescending => {
                indices.sort_by(|&a, &b| {
                    self.media_items[b]
                        .modified_timestamp_secs
                        .cmp(&self.media_items[a].modified_timestamp_secs)
                });
            }
            SortOrder::DateAscending => {
                indices.sort_by(|&a, &b| {
                    self.media_items[a]
                        .modified_timestamp_secs
                        .cmp(&self.media_items[b].modified_timestamp_secs)
                });
            }
            SortOrder::NameAscending => {
                indices.sort_by(|&a, &b| self.media_items[a].path.cmp(&self.media_items[b].path));
            }
            SortOrder::NameDescending => {
                indices.sort_by(|&a, &b| self.media_items[b].path.cmp(&self.media_items[a].path));
            }
        }

        self.filtered_indices = indices;

        // Group into DateGroup by day
        let mut groups_map: BTreeMap<(std::cmp::Reverse<u64>, u32), Vec<usize>> = BTreeMap::new();
        for &idx in &self.filtered_indices {
            let item = &self.media_items[idx];
            let year = timestamp_to_year(item.modified_timestamp_secs);
            let day_epoch = item.modified_timestamp_secs / 86400;
            groups_map
                .entry((std::cmp::Reverse(day_epoch), year))
                .or_default()
                .push(idx);
        }

        self.date_groups = groups_map
            .into_iter()
            .map(|((_rev_day, year), group_indices)| {
                let first_idx = group_indices[0];
                let item = &self.media_items[first_idx];
                let date_label = format_human_date(item.modified_timestamp_secs);
                DateGroup {
                    date_label,
                    year,
                    items: group_indices,
                }
            })
            .collect();
    }

    pub fn open_single_view(&mut self, index: usize) {
        if index < self.media_items.len() {
            self.view_mode = ViewMode::SingleViewer(index);
            self.zoom = 1.0;
            self.pan_offset = [0.0, 0.0];
            self.rotation_degrees = 0;
            self.last_interaction = Instant::now();
            self.overlay_visible = true;
            self.is_playing = false;
            self.playback_position = Duration::ZERO;

            let item = self.media_items[index].clone();
            let path = &item.path;

            if item.category == MediaCategory::Video {
                let config = becomeimage_video::VideoPipelineConfig::default();
                if let Ok((pipeline, frame_rx)) = becomeimage_video::VideoPipeline::open_file(path, config) {
                    let duration = pipeline.duration().unwrap_or(Duration::from_secs(120));
                    self.video_session = Some(VideoPlaybackSession {
                        pipeline,
                        frame_rx,
                        current_frame_texture: None,
                        frame_size: [1280, 720],
                        duration,
                    });
                } else {
                    self.video_session = None;
                }
            } else {
                self.video_session = None;
            }

            if let Ok(bytes) = std::fs::read(path) {
                let ext = path.extension().and_then(|s| s.to_str());
                self.selected_item_metadata = Some(MetadataExtractor::extract(&bytes, ext));
            }

            let playlist: Vec<PathBuf> = self.media_items.iter().map(|item| item.path.clone()).collect();
            self.preload_buffer.request_focus(&playlist, index);
        }
    }

    pub fn close_single_view(&mut self) {
        self.view_mode = ViewMode::Gallery;
        self.selected_item_metadata = None;
        self.is_playing = false;
        self.playback_position = Duration::ZERO;
        self.video_session = None;
    }

    pub fn next_media(&mut self) {
        if let ViewMode::SingleViewer(curr) = self.view_mode
            && curr + 1 < self.media_items.len()
        {
            self.playback_position = Duration::ZERO;
            self.open_single_view(curr + 1);
        }
    }

    pub fn prev_media(&mut self) {
        if let ViewMode::SingleViewer(curr) = self.view_mode
            && curr > 0
        {
            self.playback_position = Duration::ZERO;
            self.open_single_view(curr - 1);
        }
    }

    /// Toggles play/pause state in the viewer.
    pub fn toggle_play_pause(&mut self) {
        self.is_playing = !self.is_playing;
        if let Some(ref mut session) = self.video_session {
            if self.is_playing {
                let _ = session.pipeline.play();
            } else {
                let _ = session.pipeline.pause();
            }
        }
    }

    /// Moves to the previous media item, respecting automotive car-audio restart semantics.
    ///
    /// For audio tracks:
    /// - If playback position > 3.0s, restarts the current track from 0.0s.
    /// - If playback position <= 3.0s, jumps to the previous track in the playlist.
    ///
    /// For images/videos, always jumps to the previous item.
    pub fn prev_media_car_audio(&mut self) {
        if let ViewMode::SingleViewer(curr) = self.view_mode
            && let Some(item) = self.media_items.get(curr)
            && item.category == MediaCategory::Audio
        {
            let action = self.car_audio_state.on_previous(self.playback_position);
            match action {
                becomeimage_audio::CarAudioAction::Seek(pos) => {
                    self.playback_position = pos;
                }
                becomeimage_audio::CarAudioAction::PreviousTrack => {
                    self.prev_media();
                    self.playback_position = Duration::ZERO;
                }
                _ => {}
            }
            return;
        }
        self.prev_media();
        self.playback_position = Duration::ZERO;
    }

    pub fn rotate_clockwise(&mut self) {
        self.rotation_degrees = (self.rotation_degrees + 90) % 360;
    }

    pub fn get_thumbnail_or_load(&self, item: &MediaItem, target_size: u32) -> Option<Arc<ThumbnailRecord>> {
        let quantized_size = crate::texture_manager::quantize_thumbnail_size(target_size);
        if let Some(ref cache) = self.thumbnail_cache
            && let Some(record) = cache.get(&item.path, item.modified_timestamp_secs, quantized_size)
        {
            return Some(Arc::new(record));
        }

        // On cache miss, if it's an image, decode and store
        if item.category == MediaCategory::Image
            && let Ok(decoded) = ImageDecoder::decode_file(&item.path)
        {
            let record = ThumbnailRecord {
                width: decoded.width.min(quantized_size),
                height: decoded.height.min(quantized_size),
                orig_width: decoded.width,
                orig_height: decoded.height,
                rgba8: decoded.rgba8,
            };
            if let Some(ref cache) = self.thumbnail_cache {
                let _ = cache.insert(&item.path, item.modified_timestamp_secs, quantized_size, &record);
            }
            return Some(Arc::new(record));
        }

        // On cache miss, if it's a video, extract poster and store
        if item.category == MediaCategory::Video
            && let Ok(thumb) = becomeimage_codecs::extract_video_poster(&item.path, quantized_size)
        {
            let record = ThumbnailRecord {
                width: thumb.width,
                height: thumb.height,
                orig_width: thumb.width,
                orig_height: thumb.height,
                rgba8: thumb.rgba8,
            };
            if let Some(ref cache) = self.thumbnail_cache {
                let _ = cache.insert(&item.path, item.modified_timestamp_secs, quantized_size, &record);
            }
            return Some(Arc::new(record));
        }

        None
    }
}
