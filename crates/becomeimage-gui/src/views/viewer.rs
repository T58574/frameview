use crate::state::AppState;
use crate::theme::FluentPalette;
use becomeimage_codecs::MediaCategory;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, Layout, Rect, RichText, Sense, Stroke,
    UiBuilder,
};
use std::time::Duration;

/// Handles keyboard navigation shortcuts in single viewer mode.
///
/// Supported shortcuts:
/// - Escape: close single viewer and return to gallery
/// - ArrowRight: next media
/// - ArrowLeft: previous media (respects car-audio track restart threshold)
/// - Space: toggle play/pause
pub fn handle_viewer_keyboard_shortcuts(app: &mut AppState, ctx: &egui::Context) {
    if ctx.wants_keyboard_input() {
        return;
    }

    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        app.close_single_view();
        return;
    }

    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight)) {
        app.next_media();
    }

    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft)) {
        app.prev_media_car_audio();
    }

    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
        app.toggle_play_pause();
    }
}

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
    handle_viewer_keyboard_shortcuts(app, ui.ctx());

    let palette = FluentPalette::current(ui.ctx());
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
        ui.label(RichText::new(filename).size(15.0_f32).strong().color(palette.text_primary));

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("🖨 Print").clicked() {
                let cmd = becomeimage_win::print::format_rundll32_command(&path, None);
                let _ = becomeimage_win::invoke_print_wizard(&cmd);
            }
            if ui.button("↻ Rotate").clicked() {
                app.rotate_clockwise();
            }
            if ui.button("1:1").on_hover_text("Reset Zoom (100%)").clicked() {
                app.zoom = 1.0_f32;
                app.pan_offset = [0.0_f32, 0.0_f32];
            }
            if ui.button("🔍 +").clicked() {
                app.zoom = (app.zoom * 1.25_f32).min(10.0_f32);
            }
            if ui.button("🔍 -").clicked() {
                app.zoom = (app.zoom * 0.8_f32).max(0.1_f32);
            }

            ui.label(
                RichText::new(format!("{}/{}", index + 1, total_items))
                    .size(13.0_f32)
                    .color(palette.text_muted),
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
                    Rect::from_min_max(pos2(0.0_f32, 0.0_f32), pos2(1.0_f32, 1.0_f32)),
                    Color32::WHITE,
                );
            } else if let Some(thumb) = app.texture_manager.get_or_load_thumbnail(
                ui.ctx(),
                &item,
                512,
                &app.thumbnail_cache,
            ) {
                // Instant preview from thumbnail cache while full resolution decodes
                let [tw, th] = thumb.size();
                let aspect = tw as f32 / (th as f32).max(1.0_f32);
                let base_rect = fit_aspect_contain(viewport_rect.shrink(12.0_f32), aspect);

                let center = viewport_rect.center() + vec2(app.pan_offset[0], app.pan_offset[1]);
                let scaled_size = base_rect.size() * app.zoom;
                let dest_rect = Rect::from_center_size(center, scaled_size);

                let painter = ui.painter().with_clip_rect(viewport_rect);
                painter.image(
                    thumb.id(),
                    dest_rect,
                    Rect::from_min_max(pos2(0.0_f32, 0.0_f32), pos2(1.0_f32, 1.0_f32)),
                    Color32::WHITE,
                );
            } else {
                ui.painter().text(
                    viewport_rect.center(),
                    Align2::CENTER_CENTER,
                    "Loading full resolution image...",
                    egui::FontId::proportional(15.0_f32),
                    palette.text_muted,
                );
            }
        }
        MediaCategory::Video => {
            ui.painter().rect_filled(viewport_rect, CornerRadius::ZERO, Color32::BLACK);

            // 1. Poll decoded video frames from the active background pipeline
            if let Some(ref mut session) = app.video_session {
                let mut latest_frame = None;
                while let Ok(frame) = session.frame_rx.try_recv() {
                    latest_frame = Some(frame);
                }

                if let Some(frame) = latest_frame {
                    app.playback_position = frame.timestamp;
                    session.frame_size = [frame.width, frame.height];
                    let color_image = egui::ColorImage::from_rgba_unmultiplied(
                        [frame.width as usize, frame.height as usize],
                        &frame.rgba,
                    );
                    match session.current_frame_texture {
                        Some(ref mut handle) => {
                            handle.set(color_image, egui::TextureOptions::LINEAR);
                        }
                        None => {
                            let handle = ui.ctx().load_texture(
                                "active_video_frame",
                                color_image,
                                egui::TextureOptions::LINEAR,
                            );
                            session.current_frame_texture = Some(handle);
                        }
                    }
                }
            }

            // 2. Render dynamic video frame full-screen (aspect contain)
            let maybe_video_texture = app
                .video_session
                .as_ref()
                .and_then(|s| s.current_frame_texture.as_ref());

            if let Some(texture) = maybe_video_texture {
                let [tw, th] = texture.size();
                let aspect = tw as f32 / (th as f32).max(1.0);
                let video_rect = fit_aspect_contain(viewport_rect.shrink(8.0), aspect);
                ui.painter().image(
                    texture.id(),
                    video_rect,
                    Rect::from_min_max(pos2(0.0_f32, 0.0_f32), pos2(1.0_f32, 1.0_f32)),
                    Color32::WHITE,
                );
            } else {
                // If dynamic texture is not yet decoded, render cached poster thumbnail as instant preview
                let maybe_poster = app.texture_manager.get_or_load_thumbnail(
                    ui.ctx(),
                    &item,
                    512,
                    &app.thumbnail_cache,
                );
                if let Some(texture) = maybe_poster {
                    let [tw, th] = texture.size();
                    let aspect = tw as f32 / (th as f32).max(1.0);
                    let poster_rect = fit_aspect_contain(viewport_rect.shrink(8.0), aspect);
                    ui.painter().image(
                        texture.id(),
                        poster_rect,
                        Rect::from_min_max(pos2(0.0_f32, 0.0_f32), pos2(1.0_f32, 1.0_f32)),
                        Color32::WHITE,
                    );
                }
            }

            // 3. Floating overlay player controls at bottom center (matching Windows 11 Photos)
            let total_dur = app
                .video_session
                .as_ref()
                .map(|s| s.duration)
                .unwrap_or(Duration::from_secs(120));
            let total_secs = total_dur.as_secs_f32().max(1.0);

            let overlay_w = 560.0_f32.min(viewport_rect.width() - 32.0);
            let overlay_h = 52.0_f32;
            let overlay_pos = pos2(
                viewport_rect.center().x - overlay_w * 0.5,
                viewport_rect.max.y - overlay_h - 76.0,
            );
            let overlay_rect = Rect::from_min_size(overlay_pos, vec2(overlay_w, overlay_h));

            let overlay_bg = if palette.is_dark {
                Color32::from_black_alpha(205)
            } else {
                Color32::from_rgba_premultiplied(245, 245, 245, 220)
            };
            ui.painter().rect_filled(overlay_rect, CornerRadius::same(12), overlay_bg);
            ui.painter().rect_stroke(
                overlay_rect,
                CornerRadius::same(12),
                Stroke::new(1.0_f32, palette.border),
                egui::StrokeKind::Inside,
            );

            let inner_rect = overlay_rect.shrink(8.0);
            ui.allocate_new_ui(UiBuilder::new().max_rect(inner_rect), |ui| {
                ui.horizontal_centered(|ui| {
                    let play_label = if app.is_playing { "⏸ Pause" } else { "▶ Play" };
                    if ui.button(RichText::new(play_label).size(13.0_f32).strong()).clicked() {
                        app.toggle_play_pause();
                    }

                    let cur_secs = app.playback_position.as_secs_f32();
                    let cur_str = format!("{:02}:{:02}", (cur_secs as u64) / 60, (cur_secs as u64) % 60);
                    let tot_str = format!("{:02}:{:02}", (total_secs as u64) / 60, (total_secs as u64) % 60);

                    ui.label(RichText::new(cur_str).size(12.0_f32).color(palette.text_primary));

                    // Interactive scrubber slider
                    let mut seek_secs = cur_secs;
                    let slider_resp = ui.add(
                        egui::Slider::new(&mut seek_secs, 0.0_f32..=total_secs)
                            .show_value(false)
                    );
                    if slider_resp.changed() {
                        let new_pos = Duration::from_secs_f32(seek_secs);
                        app.playback_position = new_pos;
                        if let Some(ref mut session) = app.video_session {
                            let _ = session.pipeline.seek(new_pos);
                        }
                    }

                    ui.label(RichText::new(tot_str).size(12.0_f32).color(palette.text_muted));

                    if ui.button(RichText::new("↗ Windows Player").size(11.0_f32)).clicked() {
                        let _ = becomeimage_win::open_in_default_player(&path);
                    }

                    if let Some(ref session) = app.video_session {
                        let backend_tag = format!("⚡ {}", session.pipeline.active_backend());
                        ui.label(
                            RichText::new(backend_tag)
                                .size(11.0_f32)
                                .color(palette.accent),
                        );
                    }
                });
            });

            // 4. Request continuous repaint while video is actively playing
            if app.is_playing {
                ui.ctx().request_repaint();
            }
        }
        MediaCategory::Audio => {
            ui.painter().rect_filled(viewport_rect, CornerRadius::ZERO, palette.card_bg);

            // Center audio card
            let card_rect = Rect::from_center_size(viewport_rect.center(), vec2(320.0_f32, 320.0_f32));
            ui.painter().rect_filled(card_rect, CornerRadius::same(12), palette.card_hover);
            ui.painter().rect_stroke(
                card_rect,
                CornerRadius::same(12),
                Stroke::new(1.0_f32, palette.border),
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
                let cover_rect = Rect::from_center_size(card_rect.center() - vec2(0.0_f32, 30.0_f32), vec2(160.0_f32, 160.0_f32));
                ui.painter().image(
                    texture.id(),
                    cover_rect,
                    Rect::from_min_max(pos2(0.0_f32, 0.0_f32), pos2(1.0_f32, 1.0_f32)),
                    Color32::WHITE,
                );
            } else {
                ui.painter().text(
                    card_rect.center() - vec2(0.0_f32, 30.0_f32),
                    Align2::CENTER_CENTER,
                    "🎵",
                    egui::FontId::proportional(48.0_f32),
                    palette.accent,
                );
            }

            let title = path.file_name().and_then(|n| n.to_str()).unwrap_or("Audio Track");
            ui.painter().text(
                card_rect.center() + vec2(0.0_f32, 80.0_f32),
                Align2::CENTER_CENTER,
                title,
                egui::FontId::proportional(15.0_f32),
                palette.text_primary,
            );
            ui.painter().text(
                card_rect.center() + vec2(0.0_f32, 105.0_f32),
                Align2::CENTER_CENTER,
                "Car-Audio Navigation (>3s restart, <=3s previous)",
                egui::FontId::proportional(11.0_f32),
                palette.text_muted,
            );
        }
    }

    // 3. Floating Bottom Navigation & Transport Bar
    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
        ui.add_space(16.0_f32);
        let pill_size = vec2(460.0_f32, 48.0_f32);
        ui.allocate_ui_with_layout(pill_size, Layout::left_to_right(Align::Center), |ui| {
            // Draw rounded pill background
            let bg_rect = ui.available_rect_before_wrap();
            let pill_bg = if palette.is_dark {
                Color32::from_black_alpha(210)
            } else {
                Color32::from_rgba_premultiplied(240, 240, 240, 230)
            };
            ui.painter().rect_filled(bg_rect, CornerRadius::same(24), pill_bg);
            ui.painter().rect_stroke(
                bg_rect,
                CornerRadius::same(24),
                Stroke::new(1.0_f32, palette.border),
                egui::StrokeKind::Inside,
            );

            ui.add_space(16.0_f32);

            // Transport buttons with clean Fluent styling (transparent background, smooth hover highlight, rounded 6px)
            ui.scope(|ui| {
                let visuals = &mut ui.style_mut().visuals;
                visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
                visuals.widgets.inactive.bg_stroke = Stroke::NONE;
                visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

                visuals.widgets.hovered.weak_bg_fill = palette.card_hover;
                visuals.widgets.hovered.bg_fill = palette.card_hover;
                visuals.widgets.hovered.bg_stroke = Stroke::NONE;
                visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

                visuals.widgets.active.weak_bg_fill = palette.card_active;
                visuals.widgets.active.bg_fill = palette.card_active;
                visuals.widgets.active.bg_stroke = Stroke::NONE;
                visuals.widgets.active.corner_radius = CornerRadius::same(6);

                // Car-Audio Previous Button
                if ui
                    .button(RichText::new("⏮ Previous").strong().color(palette.text_primary))
                    .clicked()
                {
                    app.prev_media_car_audio();
                }

                ui.add_space(8.0_f32);
                let play_label = if app.is_playing { "⏸ Pause" } else { "▶ Play" };
                if ui
                    .button(RichText::new(play_label).strong().color(palette.text_primary))
                    .clicked()
                {
                    app.toggle_play_pause();
                }

                ui.add_space(8.0_f32);
                if ui
                    .button(RichText::new("⏭ Next").strong().color(palette.text_primary))
                    .clicked()
                {
                    app.next_media();
                }
            });

            ui.add_space(14.0_f32);

            // Dedicated volume slider with margin before speaker icon
            ui.spacing_mut().slider_width = 85.0_f32;
            ui.add(
                egui::Slider::new(&mut app.settings.volume, 0.0..=1.0)
                    .show_value(false),
            );

            ui.add_space(8.0_f32);
            ui.label(RichText::new("🔊").size(14.0_f32).color(palette.text_primary));
            ui.add_space(16.0_f32);
        });
    });
}
