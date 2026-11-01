use crate::state::{AppState, SortOrder};
use crate::theme::{
    FLUENT_ACCENT_BLUE, FLUENT_BORDER_DARK, FLUENT_CARD_DARK, FLUENT_CARD_HOVER, FLUENT_TEXT_MUTED,
    FLUENT_TEXT_PRIMARY,
};
use becomeimage_codecs::MediaCategory;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, Layout, Rect, RichText, ScrollArea,
    Sense, Stroke, Vec2,
};

/// Fits an aspect-ratio rectangle inside target bounds (letterbox/contain).
fn fit_aspect_contain(target: Rect, aspect: f32) -> Rect {
    let target_aspect = target.width() / target.height().max(1.0);
    if aspect > target_aspect {
        // Image is wider than container: constrain by width
        let h = target.width() / aspect.max(0.01);
        let y = target.min.y + (target.height() - h) * 0.5;
        Rect::from_min_size(pos2(target.min.x, y), vec2(target.width(), h))
    } else {
        // Image is taller than container: constrain by height
        let w = target.height() * aspect;
        let x = target.min.x + (target.width() - w) * 0.5;
        Rect::from_min_size(pos2(x, target.min.y), vec2(w, target.height()))
    }
}

pub fn render_gallery_view(app: &mut AppState, ui: &mut egui::Ui) {
    // 1. Gallery Content Header (Big headline, counts, and action buttons)
    render_gallery_header(app, ui);
    ui.add_space(8.0);
    ui.separator();

    // 2. Main content area: Grid + Right Timeline Scrubber Rail
    render_main_grid_and_scrubber(app, ui);
}

fn render_gallery_header(app: &mut AppState, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        // Headline & Counts matching Windows 11 Photos
        ui.vertical(|ui| {
            ui.heading(
                RichText::new("Gallery")
                    .size(26.0)
                    .strong()
                    .color(FLUENT_TEXT_PRIMARY),
            );
            let p_count = app.photos_count();
            let v_count = app.videos_count();
            ui.label(
                RichText::new(format!("{p_count} photos, {v_count} videos"))
                    .size(13.0)
                    .color(FLUENT_TEXT_MUTED),
            );
        });

        // Action Toolbar on the right side
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // Native Open Folder Button via rfd
            if ui.button(RichText::new("📁 Open Folder").strong()).clicked()
                && let Some(folder) = rfd::FileDialog::new().pick_folder()
            {
                app.open_directory(&folder);
            }

            ui.separator();

            // Grid size adjustment
            ui.add(
                egui::Slider::new(&mut app.grid_item_size, 100.0..=320.0)
                    .show_value(false)
                    .text("⊞ Size"),
            );

            // Sort toggle button
            let sort_label = match app.sort_order {
                SortOrder::DateDescending => "↕ Newest",
                SortOrder::DateAscending => "↕ Oldest",
                SortOrder::NameAscending => "↕ Name (A-Z)",
                SortOrder::NameDescending => "↕ Name (Z-A)",
            };
            if ui.button(sort_label).clicked() {
                app.sort_order = match app.sort_order {
                    SortOrder::DateDescending => SortOrder::DateAscending,
                    SortOrder::DateAscending => SortOrder::NameAscending,
                    SortOrder::NameAscending => SortOrder::NameDescending,
                    SortOrder::NameDescending => SortOrder::DateDescending,
                };
                app.apply_filter_and_grouping();
            }
        });
    });
}

fn render_main_grid_and_scrubber(app: &mut AppState, ui: &mut egui::Ui) {
    let available_width = (ui.available_width() - 45.0).max(100.0); // Reserve space for timeline rail
    let item_size = app.grid_item_size;
    let columns = ((available_width / (item_size + 10.0)).floor() as usize).max(1);

    ui.horizontal(|ui| {
        let mut clicked_index = None;

        // Grid Scroll Area
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_width(available_width)
            .show(ui, |ui| {
                if app.date_groups.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(80.0);
                        ui.label(
                            RichText::new("No media files found")
                                .size(18.0)
                                .color(FLUENT_TEXT_MUTED),
                        );
                        ui.add_space(12.0);
                        if ui.button(RichText::new("📁 Choose a folder to browse").size(15.0)).clicked()
                            && let Some(folder) = rfd::FileDialog::new().pick_folder()
                        {
                            app.open_directory(&folder);
                        }
                    });
                    return;
                }

                let target_size = item_size as u32;

                for group in &app.date_groups {
                    ui.add_space(14.0);
                    // Date group heading (e.g. "November 1, 2026")
                    ui.label(
                        RichText::new(&group.date_label)
                            .size(16.0)
                            .strong()
                            .color(FLUENT_TEXT_PRIMARY),
                    );
                    ui.add_space(6.0);

                    // Grid of thumbnails
                    egui::Grid::new(format!("grid_{}", group.date_label))
                        .spacing(Vec2::new(8.0, 8.0))
                        .show(ui, |ui| {
                            for (row_count, &idx) in group.items.iter().enumerate() {
                                let item = &app.media_items[idx];
                                let (rect, response) =
                                    ui.allocate_exact_size(Vec2::splat(item_size), Sense::click());

                                let is_hovered = response.hovered();
                                let bg_color = if is_hovered {
                                    FLUENT_CARD_HOVER
                                } else {
                                    FLUENT_CARD_DARK
                                };

                                // Card background and border
                                ui.painter().rect_filled(rect, CornerRadius::same(6), bg_color);
                                let border_color = if is_hovered {
                                    FLUENT_ACCENT_BLUE
                                } else {
                                    FLUENT_BORDER_DARK
                                };
                                ui.painter().rect_stroke(
                                    rect,
                                    CornerRadius::same(6),
                                    Stroke::new(1.0_f32, border_color),
                                    egui::StrokeKind::Inside,
                                );

                                // Fetch / upload real GPU thumbnail texture
                                let maybe_texture = app.texture_manager.get_or_load_thumbnail(
                                    ui.ctx(),
                                    item,
                                    target_size,
                                    &app.thumbnail_cache,
                                );

                                if let Some(texture) = maybe_texture {
                                    let [tw, th] = texture.size();
                                    let aspect = tw as f32 / (th as f32).max(1.0);
                                    let img_rect = fit_aspect_contain(rect.shrink(3.0), aspect);

                                    ui.painter().image(
                                        texture.id(),
                                        img_rect,
                                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                } else {
                                    // Placeholder while decoding
                                    let filename = item
                                        .path
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("file");
                                    ui.painter().text(
                                        rect.center(),
                                        Align2::CENTER_CENTER,
                                        filename,
                                        egui::FontId::proportional(11.0),
                                        FLUENT_TEXT_MUTED,
                                    );
                                }

                                // Category badges (Video / Audio indicators)
                                match item.category {
                                    MediaCategory::Video => {
                                        let badge_rect = Rect::from_min_size(
                                            pos2(rect.max.x - 42.0, rect.max.y - 20.0),
                                            vec2(38.0, 16.0),
                                        );
                                        ui.painter().rect_filled(
                                            badge_rect,
                                            CornerRadius::same(3),
                                            Color32::from_black_alpha(180),
                                        );
                                        ui.painter().text(
                                            badge_rect.center(),
                                            Align2::CENTER_CENTER,
                                            "▶ Video",
                                            egui::FontId::proportional(9.0),
                                            Color32::WHITE,
                                        );
                                    }
                                    MediaCategory::Audio => {
                                        let badge_rect = Rect::from_min_size(
                                            pos2(rect.max.x - 42.0, rect.max.y - 20.0),
                                            vec2(38.0, 16.0),
                                        );
                                        ui.painter().rect_filled(
                                            badge_rect,
                                            CornerRadius::same(3),
                                            Color32::from_black_alpha(180),
                                        );
                                        ui.painter().text(
                                            badge_rect.center(),
                                            Align2::CENTER_CENTER,
                                            "🎵 Audio",
                                            egui::FontId::proportional(9.0),
                                            FLUENT_ACCENT_BLUE,
                                        );
                                    }
                                    MediaCategory::Image => {}
                                }

                                if response.clicked() {
                                    clicked_index = Some(idx);
                                }

                                if (row_count + 1) % columns == 0 {
                                    ui.end_row();
                                }
                            }
                        });
                }
            });

        if let Some(idx) = clicked_index {
            app.open_single_view(idx);
        }

        // 3. Vertical Timeline Scrubber Rail (Right side, matching screenshot)
        ui.allocate_ui_with_layout(
            Vec2::new(40.0, ui.available_height()),
            Layout::top_down(Align::Center),
            |ui| {
                ui.add_space(16.0);
                let mut years: Vec<u32> = app.date_groups.iter().map(|g| g.year).collect();
                years.dedup();
                for year in years {
                    if ui
                        .selectable_label(false, RichText::new(year.to_string()).size(11.0).color(FLUENT_TEXT_MUTED))
                        .clicked()
                    {
                        // Scroll to year target
                    }
                    ui.add_space(8.0);
                }
            },
        );
    });
}
