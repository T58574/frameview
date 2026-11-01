# ADR 0002: Scope Reduction and Portable Storage

Camera RAW (60+ camera formats via LibRaw) and complex Photoshop PSD/PSB parsers with vector masks and specialized color modes were explicitly dropped from the project scope to eliminate massive C-library compilation bloat and focus on fast raster/modern image and video workflows. All persistent state (`siv_settings.yaml` and `redb` thumbnail cache database) is stored strictly in portable mode beside the executable, completely avoiding AppData pollution.
