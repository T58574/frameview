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
