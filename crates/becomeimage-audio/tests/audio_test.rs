use std::sync::Arc;
use std::thread;
use std::time::Duration;

use becomeimage_audio::{
    extract_metadata_from_bytes, AudioController, AudioDecoder, AudioMetadata,
    CarAudioAction, CarAudioStateMachine, CoverArt, PlaybackState, PlaylistQueue,
    TransitionMode, VolumeControl, DEFAULT_RESTART_THRESHOLD,
};
use symphonia::core::probe::Hint;

// ============================================================================
// 1. Car-Audio Skip Logic Tests
// ============================================================================

#[test]
fn test_car_audio_skip_threshold_boundary() {
    let sm = CarAudioStateMachine::default();
    assert_eq!(sm.threshold(), DEFAULT_RESTART_THRESHOLD);
    assert_eq!(sm.threshold(), Duration::from_millis(3000));

    // Exactly 3.000s -> <= 3.0s -> PreviousTrack
    let at_exact_3s = sm.on_previous(Duration::from_millis(3000));
    assert_eq!(at_exact_3s, CarAudioAction::PreviousTrack);
    assert!(at_exact_3s.is_previous_track());
    assert!(!at_exact_3s.is_restart());

    // 3.001s -> > 3.0s -> Seek(0) (Restart)
    let at_3001ms = sm.on_previous(Duration::from_millis(3001));
    assert_eq!(at_3001ms, CarAudioAction::Seek(Duration::ZERO));
    assert!(at_3001ms.is_restart());
    assert!(!at_3001ms.is_previous_track());
}

#[test]
fn test_car_audio_skip_when_over_3_seconds_restarts_track() {
    let sm = CarAudioStateMachine::default();

    // Test positions strictly greater than 3.0 seconds
    let positions = [
        Duration::from_millis(3001),
        Duration::from_millis(3500),
        Duration::from_secs(5),
        Duration::from_secs(30),
        Duration::from_secs(180),
    ];

    for pos in positions {
        let action = sm.on_previous(pos);
        assert_eq!(
            action,
            CarAudioAction::Seek(Duration::ZERO),
            "Expected restart at {:?}",
            pos
        );
        assert!(action.is_restart());
    }
}

#[test]
fn test_car_audio_skip_when_at_or_under_3_seconds_switches_track() {
    let sm = CarAudioStateMachine::default();

    // Test positions less than or equal to 3.0 seconds
    let positions = [
        Duration::ZERO,
        Duration::from_millis(500),
        Duration::from_millis(1500),
        Duration::from_millis(2999),
        Duration::from_millis(3000),
    ];

    for pos in positions {
        let action = sm.on_previous(pos);
        assert_eq!(
            action,
            CarAudioAction::PreviousTrack,
            "Expected PreviousTrack at {:?}",
            pos
        );
        assert!(action.is_previous_track());
    }
}

#[test]
fn test_car_audio_next_action() {
    let sm = CarAudioStateMachine::default();
    let action = sm.on_next();
    assert_eq!(action, CarAudioAction::NextTrack);
    assert!(action.is_next_track());
    assert!(!action.is_restart());
}

#[test]
fn test_car_audio_custom_threshold() {
    let mut sm = CarAudioStateMachine::new(Duration::from_secs(5));
    assert_eq!(sm.threshold(), Duration::from_secs(5));

    // At 4.5s (<= 5s): PreviousTrack
    assert_eq!(
        sm.on_previous(Duration::from_millis(4500)),
        CarAudioAction::PreviousTrack
    );

    // At 5.1s (> 5s): Seek(0)
    assert_eq!(
        sm.on_previous(Duration::from_millis(5100)),
        CarAudioAction::Seek(Duration::ZERO)
    );

    sm.set_threshold(Duration::from_secs(2));
    assert_eq!(
        sm.on_previous(Duration::from_millis(2500)),
        CarAudioAction::Seek(Duration::ZERO)
    );
}

#[test]
fn test_car_audio_controller_integration() {
    let tracks = vec!["track1.mp3", "track2.mp3", "track3.mp3"];
    let controller = AudioController::with_playlist(tracks, TransitionMode::Bounding);

    // Navigate to track index 1
    controller.next_track();
    assert_eq!(controller.current_index(), Some(1));

    // Simulate playback reaching 15.0s (> 3.0s)
    controller.set_position(Duration::from_secs(15));
    assert_eq!(controller.position(), Duration::from_secs(15));

    // First "previous" press: position > 3.0s -> restarts track
    let action1 = controller.handle_previous();
    assert_eq!(action1, CarAudioAction::Seek(Duration::ZERO));
    assert_eq!(controller.current_index(), Some(1)); // Still on track 1
    assert_eq!(controller.position(), Duration::ZERO);
    assert_eq!(controller.take_seek_request(), Some(Duration::ZERO));

    // Second "previous" press: position is now 0.0s (<= 3.0s) -> jumps to track 0
    let action2 = controller.handle_previous();
    assert_eq!(action2, CarAudioAction::PreviousTrack);
    assert_eq!(controller.current_index(), Some(0)); // Jumped to track 0
    assert_eq!(controller.position(), Duration::ZERO);

    // Next track button
    let next_action = controller.handle_next();
    assert_eq!(next_action, CarAudioAction::NextTrack);
    assert_eq!(controller.current_index(), Some(1));
}

// ============================================================================
// 2. Volume Clamping and Atomic Adjustments Tests
// ============================================================================

#[test]
fn test_volume_initialization_and_clamping() {
    let default_vol = VolumeControl::default();
    assert!((default_vol.volume() - 1.0).abs() < f32::EPSILON);

    let over_vol = VolumeControl::new(1.8);
    assert!((over_vol.volume() - 1.0).abs() < f32::EPSILON);

    let under_vol = VolumeControl::new(-0.5);
    assert!((under_vol.volume() - 0.0).abs() < f32::EPSILON);

    let mid_vol = VolumeControl::new(0.45);
    assert!((mid_vol.volume() - 0.45).abs() < 1e-6);
}

#[test]
fn test_volume_set_clamping() {
    let vol = VolumeControl::new(0.5);

    assert_eq!(vol.set_volume(1.2), 1.0);
    assert_eq!(vol.volume(), 1.0);

    assert_eq!(vol.set_volume(-0.3), 0.0);
    assert_eq!(vol.volume(), 0.0);

    assert_eq!(vol.set_volume(0.75), 0.75);
    assert_eq!(vol.volume(), 0.75);
}

#[test]
fn test_volume_atomic_adjustments() {
    let vol = VolumeControl::new(0.5);

    // Increment
    let new_vol = vol.adjust_volume(0.2);
    assert!((new_vol - 0.7).abs() < 1e-6);
    assert!((vol.volume() - 0.7).abs() < 1e-6);

    // Clamp upper boundary
    let clamped_high = vol.adjust_volume(0.5);
    assert_eq!(clamped_high, 1.0);
    assert_eq!(vol.volume(), 1.0);

    // Decrement
    let decr = vol.adjust_volume(-0.3);
    assert!((decr - 0.7).abs() < 1e-6);

    // Clamp lower boundary
    let clamped_low = vol.adjust_volume(-1.0);
    assert_eq!(clamped_low, 0.0);
    assert_eq!(vol.volume(), 0.0);
}

#[test]
fn test_volume_nan_handling() {
    let vol = VolumeControl::new(0.5);
    let unchanged = vol.adjust_volume(f32::NAN);
    assert!((unchanged - 0.5).abs() < 1e-6);
    assert!((vol.volume() - 0.5).abs() < 1e-6);

    let nan_init = VolumeControl::new(f32::NAN);
    assert_eq!(nan_init.volume(), 0.0);
}

#[test]
fn test_volume_concurrent_atomic_adjustments() {
    let vol = Arc::new(VolumeControl::new(0.5));
    let mut handles = Vec::new();

    for _ in 0..8 {
        let vol_clone = Arc::clone(&vol);
        handles.push(thread::spawn(move || {
            for _ in 0..50 {
                vol_clone.adjust_volume(0.01);
                vol_clone.adjust_volume(-0.01);
            }
        }));
    }

    for h in handles {
        h.join().expect("Thread should not panic");
    }

    // Volume must strictly remain within valid range [0.0, 1.0]
    let final_vol = vol.volume();
    assert!((0.0..=1.0).contains(&final_vol));
}

// ============================================================================
// 3. Playlist Queue Index Transitions Tests (Wrapping or Bounding)
// ============================================================================

#[test]
fn test_playlist_bounding_mode() {
    let items = vec!["track_a", "track_b", "track_c"];
    let mut queue = PlaylistQueue::from_items(items, TransitionMode::Bounding);

    assert_eq!(queue.len(), 3);
    assert_eq!(queue.current_index(), Some(0));
    assert_eq!(queue.current_item(), Some(&"track_a"));

    // Previous on index 0 clamps at 0 (bounding)
    assert_eq!(queue.previous(), Some(0));
    assert_eq!(queue.current_index(), Some(0));
    assert_eq!(queue.previous(), Some(0));

    // Next advances forward
    assert_eq!(queue.next(), Some(1));
    assert_eq!(queue.current_item(), Some(&"track_b"));

    assert_eq!(queue.next(), Some(2));
    assert_eq!(queue.current_item(), Some(&"track_c"));

    // Next on last index (2) clamps at 2 (bounding)
    assert_eq!(queue.next(), Some(2));
    assert_eq!(queue.current_index(), Some(2));
    assert_eq!(queue.next(), Some(2));

    // Can still go backward
    assert_eq!(queue.previous(), Some(1));
    assert_eq!(queue.current_item(), Some(&"track_b"));
}

#[test]
fn test_playlist_wrapping_mode() {
    let items = vec!["song_0", "song_1", "song_2"];
    let mut queue = PlaylistQueue::from_items(items, TransitionMode::Wrapping);

    assert_eq!(queue.current_index(), Some(0));

    // Previous on index 0 wraps to index 2 (len - 1)
    assert_eq!(queue.previous(), Some(2));
    assert_eq!(queue.current_item(), Some(&"song_2"));

    // Previous again moves to index 1
    assert_eq!(queue.previous(), Some(1));
    assert_eq!(queue.current_item(), Some(&"song_1"));

    // Previous again moves to index 0
    assert_eq!(queue.previous(), Some(0));
    assert_eq!(queue.current_item(), Some(&"song_0"));

    // Next moves 0 -> 1 -> 2 -> wraps back to 0
    assert_eq!(queue.next(), Some(1));
    assert_eq!(queue.next(), Some(2));
    assert_eq!(queue.next(), Some(0)); // Wrapped!
    assert_eq!(queue.current_item(), Some(&"song_0"));
}

#[test]
fn test_playlist_mode_toggle() {
    let items = vec![10, 20, 30];
    let mut queue = PlaylistQueue::from_items(items, TransitionMode::Bounding);

    // At 0 in Bounding -> stays 0
    assert_eq!(queue.previous(), Some(0));

    // Switch mode to Wrapping -> wraps to 2
    queue.set_mode(TransitionMode::Wrapping);
    assert_eq!(queue.mode(), TransitionMode::Wrapping);
    assert_eq!(queue.previous(), Some(2));

    // At 2 in Wrapping -> next wraps to 0
    assert_eq!(queue.next(), Some(0));

    // Switch back to Bounding
    queue.set_mode(TransitionMode::Bounding);
    assert_eq!(queue.previous(), Some(0));
}

#[test]
fn test_playlist_empty_and_single_item() {
    // Empty queue
    let mut empty: PlaylistQueue<&str> = PlaylistQueue::new(TransitionMode::Wrapping);
    assert!(empty.is_empty());
    assert_eq!(empty.len(), 0);
    assert_eq!(empty.current_index(), None);
    assert_eq!(empty.current_item(), None);
    assert_eq!(empty.next(), None);
    assert_eq!(empty.previous(), None);

    // Push item
    empty.push("first");
    assert_eq!(empty.len(), 1);
    assert_eq!(empty.current_index(), Some(0));
    assert_eq!(empty.current_item(), Some(&"first"));

    // Single item in Wrapping wraps to 0
    assert_eq!(empty.next(), Some(0));
    assert_eq!(empty.previous(), Some(0));

    // Single item in Bounding clamps to 0
    empty.set_mode(TransitionMode::Bounding);
    assert_eq!(empty.next(), Some(0));
    assert_eq!(empty.previous(), Some(0));
}

// ============================================================================
// 4. Playback State & AudioController Full Tests
// ============================================================================

#[test]
fn test_controller_playback_states() {
    let controller = AudioController::<&str>::default();
    assert_eq!(controller.playback_state(), PlaybackState::Stopped);
    assert!(controller.playback_state().is_stopped());

    controller.play();
    assert_eq!(controller.playback_state(), PlaybackState::Playing);
    assert!(controller.playback_state().is_playing());

    controller.pause();
    assert_eq!(controller.playback_state(), PlaybackState::Paused);
    assert!(controller.playback_state().is_paused());

    // Toggle from Paused -> Playing
    assert_eq!(controller.toggle_play_pause(), PlaybackState::Playing);

    // Toggle from Playing -> Paused
    assert_eq!(controller.toggle_play_pause(), PlaybackState::Paused);

    // Stop resets to Stopped and sets position to 0
    controller.set_position(Duration::from_secs(42));
    controller.stop();
    assert_eq!(controller.playback_state(), PlaybackState::Stopped);
    assert_eq!(controller.position(), Duration::ZERO);
}

#[test]
fn test_controller_seek_requests() {
    let controller = AudioController::<&str>::default();
    assert!(!controller.has_pending_seek());
    assert_eq!(controller.take_seek_request(), None);

    controller.request_seek(Duration::from_secs(12));
    assert!(controller.has_pending_seek());
    assert_eq!(controller.take_seek_request(), Some(Duration::from_secs(12)));
    assert!(!controller.has_pending_seek());
}

// ============================================================================
// 5. Metadata and Cover Art Tests
// ============================================================================

#[test]
fn test_cover_art_mime_detection() {
    let jpeg_bytes = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
    let png_bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

    let art_jpg = CoverArt {
        mime_type: "image/jpeg".to_string(),
        data: jpeg_bytes,
    };
    assert_eq!(art_jpg.mime_type, "image/jpeg");

    let art_png = CoverArt {
        mime_type: "image/png".to_string(),
        data: png_bytes,
    };
    assert_eq!(art_png.mime_type, "image/png");
}

#[test]
fn test_audio_metadata_struct() {
    let meta = AudioMetadata {
        title: Some("Cyber Drift".to_string()),
        artist: Some("Synthwave Rider".to_string()),
        album: Some("Neon Highways".to_string()),
        duration: Some(Duration::from_secs(215)),
        cover_art: Some(CoverArt {
            mime_type: "image/jpeg".to_string(),
            data: vec![1, 2, 3],
        }),
        track_number: Some(4),
        genre: Some("Synthwave".to_string()),
        year: Some(2025),
        sample_rate: Some(48000),
        channels: Some(2),
    };

    assert_eq!(meta.title.as_deref(), Some("Cyber Drift"));
    assert_eq!(meta.artist.as_deref(), Some("Synthwave Rider"));
    assert_eq!(meta.album.as_deref(), Some("Neon Highways"));
    assert_eq!(meta.duration, Some(Duration::from_secs(215)));
    assert_eq!(meta.year, Some(2025));
    assert_eq!(meta.channels, Some(2));
}

/// Helper that crafts a minimal valid 44-byte PCM 16-bit stereo WAV buffer.
fn create_test_wav_bytes(sample_rate: u32, num_samples: u32) -> Vec<u8> {
    let channels: u16 = 2;
    let bits_per_sample: u16 = 16;
    let byte_rate = sample_rate * (channels as u32) * (bits_per_sample as u32) / 8;
    let block_align = channels * bits_per_sample / 8;
    let data_len = num_samples * (block_align as u32);
    let total_file_size = 36 + data_len;

    let mut buf = Vec::with_capacity(44 + data_len as usize);
    // RIFF chunk descriptor
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&total_file_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");

    // fmt sub-chunk
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // subchunk size (16 for PCM)
    buf.extend_from_slice(&1u16.to_le_bytes()); // audio format (1 = PCM)
    buf.extend_from_slice(&channels.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&bits_per_sample.to_le_bytes());

    // data sub-chunk
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_len.to_le_bytes());
    // Zero PCM samples
    buf.resize(44 + data_len as usize, 0);

    buf
}

#[test]
fn test_symphonia_wav_metadata_and_decoding() {
    // 44100 Hz, 4410 samples = 0.1 seconds of audio
    let wav_data = create_test_wav_bytes(44100, 4410);

    // 1. Verify metadata extraction
    let meta = extract_metadata_from_bytes(wav_data.clone(), Some("wav"))
        .expect("Valid WAV bytes should be parsed by Symphonia");

    assert_eq!(meta.sample_rate, Some(44100));
    assert_eq!(meta.channels, Some(2));
    if let Some(dur) = meta.duration {
        // Duration should be approximately 0.1s
        assert!((dur.as_secs_f64() - 0.1).abs() < 0.01);
    }

    // 2. Verify decoder instantiation and decoding
    let cursor = std::io::Cursor::new(wav_data);
    let mut hint = Hint::new();
    hint.with_extension("wav");

    let mut decoder = AudioDecoder::from_source(Box::new(cursor), &hint)
        .expect("AudioDecoder should initialize for WAV stream");

    assert_eq!(decoder.sample_rate(), 44100);
    assert_eq!(decoder.channels(), 2);

    let decoded = decoder.decode_next().expect("Decoding first frame should succeed");
    assert!(decoded.frames() > 0);
}
