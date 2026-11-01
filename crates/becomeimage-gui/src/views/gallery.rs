use crate::state::AppState;
use crate::theme::{
    FLUENT_ACCENT_BLUE, FLUENT_BORDER_DARK, FLUENT_CARD_DARK, FLUENT_CARD_HOVER, FLUENT_TEXT_MUTED,
    FLUENT_TEXT_PRIMARY,
};
use eframe::egui::{self, Align, CornerRadius, Layout, RichText, ScrollArea, Sense, Stroke, Vec2};

pub fn render_gallery_view(app: &mut AppState, ui: &mut egui::Ui) {
    // 1. Top Toolbar (Search, Filter, Sort, Settings)
    render_top_toolbar(app, ui);
    ui.separator();

    // 2. Main content: Left sidebar + Center grid + Right timeline scrubber
    ui.horizontal(|ui| {
        render_sidebar(app, ui);
        ui.separator();

        render_main_grid_and_scrubber(app, ui);
    });
}

fn render_top_toolbar(app: &mut AppState, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(RichText::new("📷 Gallery").size(18.0).strong().color(FLUENT_TEXT_PRIMARY));

        ui.add_space(24.0);

        // Search Bar matching screenshot ("Search in Gallery")
        ui.label("🔍");
        let search_response = ui.add(
            egui::TextEdit::singleline(&mut app.search_query)
                .hint_text("Search in Gallery...")
                .desired_width(260.0),
        );
        if search_response.changed() {
            app.apply_filter_and_grouping();
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // Settings Button
            if ui.button("⚙ Settings").clicked() {
                app.show_settings_modal = true;
            }

            // Grid size slider
            ui.add(egui::Slider::new(&mut app.grid_item_size, 100.0..=300.0).text("Size"));

            ui.separator();

            // Open Directory input and button
            let folder_res = ui.add(
                egui::TextEdit::singleline(&mut app.folder_input)
                    .hint_text("Enter folder path...")
                    .desired_width(180.0),
            );
            if (folder_res.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                || ui.button("📂 Open").clicked()
            {
                let path = std::path::PathBuf::from(app.folder_input.trim());
                if path.is_dir() {
                    app.open_directory(&path);
                }
            }

            ui.label(
                RichText::new(format!("{} items", app.media_items.len()))
                    .size(13.0)
                    .color(FLUENT_TEXT_MUTED),
            );
        });
    });
}

fn render_sidebar(app: &mut AppState, ui: &mut egui::Ui) {
    ui.allocate_ui_with_layout(
        Vec2::new(180.0, ui.available_height()),
        Layout::top_down(Align::Min),
        |ui| {
            ui.add_space(10.0);

            // Gallery section
            let gallery_btn = ui.selectable_label(true, "🖼  Gallery");
            if gallery_btn.clicked() {
                app.close_single_view();
            }

            // Favorites section
            let _ = ui.selectable_label(false, "♥  Favorites");

            ui.add_space(15.0);
            ui.label(RichText::new("FOLDERS").size(11.0).color(FLUENT_TEXT_MUTED));

            if let Some(ref dir) = app.current_directory {
                let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("Current Folder");
                ui.label(RichText::new(format!("📁 {name}")).size(13.0).color(FLUENT_ACCENT_BLUE));
            } else {
                ui.label(RichText::new("No folder opened").size(12.0).color(FLUENT_TEXT_MUTED));
            }

            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                ui.add_space(10.0);
                if ui.button("⚙ Preferences").clicked() {
                    app.show_settings_modal = true;
                }
            });
        },
    );
}

fn render_main_grid_and_scrubber(app: &mut AppState, ui: &mut egui::Ui) {
    let available_width = ui.available_width() - 40.0; // Reserve 40px for timeline rail
    let item_size = app.grid_item_size;
    let columns = ((available_width / (item_size + 12.0)).floor() as usize).max(1);

    ui.horizontal(|ui| {
        // Grid Scroll Area
        let mut clicked_index = None;
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_width(available_width)
            .show(ui, |ui| {
                if app.date_groups.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(60.0);
                        ui.label(RichText::new("No media files found.").size(16.0).color(FLUENT_TEXT_MUTED));
                        ui.add_space(10.0);
                        ui.label("Enter a directory path above to browse photos, audio, or videos.");
                    });
                    return;
                }

                for group in &app.date_groups {
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(&group.date_label)
                            .size(15.0)
                            .strong()
                            .color(FLUENT_TEXT_PRIMARY),
                    );
                    ui.add_space(6.0);

                    // Grid of items in this group
                    egui::Grid::new(format!("grid_{}", group.date_label))
                        .spacing(Vec2::new(8.0, 8.0))
                        .show(ui, |ui| {
                            for (row_count, &idx) in group.items.iter().enumerate() {
                                let item = &app.media_items[idx];
                                let (rect, response) =
                                    ui.allocate_exact_size(Vec2::splat(item_size), Sense::click());

                                let bg_color = if response.hovered() {
                                    FLUENT_CARD_HOVER
                                } else {
                                    FLUENT_CARD_DARK
                                };

                                ui.painter().rect_filled(rect, CornerRadius::same(6), bg_color);
                                ui.painter().rect_stroke(
                                    rect,
                                    CornerRadius::same(6),
                                    Stroke::new(1.0_f32, FLUENT_BORDER_DARK),
                                    egui::StrokeKind::Inside,
                                );

                                // Placeholder label with filename
                                let filename = item
                                    .path
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("file");
                                ui.painter().text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    filename,
                                    egui::FontId::proportional(12.0),
                                    FLUENT_TEXT_PRIMARY,
                                );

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

        // Vertical Timeline Scrubber Rail (Right Side)
        ui.allocate_ui_with_layout(
            Vec2::new(35.0, ui.available_height()),
            Layout::top_down(Align::Center),
            |ui| {
                ui.add_space(10.0);
                let mut years: Vec<u32> = app.date_groups.iter().map(|g| g.year).collect();
                years.dedup();
                for year in years {
                    if ui
                        .selectable_label(false, RichText::new(year.to_string()).size(11.0))
                        .clicked()
                    {
                        // Year jump clicked
                    }
                    ui.add_space(4.0);
                }
            },
        );
    });
}
