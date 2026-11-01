use std::fs::File;
use std::path::Path;
use std::time::Duration;

use symphonia::core::formats::FormatOptions;
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTagKey, StandardVisualKey, Value};
use symphonia::core::probe::Hint;

use crate::error::AudioError;

/// Embedded cover artwork extracted from audio container or tags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverArt {
    /// MIME type (e.g. "image/jpeg", "image/png").
    pub mime_type: String,
    /// Raw image bytes.
    pub data: Vec<u8>,
}

/// Metadata extracted from an audio track.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AudioMetadata {
    /// Track title.
    pub title: Option<String>,
    /// Track artist.
    pub artist: Option<String>,
    /// Album name.
    pub album: Option<String>,
    /// Total duration of the track.
    pub duration: Option<Duration>,
    /// Embedded cover art image, if available.
    pub cover_art: Option<CoverArt>,
    /// Track number in the album.
    pub track_number: Option<u32>,
    /// Musical genre.
    pub genre: Option<String>,
    /// Release year.
    pub year: Option<u32>,
    /// Audio sample rate in Hz.
    pub sample_rate: Option<u32>,
    /// Number of audio channels.
    pub channels: Option<u32>,
}

/// Extracts metadata and cover artwork from an audio file on disk.
pub fn extract_metadata(path: impl AsRef<Path>) -> Result<AudioMetadata, AudioError> {
    let path = path.as_ref();
    let file = File::open(path)?;
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    extract_metadata_from_source(Box::new(file), &hint)
}

/// Extracts metadata and cover artwork from in-memory audio bytes.
pub fn extract_metadata_from_bytes(
    bytes: Vec<u8>,
    ext_hint: Option<&str>,
) -> Result<AudioMetadata, AudioError> {
    let cursor = std::io::Cursor::new(bytes);
    let mut hint = Hint::new();
    if let Some(ext) = ext_hint {
        hint.with_extension(ext);
    }
    extract_metadata_from_source(Box::new(cursor), &hint)
}

/// Extracts metadata and cover artwork from a Symphonia media source.
pub fn extract_metadata_from_source(
    source: Box<dyn MediaSource>,
    hint: &Hint,
) -> Result<AudioMetadata, AudioError> {
    let mss = MediaSourceStream::new(source, Default::default());
    let fmt_opts = FormatOptions {
        enable_gapless: true,
        ..Default::default()
    };
    let meta_opts = MetadataOptions::default();

    let mut probed = symphonia::default::get_probe().format(hint, mss, &fmt_opts, &meta_opts)?;

    let mut metadata = AudioMetadata::default();

    // 1. Process metadata from probe if present (e.g. ID3 headers parsed before the container)
    #[allow(clippy::collapsible_if)]
    if let Some(probed_meta) = probed.metadata.get() {
        if let Some(rev) = probed_meta.current() {
            populate_from_revision(&mut metadata, rev);
        }
    }

    // 2. Process format metadata (e.g. Vorbis comments, container-internal ID3, MP4 tags)
    {
        let format_meta = probed.format.metadata();
        if let Some(rev) = format_meta.current() {
            populate_from_revision(&mut metadata, rev);
        }
    }

    // 3. Extract duration, sample rate, and channels from track information
    let tracks = probed.format.tracks();
    let default_track = probed
        .format
        .default_track()
        .or_else(|| tracks.first());

    if let Some(track) = default_track {
        let params = &track.codec_params;
        if metadata.sample_rate.is_none() {
            metadata.sample_rate = params.sample_rate;
        }
        if metadata.channels.is_none() {
            metadata.channels = params.channels.map(|c| c.count() as u32);
        }

        if metadata.duration.is_none() {
            if let (Some(tb), Some(n_frames)) = (params.time_base, params.n_frames) {
                let time = tb.calc_time(n_frames);
                metadata.duration = Some(
                    Duration::from_secs(time.seconds) + Duration::from_secs_f64(time.frac),
                );
            } else if let (Some(sr), Some(n_frames)) = (params.sample_rate, params.n_frames)
                && sr > 0
            {
                metadata.duration = Some(Duration::from_secs_f64(n_frames as f64 / sr as f64));
            }
        }
    }

    Ok(metadata)
}

/// Populates an AudioMetadata record from a Symphonia MetadataRevision.
fn populate_from_revision(metadata: &mut AudioMetadata, rev: &MetadataRevision) {
    // Process tags
    for tag in rev.tags() {
        let val_str = value_to_string(&tag.value);
        if val_str.trim().is_empty() {
            continue;
        }

        let key_lower = tag.key.to_ascii_lowercase();

        match tag.std_key {
            Some(StandardTagKey::TrackTitle) => {
                if metadata.title.is_none() {
                    metadata.title = Some(val_str);
                }
            }
            Some(StandardTagKey::Artist) => {
                if metadata.artist.is_none() {
                    metadata.artist = Some(val_str);
                }
            }
            Some(StandardTagKey::Album) => {
                if metadata.album.is_none() {
                    metadata.album = Some(val_str);
                }
            }
            Some(StandardTagKey::Genre) => {
                if metadata.genre.is_none() {
                    metadata.genre = Some(val_str);
                }
            }
            Some(StandardTagKey::TrackNumber) => {
                if metadata.track_number.is_none() {
                    metadata.track_number = parse_first_u32(&val_str);
                }
            }
            Some(StandardTagKey::Date) => {
                if metadata.year.is_none() {
                    metadata.year = parse_year(&val_str);
                }
            }
            _ => {
                // Fallback tag matching by key name
                if metadata.title.is_none()
                    && (key_lower == "title" || key_lower == "tit2" || key_lower == "tracktitle")
                {
                    metadata.title = Some(val_str);
                } else if metadata.artist.is_none()
                    && (key_lower == "artist" || key_lower == "author" || key_lower == "tpe1" || key_lower == "tpe2")
                {
                    metadata.artist = Some(val_str);
                } else if metadata.album.is_none()
                    && (key_lower == "album" || key_lower == "talb")
                {
                    metadata.album = Some(val_str);
                } else if metadata.genre.is_none()
                    && (key_lower == "genre" || key_lower == "tcon")
                {
                    metadata.genre = Some(val_str);
                } else if metadata.track_number.is_none()
                    && (key_lower == "tracknumber" || key_lower == "trck" || key_lower == "track")
                {
                    metadata.track_number = parse_first_u32(&val_str);
                } else if metadata.year.is_none()
                    && (key_lower == "date" || key_lower == "year" || key_lower == "tyer" || key_lower == "tdrc")
                {
                    metadata.year = parse_year(&val_str);
                }
            }
        }
    }

    // Process visuals (cover art)
    if metadata.cover_art.is_none() && !rev.visuals().is_empty() {
        // Prefer FrontCover if present
        let visual = rev
            .visuals()
            .iter()
            .find(|v| matches!(v.usage, Some(StandardVisualKey::FrontCover)))
            .or_else(|| rev.visuals().first());

        if let Some(vis) = visual {
            let data = vis.data.to_vec();
            let mime_type = infer_mime_type(&data, &vis.media_type);
            metadata.cover_art = Some(CoverArt { mime_type, data });
        }
    }
}

/// Converts a Symphonia metadata Value to String.
fn value_to_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Boolean(b) => b.to_string(),
        Value::Flag => "true".to_string(),
        Value::UnsignedInt(u) => u.to_string(),
        Value::SignedInt(i) => i.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Binary(b) => String::from_utf8_lossy(b).trim().to_string(),
    }
}

/// Attempts to parse the first unsigned integer from a string (e.g. "03/12" -> 3).
fn parse_first_u32(s: &str) -> Option<u32> {
    let part = s.split('/').next()?.trim();
    part.parse::<u32>().ok()
}

/// Attempts to parse a 4-digit year from a date string (e.g. "2024-05-12" -> 2024).
fn parse_year(s: &str) -> Option<u32> {
    if let Ok(y) = s.parse::<u32>() {
        return Some(y);
    }
    // Check first 4 characters
    if s.len() >= 4
        && let Ok(y) = s[0..4].parse::<u32>()
    {
        return Some(y);
    }
    None
}

/// Infers the image MIME type from image magic bytes if the provided media_type is generic or missing.
fn infer_mime_type(data: &[u8], declared_mime: &str) -> String {
    let declared = declared_mime.trim();
    if !declared.is_empty() && declared != "application/octet-stream" && declared != "image/*" {
        return declared.to_string();
    }

    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg".to_string()
    } else if data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        "image/png".to_string()
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        "image/gif".to_string()
    } else if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        "image/webp".to_string()
    } else {
        "image/jpeg".to_string()
    }
}
