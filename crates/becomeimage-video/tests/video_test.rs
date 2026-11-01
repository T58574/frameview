use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use becomeimage_video::{
    DEFAULT_WATCHDOG_TIMEOUT, DecoderBackend, FallbackChain, FallbackError, PlaybackState,
    VideoPipeline, VideoPipelineConfig, Watchdog, WatchdogEvent,
};

#[test]
fn test_fallback_chain_progression_on_failure() {
    let mut chain = FallbackChain::new();
    assert_eq!(chain.active_backend(), DecoderBackend::D3D12);
    assert_eq!(chain.failure_count(), 0);
    assert!(!chain.is_exhausted());

    // 1. D3D12 -> D3D11
    let next = chain.report_failure("D3D12 device removed");
    assert_eq!(next, Ok(DecoderBackend::D3D11));
    assert_eq!(chain.active_backend(), DecoderBackend::D3D11);
    assert_eq!(chain.failure_count(), 1);

    // 2. D3D11 -> Cuda
    let next = chain.report_failure("D3D11 surface allocation failed");
    assert_eq!(next, Ok(DecoderBackend::Cuda));
    assert_eq!(chain.active_backend(), DecoderBackend::Cuda);
    assert_eq!(chain.failure_count(), 2);

    // 3. Cuda -> CpuSoftware
    let next = chain.report_failure("CUDA context init failed");
    assert_eq!(next, Ok(DecoderBackend::CpuSoftware));
    assert_eq!(chain.active_backend(), DecoderBackend::CpuSoftware);
    assert_eq!(chain.failure_count(), 3);
    assert!(!chain.is_exhausted());

    // 4. CpuSoftware fails -> AllBackendsExhausted
    let next = chain.report_failure("CPU software decoder out of memory");
    assert_eq!(next, Err(FallbackError::AllBackendsExhausted));
    assert_eq!(chain.active_backend(), DecoderBackend::CpuSoftware);
    assert_eq!(chain.failure_count(), 4);
    assert!(chain.is_exhausted());

    // Verify transition history
    let history = chain.history();
    assert_eq!(history.len(), 4);
    assert_eq!(history[0].from, DecoderBackend::D3D12);
    assert_eq!(history[0].to, Some(DecoderBackend::D3D11));
    assert_eq!(history[1].from, DecoderBackend::D3D11);
    assert_eq!(history[1].to, Some(DecoderBackend::Cuda));
    assert_eq!(history[2].from, DecoderBackend::Cuda);
    assert_eq!(history[2].to, Some(DecoderBackend::CpuSoftware));
    assert_eq!(history[3].from, DecoderBackend::CpuSoftware);
    assert_eq!(history[3].to, None);

    // Reset back to initial
    chain.reset();
    assert_eq!(chain.active_backend(), DecoderBackend::D3D12);
    assert_eq!(chain.failure_count(), 0);
    assert!(!chain.is_exhausted());
    assert!(chain.history().is_empty());
}

#[test]
fn test_fallback_chain_custom_initial() {
    let mut chain = FallbackChain::with_initial_backend(DecoderBackend::Cuda);
    assert_eq!(chain.active_backend(), DecoderBackend::Cuda);

    let next = chain.report_failure("CUDA init fail");
    assert_eq!(next, Ok(DecoderBackend::CpuSoftware));

    let next = chain.report_failure("Software fail");
    assert_eq!(next, Err(FallbackError::AllBackendsExhausted));
}

#[test]
fn test_watchdog_detects_stall_over_500ms() {
    let (watchdog, event_rx) = Watchdog::with_event_channel(DEFAULT_WATCHDOG_TIMEOUT);
    assert_eq!(watchdog.timeout_duration(), Duration::from_millis(500));
    assert_eq!(watchdog.timeout_count(), 0);
    assert!(!watchdog.is_timed_out());

    let start = Instant::now();
    // Wait for the 500ms watchdog stall detection
    let event = event_rx
        .recv_timeout(Duration::from_millis(1500))
        .expect("Watchdog must emit timeout event when stall exceeds 500ms");

    let elapsed_wall = start.elapsed();
    assert!(
        elapsed_wall >= Duration::from_millis(500),
        "Timeout must occur after at least 500ms, took {:?}",
        elapsed_wall
    );

    match event {
        WatchdogEvent::Timeout {
            elapsed,
            timeout_limit,
        } => {
            assert!(
                elapsed >= Duration::from_millis(500),
                "Reported elapsed must be >= 500ms, got {:?}",
                elapsed
            );
            assert_eq!(timeout_limit, Duration::from_millis(500));
        }
        WatchdogEvent::HeartbeatResumed => panic!("Expected timeout event, got heartbeat resumed"),
    }

    assert!(watchdog.is_timed_out());
    assert!(watchdog.timeout_count() >= 1);
}

#[test]
fn test_watchdog_normal_heartbeat_keeps_healthy() {
    let (watchdog, event_rx) = Watchdog::with_event_channel(Duration::from_millis(300));

    // Feed the watchdog every 60ms for 360ms total duration (> 300ms timeout)
    for _ in 0..6 {
        thread::sleep(Duration::from_millis(60));
        watchdog.heartbeat();
        assert!(!watchdog.is_timed_out());
    }

    // Ensure no timeout was ever received
    let res = event_rx.recv_timeout(Duration::from_millis(50));
    assert!(
        res.is_err(),
        "Watchdog should not have triggered during regular heartbeats"
    );
    assert_eq!(watchdog.timeout_count(), 0);
    assert!(!watchdog.is_timed_out());
}

#[test]
fn test_watchdog_triggers_fallback_chain_automatically() {
    let chain = Arc::new(Mutex::new(FallbackChain::new()));
    assert_eq!(chain.lock().active_backend(), DecoderBackend::D3D12);

    // Watchdog with short 80ms timeout for rapid automated testing
    let (watchdog, event_rx) =
        Watchdog::with_fallback_chain(Duration::from_millis(80), Arc::clone(&chain));

    // Wait for stall detection
    let event = event_rx
        .recv_timeout(Duration::from_millis(500))
        .expect("Should receive timeout event");

    match event {
        WatchdogEvent::Timeout { .. } => {}
        _ => panic!("Expected timeout event"),
    }

    // Verify the fallback chain automatically transitioned to D3D11
    let active = chain.lock().active_backend();
    assert_eq!(active, DecoderBackend::D3D11);
    assert_eq!(chain.lock().failure_count(), 1);

    drop(watchdog);
}

#[test]
fn test_watchdog_arm_disarm() {
    let (watchdog, event_rx) = Watchdog::with_event_channel(Duration::from_millis(80));

    // Disarm watchdog
    watchdog.disarm();
    assert!(!watchdog.is_armed());

    // Sleep longer than timeout
    thread::sleep(Duration::from_millis(150));

    // No event should be produced
    let res = event_rx.recv_timeout(Duration::from_millis(50));
    assert!(res.is_err());
    assert_eq!(watchdog.timeout_count(), 0);

    // Re-arm and verify it triggers when stalled
    watchdog.arm();
    assert!(watchdog.is_armed());

    let event = event_rx
        .recv_timeout(Duration::from_millis(300))
        .expect("Re-armed watchdog must detect stall");

    match event {
        WatchdogEvent::Timeout { .. } => {}
        _ => panic!("Expected timeout event"),
    }
}

#[test]
fn test_video_pipeline_playback_controls() {
    let config = VideoPipelineConfig::default();
    let (pipeline, frame_rx) =
        VideoPipeline::new(config).expect("Pipeline creation should succeed");

    assert_eq!(pipeline.state(), PlaybackState::Stopped);
    assert_eq!(pipeline.current_position(), Duration::ZERO);
    assert_eq!(pipeline.active_backend(), DecoderBackend::D3D12);

    // Start playback
    pipeline.play().expect("Play command should succeed");
    thread::sleep(Duration::from_millis(50));
    assert_eq!(pipeline.state(), PlaybackState::Playing);

    // Verify frames are received
    let frame1 = frame_rx
        .recv_timeout(Duration::from_millis(500))
        .expect("Must receive frame");
    assert_eq!(frame1.width, 1280);
    assert_eq!(frame1.height, 720);
    assert_eq!(frame1.backend, DecoderBackend::D3D12);

    let frame2 = frame_rx
        .recv_timeout(Duration::from_millis(500))
        .expect("Must receive second frame");
    assert!(frame2.timestamp >= frame1.timestamp);

    // Pause playback
    pipeline.pause().expect("Pause command should succeed");
    thread::sleep(Duration::from_millis(50));
    assert_eq!(pipeline.state(), PlaybackState::Paused);

    // Seek
    let seek_target = Duration::from_secs(42);
    pipeline
        .seek(seek_target)
        .expect("Seek command should succeed");
    thread::sleep(Duration::from_millis(50));
    assert_eq!(pipeline.current_position(), seek_target);

    // Stop
    pipeline.stop().expect("Stop command should succeed");
    thread::sleep(Duration::from_millis(50));
    assert_eq!(pipeline.state(), PlaybackState::Stopped);
}

#[test]
fn test_video_pipeline_fallback_on_driver_error() {
    let config = VideoPipelineConfig::default();
    let (pipeline, _frame_rx) =
        VideoPipeline::new(config).expect("Pipeline creation should succeed");

    assert_eq!(pipeline.active_backend(), DecoderBackend::D3D12);

    // Inject decode error
    pipeline
        .inject_error("Simulated D3D12 pipeline crash")
        .expect("Inject error should succeed");

    thread::sleep(Duration::from_millis(50));
    assert_eq!(pipeline.active_backend(), DecoderBackend::D3D11);

    // Inject next error
    pipeline
        .inject_error("Simulated D3D11 texture lock failure")
        .expect("Inject error should succeed");

    thread::sleep(Duration::from_millis(50));
    assert_eq!(pipeline.active_backend(), DecoderBackend::Cuda);
}

#[test]
fn test_video_pipeline_watchdog_stall_triggers_fallback() {
    let config = VideoPipelineConfig {
        watchdog_timeout: Duration::from_millis(100),
        frame_buffer_capacity: 16,
        initial_backend: DecoderBackend::D3D12,
    };
    let (pipeline, _frame_rx) =
        VideoPipeline::new(config).expect("Pipeline creation should succeed");

    assert_eq!(pipeline.active_backend(), DecoderBackend::D3D12);
    pipeline.play().expect("Play should succeed");

    // Inject a 150ms blocking stall in the worker thread (exceeds 100ms timeout once, before 200ms)
    pipeline
        .inject_stall(Duration::from_millis(150))
        .expect("Inject stall should succeed");

    // Wait enough for stall to complete and watchdog to trigger fallback
    thread::sleep(Duration::from_millis(300));

    // Active backend must have fallen back to D3D11
    assert_eq!(pipeline.active_backend(), DecoderBackend::D3D11);
}

#[test]
fn test_fallback_animated_driver_and_generator() {
    use becomeimage_video::{generate_animated_video_frame, FallbackAnimatedDriver, VideoDecoderDriver};

    // 1. Verify animated frame generation byte counts
    let frame_rgba = generate_animated_video_frame(640, 360, Duration::from_secs(10), Duration::from_secs(120), "test.mp4");
    assert_eq!(frame_rgba.len(), 640 * 360 * 4);

    // 2. Verify fallback driver lifecycle
    let mut driver = FallbackAnimatedDriver::new(None);
    assert_eq!(driver.duration(), Some(Duration::from_secs(120)));

    let frame1 = driver.decode_next_frame().expect("decode first frame").expect("frame 1");
    assert_eq!(frame1.width, 1280);
    assert_eq!(frame1.height, 720);
    assert_eq!(frame1.rgba.len(), 1280 * 720 * 4);
    assert_eq!(frame1.timestamp, Duration::ZERO);

    let frame2 = driver.decode_next_frame().expect("decode second frame").expect("frame 2");
    assert!(frame2.timestamp > frame1.timestamp);

    // 3. Verify seek
    driver.seek(Duration::from_secs(45)).expect("seek to 45s");
    let frame_seek = driver.decode_next_frame().expect("decode seek frame").expect("frame after seek");
    assert_eq!(frame_seek.timestamp, Duration::from_secs(45));
}

#[test]
fn test_video_pipeline_open_file_and_playback() {
    let dummy_path = std::path::Path::new("sample_test_video.mp4");
    let config = VideoPipelineConfig::default();
    let (pipeline, frame_rx) = VideoPipeline::open_file(dummy_path, config).expect("open file");

    assert_eq!(pipeline.state(), PlaybackState::Stopped);
    pipeline.play().expect("play");
    thread::sleep(Duration::from_millis(60));
    assert_eq!(pipeline.state(), PlaybackState::Playing);

    let frame = frame_rx.recv_timeout(Duration::from_millis(500)).expect("receive decoded frame");
    assert_eq!(frame.width, 1280);
    assert_eq!(frame.height, 720);
    assert_eq!(frame.rgba.len(), 1280 * 720 * 4);

    pipeline.pause().expect("pause");
    thread::sleep(Duration::from_millis(50));
    assert_eq!(pipeline.state(), PlaybackState::Paused);
}
