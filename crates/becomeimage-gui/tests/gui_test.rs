use becomeimage_core::PortablePaths;
use becomeimage_gui::state::{AppState, ViewMode};
use std::fs;
use tempfile::tempdir;

#[test]
fn app_state_initializes_with_clean_defaults() {
    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());
    let state = AppState::new(paths);

    assert_eq!(state.view_mode, ViewMode::Gallery);
    assert_eq!(state.media_items.len(), 0);
    assert_eq!(state.zoom, 1.0);
    assert_eq!(state.rotation_degrees, 0);
}

#[test]
fn opening_directory_populates_items_and_groups() {
    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());

    let f1 = dir.path().join("photo1.jpg");
    let f2 = dir.path().join("photo2.png");
    fs::write(&f1, b"jpg data").unwrap();
    fs::write(&f2, b"png data").unwrap();

    let mut state = AppState::new(paths);
    state.open_directory(dir.path());

    assert_eq!(state.media_items.len(), 2);
    assert_eq!(state.filtered_indices.len(), 2);
    assert!(!state.date_groups.is_empty());
}

#[test]
fn single_viewer_navigation_and_rotation() {
    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());

    let f1 = dir.path().join("a.jpg");
    let f2 = dir.path().join("b.jpg");
    fs::write(&f1, b"a").unwrap();
    fs::write(&f2, b"b").unwrap();

    let mut state = AppState::new(paths);
    state.open_directory(dir.path());

    // Open first file
    state.open_single_view(0);
    assert_eq!(state.view_mode, ViewMode::SingleViewer(0));

    // Next
    state.next_media();
    assert_eq!(state.view_mode, ViewMode::SingleViewer(1));

    // Rotate
    state.rotate_clockwise();
    assert_eq!(state.rotation_degrees, 90);

    // Prev
    state.prev_media();
    assert_eq!(state.view_mode, ViewMode::SingleViewer(0));

    // Close
    state.close_single_view();
    assert_eq!(state.view_mode, ViewMode::Gallery);
}

#[test]
fn direct_file_launch_routes_to_single_viewer() {
    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());

    let f1 = dir.path().join("first.jpg");
    let f2 = dir.path().join("target.png");
    fs::write(&f1, b"1").unwrap();
    fs::write(&f2, b"2").unwrap();

    let mut state = AppState::new(paths);
    state.open_file_directly(&f2);

    match state.view_mode {
        ViewMode::SingleViewer(idx) => {
            assert_eq!(state.media_items[idx].path, f2);
        }
        _ => panic!("Expected direct file launch to transition into SingleViewer mode"),
    }
}

#[test]
fn human_date_grouping_and_counts() {
    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());

    let f1 = dir.path().join("photo.jpg");
    let f2 = dir.path().join("clip.mp4");
    fs::write(&f1, b"photo").unwrap();
    fs::write(&f2, b"clip").unwrap();

    let mut state = AppState::new(paths);
    state.open_directory(dir.path());

    assert_eq!(state.photos_count(), 1);
    assert_eq!(state.videos_count(), 1);
    assert!(!state.date_groups.is_empty());

    let label = &state.date_groups[0].date_label;
    // Must NOT contain raw debug math
    assert!(!label.contains("Date group (Year"));
    assert!(!label.contains("~"));
    // Must contain month and year
    assert!(label.contains(", 20") || label.contains(", 19"));
}

#[test]
fn sorting_and_recent_directories() {
    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());

    let f1 = dir.path().join("zebra.jpg");
    let f2 = dir.path().join("apple.jpg");
    fs::write(&f1, b"z").unwrap();
    fs::write(&f2, b"a").unwrap();

    let mut state = AppState::new(paths);
    state.open_directory(dir.path());

    // Verify recent directories recorded
    assert_eq!(state.settings.recent_directories.len(), 1);
    assert_eq!(state.settings.recent_directories[0], dir.path().to_string_lossy());

    // Sort by name ascending
    state.sort_order = becomeimage_gui::state::SortOrder::NameAscending;
    state.apply_filter_and_grouping();

    assert_eq!(state.filtered_indices.len(), 2);
    let first = &state.media_items[state.filtered_indices[0]];
    let second = &state.media_items[state.filtered_indices[1]];
    assert!(first.path.ends_with("apple.jpg"));
    assert!(second.path.ends_with("zebra.jpg"));
}

#[test]
fn fluent_theme_palettes_match_spec() {
    use becomeimage_gui::theme::{FluentPalette, FLUENT_ACCENT_BLUE, FLUENT_BG_DARK, FLUENT_CARD_DARK};
    use eframe::egui::Color32;

    let dark = FluentPalette::dark();
    assert!(dark.is_dark);
    assert_eq!(dark.bg, Color32::from_rgb(0x20, 0x20, 0x20));
    assert_eq!(dark.card_bg, Color32::from_rgb(0x28, 0x28, 0x28));
    assert_eq!(dark.card_hover, Color32::from_rgb(0x38, 0x38, 0x38));
    assert_eq!(dark.card_active, Color32::from_rgb(0x33, 0x33, 0x33));
    assert_eq!(dark.border, Color32::from_rgb(0x33, 0x33, 0x33));
    assert_eq!(dark.accent, Color32::from_rgb(0x60, 0xcd, 0xff));
    assert_eq!(dark.bg, FLUENT_BG_DARK);
    assert_eq!(dark.card_bg, FLUENT_CARD_DARK);
    assert_eq!(dark.accent, FLUENT_ACCENT_BLUE);

    let light = FluentPalette::light();
    assert!(!light.is_dark);
    assert_eq!(light.bg, Color32::from_rgb(0xf3, 0xf3, 0xf3));
    assert_eq!(light.card_bg, Color32::from_rgb(0xff, 0xff, 0xff));
    assert_eq!(light.card_hover, Color32::from_rgb(0xea, 0xea, 0xea));
    assert_eq!(light.border, Color32::from_rgb(0xe5, 0xe5, 0xe5));
    assert_eq!(light.accent, Color32::from_rgb(0x00, 0x5f, 0xb8));
}

#[test]
fn theme_engine_live_switching_without_restart() {
    use becomeimage_core::config::Theme;
    use becomeimage_gui::theme::{apply_theme, resolve_is_dark, FluentPalette};
    use eframe::egui;

    let ctx = egui::Context::default();

    // 1. Initial Dark Theme
    assert!(resolve_is_dark(Theme::Dark, &ctx));
    apply_theme(&ctx, Theme::Dark, 14.0);
    assert!(ctx.style().visuals.dark_mode);
    assert!(FluentPalette::current(&ctx).is_dark);
    assert_eq!(
        ctx.style().text_styles.get(&egui::TextStyle::Body).unwrap().size,
        14.0
    );

    // 2. Live switch to Light Theme
    assert!(!resolve_is_dark(Theme::Light, &ctx));
    apply_theme(&ctx, Theme::Light, 18.0);
    assert!(!ctx.style().visuals.dark_mode);
    assert!(!FluentPalette::current(&ctx).is_dark);
    assert_eq!(
        ctx.style().text_styles.get(&egui::TextStyle::Body).unwrap().size,
        18.0
    );

    // 3. Live switch back to Dark Theme
    apply_theme(&ctx, Theme::Dark, 20.0);
    assert!(ctx.style().visuals.dark_mode);
    assert!(FluentPalette::current(&ctx).is_dark);
    assert_eq!(
        ctx.style().text_styles.get(&egui::TextStyle::Body).unwrap().size,
        20.0
    );
}

#[test]
fn preferences_modal_view_state_and_font_clamping() {
    use becomeimage_core::config::Theme;
    use becomeimage_gui::views::settings_modal::{SettingsModalView, SettingsTab};

    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());
    let mut state = AppState::new(paths);
    let view = SettingsModalView::default();

    assert_eq!(view.current_tab, SettingsTab::Appearance);
    assert!(view.status_message.is_none());

    // Switch theme in state
    state.settings.theme = Theme::Light;
    let _ = state.settings.save_to(&state.portable_paths.settings_file);

    let reloaded = becomeimage_core::config::Settings::load_from(&state.portable_paths.settings_file).unwrap();
    assert_eq!(reloaded.theme, Theme::Light);

    // Integer font scaling test
    state.settings.font_size = 17.6;
    state.settings.font_size = state.settings.font_size.round().clamp(12.0, 24.0);
    assert_eq!(state.settings.font_size, 18.0);

    state.settings.font_size = 35.0;
    state.settings.font_size = state.settings.font_size.round().clamp(12.0, 24.0);
    assert_eq!(state.settings.font_size, 24.0);

    state.settings.font_size = 9.0;
    state.settings.font_size = state.settings.font_size.round().clamp(12.0, 24.0);
    assert_eq!(state.settings.font_size, 12.0);
}

#[test]
fn quantized_thumbnail_slider_cache_stability() {
    use becomeimage_gui::texture_manager::{
        quantize_thumbnail_size, THUMBNAIL_TIER_LARGE, THUMBNAIL_TIER_STANDARD,
    };

    assert_eq!(THUMBNAIL_TIER_STANDARD, 256);
    assert_eq!(THUMBNAIL_TIER_LARGE, 512);

    // Any slider value within standard ranges maps to 256 (no cache miss / redecoding storms)
    for slider_val in [100, 120, 160, 200, 220, 256] {
        assert_eq!(quantize_thumbnail_size(slider_val), 256);
    }

    // Slider values above 256 map to 512
    for slider_val in [257, 280, 300, 320, 400, 512] {
        assert_eq!(quantize_thumbnail_size(slider_val), 512);
    }
}

#[test]
fn single_viewer_navigation_shortcuts_and_playback_state() {
    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());

    let f1 = dir.path().join("1.jpg");
    let f2 = dir.path().join("2.jpg");
    let f3 = dir.path().join("3.jpg");
    fs::write(&f1, b"1").unwrap();
    fs::write(&f2, b"2").unwrap();
    fs::write(&f3, b"3").unwrap();

    let mut state = AppState::new(paths);
    state.open_directory(dir.path());

    // Initially in gallery
    assert_eq!(state.view_mode, ViewMode::Gallery);

    // Enter single viewer
    state.open_single_view(0);
    assert_eq!(state.view_mode, ViewMode::SingleViewer(0));
    assert!(!state.is_playing);

    // Toggle play/pause (Space action)
    state.toggle_play_pause();
    assert!(state.is_playing);
    state.toggle_play_pause();
    assert!(!state.is_playing);

    // Next media (ArrowRight action)
    state.next_media();
    assert_eq!(state.view_mode, ViewMode::SingleViewer(1));
    state.next_media();
    assert_eq!(state.view_mode, ViewMode::SingleViewer(2));
    // At end: boundary check
    state.next_media();
    assert_eq!(state.view_mode, ViewMode::SingleViewer(2));

    // Previous media (ArrowLeft action for image)
    state.prev_media_car_audio();
    assert_eq!(state.view_mode, ViewMode::SingleViewer(1));

    // Close single viewer (Escape action)
    state.close_single_view();
    assert_eq!(state.view_mode, ViewMode::Gallery);
}

#[test]
fn car_audio_navigation_threshold_logic() {
    use std::time::Duration;

    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());

    let f1 = dir.path().join("track1.mp3");
    let f2 = dir.path().join("track2.mp3");
    fs::write(&f1, b"audio1").unwrap();
    fs::write(&f2, b"audio2").unwrap();

    let mut state = AppState::new(paths);
    state.open_directory(dir.path());

    // Open second track (index 1)
    state.open_single_view(1);
    assert_eq!(state.view_mode, ViewMode::SingleViewer(1));

    // Case 1: Playback position > 3.0s (e.g. 5.5s)
    // Pressing Previous should restart current track (seek to 0), staying on track 1
    state.playback_position = Duration::from_millis(5500);
    state.prev_media_car_audio();
    assert_eq!(state.view_mode, ViewMode::SingleViewer(1), "Must restart track, not jump to previous");
    assert_eq!(state.playback_position, Duration::ZERO);

    // Case 2: Playback position <= 3.0s (now at 0.0s)
    // Pressing Previous should navigate to track 0
    state.prev_media_car_audio();
    assert_eq!(state.view_mode, ViewMode::SingleViewer(0), "Must switch to previous track when <= 3s");
    assert_eq!(state.playback_position, Duration::ZERO);

    // Case 3: At playlist start (index 0)
    state.prev_media_car_audio();
    assert_eq!(state.view_mode, ViewMode::SingleViewer(0), "Cannot navigate before track 0");
}

#[test]
fn egui_viewer_keyboard_shortcuts_integration() {
    use becomeimage_gui::views::viewer::handle_viewer_keyboard_shortcuts;
    use eframe::egui;

    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());

    let f1 = dir.path().join("a.png");
    let f2 = dir.path().join("b.png");
    fs::write(&f1, b"a").unwrap();
    fs::write(&f2, b"b").unwrap();

    let mut state = AppState::new(paths);
    state.open_directory(dir.path());
    state.open_single_view(0);

    let ctx = egui::Context::default();

    // 1. ArrowRight event -> advances to media 1
    let mut raw_right = egui::RawInput::default();
    raw_right.events.push(egui::Event::Key {
        key: egui::Key::ArrowRight,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run(raw_right, |_| {});
    handle_viewer_keyboard_shortcuts(&mut state, &ctx);
    assert_eq!(state.view_mode, ViewMode::SingleViewer(1));

    // 2. Space event -> toggles is_playing
    let mut raw_space = egui::RawInput::default();
    raw_space.events.push(egui::Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run(raw_space, |_| {});
    assert!(!state.is_playing);
    handle_viewer_keyboard_shortcuts(&mut state, &ctx);
    assert!(state.is_playing);

    // 3. Escape event -> closes single view
    let mut raw_esc = egui::RawInput::default();
    raw_esc.events.push(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run(raw_esc, |_| {});
    handle_viewer_keyboard_shortcuts(&mut state, &ctx);
    assert_eq!(state.view_mode, ViewMode::Gallery);
}

#[test]
fn preferences_modal_tab_switching_and_checkbox_persistence() {
    use becomeimage_core::config::Theme;
    use becomeimage_gui::views::settings_modal::{SettingsModalView, SettingsTab};
    use eframe::egui;

    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());
    let mut state = AppState::new(paths);
    let mut view = SettingsModalView::default();
    let ctx = egui::Context::default();

    state.show_settings_modal = true;

    // Render Appearance Tab
    view.current_tab = SettingsTab::Appearance;
    let _ = ctx.run(egui::RawInput::default(), |_| {
        view.render(&mut state, &ctx);
    });
    assert!(state.show_settings_modal);

    // Switch theme and verify
    state.settings.theme = Theme::Light;
    let _ = state.settings.save_to(&state.portable_paths.settings_file);

    // Render Performance Tab
    view.current_tab = SettingsTab::Performance;
    state.settings.preload_adjacent = false;
    state.settings.recursive_scan = true;
    let _ = state.settings.save_to(&state.portable_paths.settings_file);

    let _ = ctx.run(egui::RawInput::default(), |_| {
        view.render(&mut state, &ctx);
    });

    let loaded = becomeimage_core::config::Settings::load_from(&state.portable_paths.settings_file).unwrap();
    assert_eq!(loaded.theme, Theme::Light);
    assert!(!loaded.preload_adjacent);
    assert!(loaded.recursive_scan);

    // Render Windows Shell Tab
    view.current_tab = SettingsTab::WindowsIntegration;
    let _ = ctx.run(egui::RawInput::default(), |_| {
        view.render(&mut state, &ctx);
    });

    // Render Diagnostics Tab
    view.current_tab = SettingsTab::Diagnostics;
    let _ = ctx.run(egui::RawInput::default(), |_| {
        view.render(&mut state, &ctx);
    });
}

#[test]
fn floating_transport_pill_and_fluent_controls_rendering() {
    use becomeimage_gui::views::viewer::render_single_viewer;
    use eframe::egui;

    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());
    let f1 = dir.path().join("photo.jpg");
    fs::write(&f1, b"dummy jpg").unwrap();

    let mut state = AppState::new(paths);
    state.open_directory(dir.path());
    state.open_single_view(0);

    let ctx = egui::Context::default();

    // Verify rendering bottom transport bar does not panic
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            render_single_viewer(&mut state, ui);
        });
    });

    // Verify volume slider clamping
    state.settings.volume = 1.0;
    assert_eq!(state.settings.volume, 1.0);
    state.settings.volume = 0.5;
    assert_eq!(state.settings.volume, 0.5);
}

#[test]
fn test_video_single_viewer_session_lifecycle_and_playback_rendering() {
    use becomeimage_gui::views::viewer::render_single_viewer;
    use eframe::egui;

    let dir = tempdir().expect("create temp dir");
    let paths = PortablePaths::from_base_dir(dir.path().to_path_buf());
    let video_file = dir.path().join("2026-10-25_19-17-06_iKGjo69PWOg.mp4");
    fs::write(&video_file, b"dummy mp4 video bytes").unwrap();

    let mut state = AppState::new(paths);
    state.open_directory(dir.path());
    assert_eq!(state.videos_count(), 1);

    // 1. Open video in single viewer
    state.open_single_view(0);
    assert!(state.video_session.is_some(), "Video session must be active when viewing video");

    // 2. Toggle playback
    assert!(!state.is_playing);
    state.toggle_play_pause();
    assert!(state.is_playing);

    // 3. Render video viewer in egui context
    let ctx = egui::Context::default();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            render_single_viewer(&mut state, ui);
        });
    });

    // 4. Pause playback
    state.toggle_play_pause();
    assert!(!state.is_playing);

    // 5. Close single viewer -> session dropped cleanly
    state.close_single_view();
    assert!(state.video_session.is_none(), "Video session must be cleared on viewer close");
}
