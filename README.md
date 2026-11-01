# BecomeImage

High-performance native Windows 11 media gallery and viewer built in pure Rust without WebView. Designed to match the dark Fluent UI of Windows 11 Photos, featuring date-grouped virtualized thumbnail grids, timeline scrub rail, single-media viewer with zero-latency preloading, car-audio playback, resilient video fallback chains, and non-elevated portable shell integration.

---

## Architecture & Crates

```
becomeimage/
├── crates/
│   ├── becomeimage-core/    # Portable paths, settings engine (siv_settings.yaml)
│   ├── becomeimage-codecs/  # Image decoding (JPEG, PNG, WebP, AVIF, TIFF, EXR, HDR, QOI, JXL),
│   │                        # metadata extraction (EXIF/XMP), thumbnail disk cache (thumbnails.redb)
│   ├── becomeimage-audio/   # Audio engine (MP3, FLAC, WAV, OGG, AAC) with album art & car-audio skip
│   ├── becomeimage-video/   # Video playback state machine with 500ms watchdog & fallback chain
│   ├── becomeimage-win/     # HKCU registry file associations, Windows print wizard, crash dump diagnostics
│   └── becomeimage-gui/     # Dark Fluent UI (eframe / egui / wgpu) matching Windows 11 Photos
├── docs/
│   ├── adr/                 # Architecture Decision Records (GUI stack, portable storage, audio, tiling)
│   ├── agents/              # Agent conventions, issue tracker, triage labels, domain rules
│   └── EXPERIENCE.md        # Persistent operational lessons and environment discoveries
└── GLOSSARY.md              # Domain glossary and ubiquitous language
```

---

## Key Features

1. **Fluent Dark UI Gallery & Viewer**
   - Matches Windows 11 Photos layout: Left navigation rail, top search/sort/filter bar, date-grouped virtualized grid, right-side timeline scrubber rail.
   - Smooth single-viewer mode: Fullscreen zoom, pan, 90° rotation, EXIF metadata inspector, and instant adjacent preloading buffer (L+1, R+1).
   - In-viewer audio player with album cover art and car-audio navigation logic (skip restarts track if >3s, or switches track if <=3s).
   - Video player with resilient decoder fallback chain (`D3D12 -> D3D11 -> CUDA -> CPU`) and a 500ms stall watchdog.

2. **Zero AppData Pollution (Portable Mode)**
   - Configuration is persisted strictly in `siv_settings.yaml` placed beside the executable.
   - Thumbnails are indexed with file modification timestamps and cached in an ACID key-value database (`thumbnails.redb`) directly adjacent to the executable.

3. **Safe Windows Shell Integration**
   - Windows Registry file associations and "Open With" menu integration operate strictly in `HKEY_CURRENT_USER\Software\Classes` (no admin / UAC elevation required).
   - One-click clean unregister command restores original system associations.
   - Windows native print wizard invoke via `rundll32.exe shimgvw.dll,ImageView_PrintTo`.
   - Crash handler generates portable text dumps with environment diagnostics on panic.

---

## Development & Verification

The project provides npm script shortcuts for cross-platform convenience:

```bash
# Run unit & integration tests across all workspace crates
npm test
# (Equivalent to: cargo test --workspace)

# Run strict clippy analysis
npm run check
# (Equivalent to: cargo clippy --workspace --all-targets)

# Release build
npm run build:full
# (Equivalent to: cargo build --workspace --release)
```

---

## License

MIT OR Apache-2.0
