# FrameView

Native Windows 11 media gallery and viewer built in pure Rust with zero WebView overhead. Designed around a dark Fluent UI aesthetic with date-grouped virtualized thumbnail grids, timeline scrubbing, hardware-accelerated video decoding, and portable settings.

## Features

- **Native Rust GUI**: `eframe` / `egui` / `wgpu` interface with Fluent Dark and Light theme support, GPU texture uploads, and keyboard-first navigation.
- **Broad Format Support**: Image decoding for JPEG, PNG, WebP, AVIF, TIFF, EXR, HDR, QOI, and JPEG XL with EXIF/XMP metadata extraction.
- **Persistent Thumbnail Cache**: Quantized disk cache backed by `redb` (`thumbnails.redb`) for fast folder browsing.
- **Video & Audio Playback**: Windows Media Foundation hardware video decoding, poster frame extraction, fallback watchdog, and built-in audio playback (MP3, FLAC, WAV, OGG, AAC) with album art.
- **Portable Windows Integration**: Non-elevated HKCU file associations, native folder picker, and Windows Print Wizard support.

## Workspace Layout

```text
crates/
├── becomeimage-core/     # Portable paths and YAML settings engine
├── becomeimage-codecs/   # Image decoding, EXIF/XMP metadata, redb thumbnail cache
├── becomeimage-audio/    # Audio playback engine and album art extraction
├── becomeimage-video/    # Media Foundation HW video pipeline and fallback chain
├── becomeimage-win/      # Windows HKCU associations, dialogs, and print integration
└── becomeimage-gui/      # Fluent UI gallery, timeline scrubber, and media viewer
docs/adr/                 # Architecture Decision Records
GLOSSARY.md               # Domain terminology
```

## Build & Test

Requires Rust (2024 edition) on Windows 10/11 for full native media features.

```bash
git clone https://github.com/T58574/frameview.git
cd frameview

# Run tests and lints
cargo test --workspace
cargo clippy --workspace --all-targets

# Release build
cargo build --release --workspace
```

## License

MIT. See [LICENSE](LICENSE).
