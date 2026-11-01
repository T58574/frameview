# BecomeImage

High-performance native Windows media viewer and gallery built in Rust with hardware acceleration, HDR support, advanced image and video decoding, and background audio playback.

## Language

### Gallery & Presentation

**Media Gallery**:
The primary catalog view displaying grouped media thumbnails with a timeline scrubber and navigation sidebar.
_Avoid_: Photo grid, album browser

**Single Viewer (SIV)**:
The dedicated view mode for inspect-and-navigate inspection of a single image or video stream with zoom, pan, and preloading.
_Avoid_: Fullscreen preview, lightbox, detail view

**Timeline Scrubber**:
The vertical date-based scroll navigation rail on the right side of the gallery facilitating jump navigation across years and months.
_Avoid_: Date bar, scroll slider

### Decoding & Rendering

**Gigapixel Engine**:
The multi-resolution tiled pyramid renderer that loads only visible screen-space tiles into GPU memory with constant VRAM bounding.
_Avoid_: Deep zoom, huge image loader

**HDR Pipeline**:
The rendering path preserving extended dynamic range and wide color gamuts with display tone mapping adapting to Windows HDR state.
_Avoid_: Brightness booster, high-dynamic filter

**Decoder Fallback Chain**:
The prioritized video decoding sequence (D3D12 → D3D11 → CUDA → CPU) with watchdog timeouts preventing UI hangs on corrupted media.
_Avoid_: Player fallback, codec switch

### Audio & System

**Background Player**:
The integrated music playback engine featuring specialized audio device auto-reconnection and car-audio track navigation logic.
_Avoid_: BGM player, sound engine

**Shell Integration**:
Windows-specific integration subsystem providing "Open With" file associations, system tray daemon, and OS print wizard invocation without elevation.
_Avoid_: OS hook, system bridge
