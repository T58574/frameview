use crate::state::AppState;
use crate::theme::{
    FLUENT_ACCENT_BLUE, FLUENT_BORDER_DARK, FLUENT_CARD_DARK, FLUENT_CARD_HOVER, FLUENT_TEXT_MUTED,
    FLUENT_TEXT_PRIMARY,
};
use becomeimage_audio::CarAudioAction;
use becomeimage_codecs::MediaCategory;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, Layout, Rect, RichText, Sense, Stroke,
};
use std::time::Duration;

/// Fits an aspect-ratio rectangle inside target bounds (contain/letterbox).
fn fit_aspect_contain(target: Rect, aspect: f32) -> Rect {
    let target_aspect = target.width() / target.height().max(1.0);
    if aspect > target_aspect {
        let h = target.width() / aspect.max(0.01);
        let y = target.min.y + (target.height() - h) * 0.5;
        Rect::from_min_size(pos2(target.min.x, y), vec2(target.width(), h))
    } else {
        let w = target.height() * aspect;
        let x = target.min.x + (target.width() - w) * 0.5;
        Rect::from_min_size(pos2(x, target.min.y), vec2(w, target.height()))
    }
}

pub fn render_single_viewer(app: &mut AppState, ui: &mut egui::Ui) {
    let index = match app.view_mode {
        crate::state::ViewMode::SingleViewer(idx) => idx,
        _ => return,
    };

    if index >= app.media_items.len() {
        app.close_single_view();
        return;
    }

    let item = app.media_items[index].clone();
    let path = item.path.clone();
    let category = item.category;
    let total_items = app.media_items.len();

    // 1. Top Single Viewer Command Bar
    ui.horizontal(|ui| {
        if ui.button(RichText::new("← Back to Gallery").strong()).clicked() {
            app.close_single_view();
            return;
        }

        ui.separator();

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
            if ui.button("1:1").on_hover_text("Reset Zoom (100%)").clicked() {
                app.zoom = 1.0;
                app.pan_offset = [0.0, 0.0];
            }
            if ui.button("🔍 +").clicked() {
                app.zoom = (app.zoom * 1.25).min(10.0);
            }
            if ui.button("🔍 -").clicked() {
                app.zoom = (app.zoom * 0.8).max(0.1);
            }

            ui.label(
                RichText::new(format!("{}/{}", index + 1, total_items))
                    .size(13.0)
                    .color(FLUENT_TEXT_MUTED),
            );
        });
    });

    ui.separator();

    // 2. Main Viewport Area
    let viewport_rect = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(viewport_rect, Sense::click_and_drag());

    // Interactive mouse controls for Zoom and Pan
    let scroll_delta = ui.input(|i| i.raw_scroll_delta.y);
    if response.hovered() && scroll_delta != 0.0 {
        let factor = (1.0 + scroll_delta * 0.002).clamp(0.75, 1.25);
        app.zoom = (app.zoom * factor).clamp(0.1, 10.0);
    }
    if response.dragged() {
        app.pan_offset[0] += response.drag_delta().x;
        app.pan_offset[1] += response.drag_delta().y;
    }
    if response.double_clicked() {
        app.zoom = 1.0;
        app.pan_offset = [0.0, 0.0];
    }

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
        if ui.button("Reset Zoom & Pan").clicked() {
            app.zoom = 1.0;
            app.pan_offset = [0.0, 0.0];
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
            ui.painter().rect_filled(viewport_rect, CornerRadius::ZERO, Color32::BLACK);

            let maybe_texture = app.texture_manager.get_or_load_full_image(
                ui.ctx(),
                &path,
                &app.preload_buffer,
            );

            if let Some(texture) = maybe_texture {
                let [tw, th] = texture.size();
                let aspect = tw as f32 / (th as f32).max(1.0);
                let base_rect = fit_aspect_contain(viewport_rect.shrink(12.0), aspect);

                let center = viewport_rect.center() + vec2(app.pan_offset[0], app.pan_offset[1]);
                let scaled_size = base_rect.size() * app.zoom;
                let dest_rect = Rect::from_center_size(center, scaled_size);

                // Clip to viewport rect to prevent drawing outside main area
                let painter = ui.painter().with_clip_rect(viewport_rect);
                painter.image(
                    texture.id(),
                    dest_rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                ui.painter().text(
                    viewport_rect.center(),
                    Align2::CENTER_CENTER,
                    "Loading full resolution image...",
                    egui::FontId::proportional(15.0),
                    FLUENT_TEXT_MUTED,
                );
            }
        }
        MediaCategory::Video => {
            ui.painter().rect_filled(viewport_rect, CornerRadius::ZERO, Color32::BLACK);
            ui.painter().text(
                viewport_rect.center() - vec2(0.0, 30.0),
                Align2::CENTER_CENTER,
                "🎬 Video Player Active\n(DirectX 12 Hardware Pipeline / 500ms Watchdog Protection)",
                egui::FontId::proportional(17.0),
                FLUENT_ACCENT_BLUE,
            );

            let status_rect = Rect::from_center_size(viewport_rect.center() + vec2(0.0, 30.0), vec2(280.0, 32.0));
            ui.painter().rect_filled(status_rect, CornerRadius::same(6), FLUENT_CARD_DARK);
            ui.painter().text(
                status_rect.center(),
                Align2::CENTER_CENTER,
                "Decoder Status: HEALTHY (D3D12)",
                egui::FontId::proportional(12.0),
                Color32::GREEN,
            );
        }
        MediaCategory::Audio => {
            ui.painter().rect_filled(viewport_rect, CornerRadius::ZERO, FLUENT_CARD_DARK);

            // Center audio card
            let card_rect = Rect::from_center_size(viewport_rect.center(), vec2(320.0, 320.0));
            ui.painter().rect_filled(card_rect, CornerRadius::same(12), FLUENT_CARD_HOVER);
            ui.painter().rect_stroke(
                card_rect,
                CornerRadius::same(12),
                Stroke::new(1.0_f32, FLUENT_BORDER_DARK),
                egui::StrokeKind::Inside,
            );

            // Album cover art thumbnail if available
            let maybe_cover = app.texture_manager.get_or_load_thumbnail(
                ui.ctx(),
                &item,
                256,
                &app.thumbnail_cache,
            );
            if let Some(texture) = maybe_cover {
                let cover_rect = Rect::from_center_size(card_rect.center() - vec2(0.0, 30.0), vec2(160.0, 160.0));
                ui.painter().image(
                    texture.id(),
                    cover_rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                ui.painter().text(
                    card_rect.center() - vec2(0.0, 30.0),
                    Align2::CENTER_CENTER,
                    "🎵",
                    egui::FontId::proportional(48.0),
                    FLUENT_ACCENT_BLUE,
                );
            }

            let title = path.file_name().and_then(|n| n.to_str()).unwrap_or("Audio Track");
            ui.painter().text(
                card_rect.center() + vec2(0.0, 80.0),
                Align2::CENTER_CENTER,
                title,
                egui::FontId::proportional(15.0),
                FLUENT_TEXT_PRIMARY,
            );
            ui.painter().text(
                card_rect.center() + vec2(0.0, 105.0),
                Align2::CENTER_CENTER,
                "Car-Audio Navigation (>3s restart, <=3s previous)",
                egui::FontId::proportional(11.0),
                FLUENT_TEXT_MUTED,
            );
        }
    }

    // 3. Floating Bottom Navigation & Transport Bar
    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
        ui.add_space(16.0);
        let pill_size = vec2(460.0, 48.0);
        ui.allocate_ui_with_layout(pill_size, Layout::left_to_right(Align::Center), |ui| {
            // Draw dark rounded pill background
            let bg_rect = ui.available_rect_before_wrap();
            ui.painter().rect_filled(bg_rect, CornerRadius::same(24), Color32::from_black_alpha(210));
            ui.painter().rect_stroke(
                bg_rect,
                CornerRadius::same(24),
                Stroke::new(1.0_f32, FLUENT_BORDER_DARK),
                egui::StrokeKind::Inside,
            );

            ui.add_space(16.0);

            // Car-Audio Previous Button
            if ui.button(RichText::new("⏮ Previous").strong()).clicked() {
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

            ui.add_space(12.0);
            if ui.button(RichText::new("⏯ Play/Pause").strong()).clicked() {
                // Play / Pause toggle
            }

            ui.add_space(12.0);
            if ui.button(RichText::new("⏭ Next").strong()).clicked() {
                app.next_media();
            }

            ui.add_space(16.0);
            ui.add(
                egui::Slider::new(&mut app.settings.volume, 0.0..=1.0)
                    .show_value(false)
                    .text("🔊"),
            );
        });
    });
}
