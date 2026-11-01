use crate::state::{AppState, ViewMode};
use crate::theme::{FLUENT_ACCENT_BLUE, FLUENT_CARD_DARK, FLUENT_TEXT_MUTED, FLUENT_TEXT_PRIMARY};
use becomeimage_audio::CarAudioAction;
use becomeimage_codecs::MediaCategory;
use eframe::egui::{self, Align, CornerRadius, Layout, RichText, Sense};
use std::time::Duration;

pub fn render_single_viewer(app: &mut AppState, ui: &mut egui::Ui) {
    let index = match app.view_mode {
        ViewMode::SingleViewer(idx) => idx,
        ViewMode::Gallery => return,
    };

    if index >= app.media_items.len() {
        app.close_single_view();
        return;
    }

    let path = app.media_items[index].path.clone();
    let category = app.media_items[index].category;
    let total_items = app.media_items.len();

    // Check keyboard navigation
    if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
        app.next_media();
    }
    if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
        app.prev_media();
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.close_single_view();
        return;
    }

    // Top control strip: Back to gallery, file name, metadata button
    ui.horizontal(|ui| {
        if ui.button("← Back to Gallery").clicked() {
            app.close_single_view();
            return;
        }

        let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or("Media");
        ui.label(RichText::new(filename).size(15.0).strong().color(FLUENT_TEXT_PRIMARY));

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("🖨 Print").clicked() {
                let cmd = becomeimage_win::print::format_rundll32_command(&path, None);
                let _ = becomeimage_win::invoke_print_wizard(&cmd);
            }
            if ui.button("↻ Rotate").clicked() {
                app.rotate_clockwise();
            }
            ui.label(
                RichText::new(format!("{}/{}", index + 1, total_items))
                    .size(13.0)
                    .color(FLUENT_TEXT_MUTED),
            );
        });
    });

    ui.separator();

    // Main viewport area
    let viewport_rect = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(viewport_rect, Sense::click_and_drag());

    // Context menu on right click
    response.context_menu(|ui| {
        if ui.button("Copy File Path").clicked() {
            ui.ctx().copy_text(path.to_string_lossy().to_string());
            ui.close_menu();
        }
        if ui.button("Rotate 90° Clockwise").clicked() {
            app.rotate_clockwise();
            ui.close_menu();
        }
        if ui.button("Print Image...").clicked() {
            let cmd = becomeimage_win::print::format_rundll32_command(&path, None);
            let _ = becomeimage_win::invoke_print_wizard(&cmd);
            ui.close_menu();
        }
        if let Some(ref meta) = app.selected_item_metadata {
            ui.separator();
            ui.label(RichText::new("Metadata").strong());
            ui.label(format!("Dimensions: {}x{}", meta.width, meta.height));
            ui.label(format!("Format: {}", meta.format));
            if let Some(ref date) = meta.date_taken {
                ui.label(format!("Date: {date}"));
            }
        }
    });

    // Content renderer based on category
    match category {
        MediaCategory::Image => {
            // Check preload cache first!
            let maybe_image = app.preload_buffer.get_cached(&path);

            ui.painter().rect_filled(viewport_rect, CornerRadius::ZERO, egui::Color32::BLACK);

            if let Some(decoded) = maybe_image {
                ui.painter().text(
                    viewport_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!(
                        "🖼 Image: {}x{}\n(Zoom: {:.1}x | Rotation: {}°)",
                        decoded.width, decoded.height, app.zoom, app.rotation_degrees
                    ),
                    egui::FontId::proportional(16.0),
                    FLUENT_TEXT_PRIMARY,
                );
            } else {
                ui.painter().text(
                    viewport_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Loading image...",
                    egui::FontId::proportional(14.0),
                    FLUENT_TEXT_MUTED,
                );
            }
        }
        MediaCategory::Video => {
            ui.painter().rect_filled(viewport_rect, CornerRadius::ZERO, egui::Color32::BLACK);
            ui.painter().text(
                viewport_rect.center(),
                egui::Align2::CENTER_CENTER,
                "🎬 Video Stream Active\n(Hardware Decoded with 500ms Watchdog Protection)",
                egui::FontId::proportional(16.0),
                FLUENT_ACCENT_BLUE,
            );
        }
        MediaCategory::Audio => {
            ui.painter().rect_filled(viewport_rect, CornerRadius::ZERO, FLUENT_CARD_DARK);
            ui.painter().text(
                viewport_rect.center(),
                egui::Align2::CENTER_CENTER,
                format!(
                    "🎵 Audio Track: {}\nCar-Audio Navigation Enabled (>3s resets, <=3s switches)",
                    path.file_name().and_then(|n| n.to_str()).unwrap_or("track")
                ),
                egui::FontId::proportional(16.0),
                FLUENT_TEXT_PRIMARY,
            );
        }
    }

    // Bottom playback navigation bar
    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            // Car audio skip logic for Previous button:
            if ui.button("⏮ Previous").clicked() {
                if category == MediaCategory::Audio {
                    let action = app.car_audio_state.on_previous(Duration::from_secs(1));
                    match action {
                        CarAudioAction::Seek(_) => {
                            // Restart current track
                        }
                        CarAudioAction::PreviousTrack => {
                            app.prev_media();
                        }
                        _ => {}
                    }
                } else {
                    app.prev_media();
                }
            }

            ui.add_space(8.0);
            if ui.button("⏯ Play/Pause").clicked() {
                // Toggle playback
            }

            ui.add_space(8.0);
            if ui.button("⏭ Next").clicked() {
                app.next_media();
            }

            ui.add_space(20.0);
            ui.add(egui::Slider::new(&mut app.settings.volume, 0.0..=1.0).text("🔊 Volume"));
        });
    });
}
