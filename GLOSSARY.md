# BecomeImage

High-performance native Windows media viewer and gallery built in Rust with hardware acceleration, advanced image, audio and video playback, and shell integration.

## Language

### Gallery & Presentation

**Media Gallery**:
The primary catalog view displaying grouped media thumbnails with a timeline scrubber and navigation sidebar.
_Avoid_: Photo grid, album browser

**Single Viewer (SIV)**:
The dedicated view mode for inspect-and-navigate inspection of a single image, video stream, or audio file with zoom, pan, and preloading.
_Avoid_: Fullscreen preview, lightbox, detail view

**Timeline Scrubber**:
The vertical date-based scroll navigation rail on the right side of the gallery facilitating jump navigation across years and months.
_Avoid_: Date bar, scroll slider

### Decoding & Playback

**Preload Buffer**:
The background thread cache holding fully decoded adjacent images to deliver zero-latency navigation in Single Viewer mode.
_Avoid_: Memory cache, image queue

**Decoder Fallback Chain**:
The prioritized video decoding sequence (D3D12 → D3D11 → CUDA → CPU) with watchdog timeouts preventing UI hangs on corrupted media.
_Avoid_: Player fallback, codec switch

**Audio Player**:
The in-viewer playback engine displaying track album art or waveform, featuring specialized audio device auto-reconnection and car-audio track navigation logic.
_Avoid_: Background daemon, BGM player

### System & Integration

**Shell Integration**:
Windows-specific integration subsystem providing "Open With" file associations via per-user registry, system tray daemon, and OS print wizard invocation without elevation.
_Avoid_: OS hook, system bridge
