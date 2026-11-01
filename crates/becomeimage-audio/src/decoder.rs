use std::fs::File;
use std::path::Path;
use std::time::Duration;

use symphonia::core::audio::AudioBufferRef;
use symphonia::core::codecs::{Decoder, DecoderOptions};
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

use crate::error::AudioError;

/// Symphonia-backed audio stream decoder supporting MP3, FLAC, OGG, WAV, AAC, M4A, ALAC, etc.
pub struct AudioDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track_id: u32,
    sample_rate: u32,
    channels: usize,
    duration: Option<Duration>,
}

impl AudioDecoder {
    /// Opens an audio file from disk and initializes the appropriate format reader and codec decoder.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, AudioError> {
        let path = path.as_ref();
        let file = File::open(path)?;
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        Self::from_source(Box::new(file), &hint)
    }

    /// Initializes a decoder from a generic media source stream.
    pub fn from_source(source: Box<dyn MediaSource>, hint: &Hint) -> Result<Self, AudioError> {
        let mss = MediaSourceStream::new(source, Default::default());
        let fmt_opts = FormatOptions {
            enable_gapless: true,
            ..Default::default()
        };
        let meta_opts = MetadataOptions::default();

        let probed = symphonia::default::get_probe().format(hint, mss, &fmt_opts, &meta_opts)?;
        let format = probed.format;

        // Find the default or first valid audio track
        let track = format
            .default_track()
            .or_else(|| {
                format
                    .tracks()
                    .iter()
                    .find(|t| t.codec_params.codec != symphonia::core::codecs::CODEC_TYPE_NULL)
            })
            .ok_or(AudioError::NoSupportedAudioTrack)?
            .clone();

        let track_id = track.id;
        let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
        let channels = track.codec_params.channels.map(|c| c.count()).unwrap_or(2);

        let duration = if let (Some(tb), Some(n_frames)) = (track.codec_params.time_base, track.codec_params.n_frames) {
            let time = tb.calc_time(n_frames);
            Some(Duration::from_secs(time.seconds) + Duration::from_secs_f64(time.frac))
        } else if let Some(n_frames) = track.codec_params.n_frames {
            if sample_rate > 0 {
                Some(Duration::from_secs_f64(n_frames as f64 / sample_rate as f64))
            } else {
                None
            }
        } else {
            None
        };

        let dec_opts = DecoderOptions::default();
        let decoder = symphonia::default::get_codecs().make(&track.codec_params, &dec_opts)?;

        Ok(Self {
            format,
            decoder,
            track_id,
            sample_rate,
            channels,
            duration,
        })
    }

    /// Reads and decodes the next audio packet from the stream.
    ///
    /// Returns the decoded audio buffer reference, or an error if the end of stream
    /// or a decoding failure is encountered.
    pub fn decode_next(&mut self) -> Result<AudioBufferRef<'_>, AudioError> {
        loop {
            let packet = self.format.next_packet()?;
            if packet.track_id() != self.track_id {
                continue;
            }
            let decoded = self.decoder.decode(&packet)?;
            return Ok(decoded);
        }
    }

    /// Seeks to a specific timestamp in the audio stream.
    pub fn seek(&mut self, position: Duration) -> Result<(), AudioError> {
        let time = Time::from(position.as_secs_f64());
        self.format.seek(
            SeekMode::Accurate,
            SeekTo::Time {
                time,
                track_id: Some(self.track_id),
            },
        )?;
        self.decoder.reset();
        Ok(())
    }

    /// Returns the track ID being decoded.
    pub fn track_id(&self) -> u32 {
        self.track_id
    }

    /// Returns sample rate in Hz.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Returns channel count.
    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Returns track duration if known.
    pub fn duration(&self) -> Option<Duration> {
        self.duration
    }
}
