use becomeimage_core::config::{Settings, Theme};
use becomeimage_core::paths::PortablePaths;
use tempfile::tempdir;

#[test]
fn default_settings_have_expected_sane_values() {
    let settings = Settings::default();
    assert_eq!(settings.theme, Theme::Dark);
    assert_eq!(settings.volume, 1.0);
    assert!(settings.preload_adjacent);
    assert!(settings.font_size >= 12.0 && settings.font_size <= 32.0);
    assert!(settings.car_audio_threshold_seconds >= 3.0);
    assert!(settings.last_directory.is_none());
    assert!(settings.last_audio_file.is_none());
}

#[test]
fn settings_roundtrip_to_yaml_in_portable_dir() {
    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());

    let original = Settings {
        volume: 0.75,
        font_size: 18.0,
        preload_adjacent: false,
        last_directory: Some("/test/photos".into()),
        ..Settings::default()
    };

    original.save_to(&paths.settings_file).expect("save settings");

    assert!(paths.settings_file.exists());

    let loaded = Settings::load_from(&paths.settings_file).expect("load settings");
    assert_eq!(loaded.volume, 0.75);
    assert_eq!(loaded.font_size, 18.0);
    assert!(!loaded.preload_adjacent);
    assert_eq!(loaded.last_directory.as_deref(), Some("/test/photos"));
}

#[test]
fn settings_fallback_to_default_when_missing_or_corrupted() {
    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());

    // 1. Missing file -> loads default cleanly
    let loaded = Settings::load_or_default(&paths.settings_file);
    assert_eq!(loaded.theme, Theme::Dark);

    // 2. Corrupted file -> falls back to default
    std::fs::write(&paths.settings_file, "INVALID_YAML: [:::").expect("write corrupted file");
    let fallback = Settings::load_or_default(&paths.settings_file);
    assert_eq!(fallback.theme, Theme::Dark);
    assert_eq!(fallback.volume, 1.0);
}

#[test]
fn portable_paths_stay_strictly_local() {
    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());

    assert_eq!(paths.settings_file, dir.path().join("siv_settings.yaml"));
    assert_eq!(paths.thumbnail_db_file, dir.path().join("thumbnails.redb"));
    assert_eq!(paths.crash_reports_dir, dir.path().join("crash_reports"));
}
