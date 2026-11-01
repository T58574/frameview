use crate::state::{AppState, ViewMode};
use crate::theme::{apply_theme, FluentPalette};
use crate::views::gallery::{render_gallery_view, render_timeline_rail};
use crate::views::settings_modal::SettingsModalView;
use crate::views::viewer::render_single_viewer;
use becomeimage_core::PortablePaths;
use eframe::egui::{self, Align, Layout, RichText, Vec2};
use std::path::PathBuf;

pub struct BecomeImageApp {
    pub state: AppState,
    pub settings_view: SettingsModalView,
}

impl BecomeImageApp {
    pub fn new(paths: PortablePaths) -> Self {
        Self {
            state: AppState::new(paths),
            settings_view: SettingsModalView::default(),
        }
    }
}

impl eframe::App for BecomeImageApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Detect window close request from OS and exit cleanly
        if ctx.input(|i| i.viewport().close_requested()) {
            std::process::exit(0);
        }

        // Apply theme engine (Dark, Light, System) and font size live
        apply_theme(ctx, self.state.settings.theme, self.state.settings.font_size);
        let palette = FluentPalette::current(ctx);

        // 1. Top Windows 11 Title / Search Bar
        egui::TopBottomPanel::top("fluent_title_bar")
            .exact_height(46.0_f32)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add_space(8.0_f32);

                    // Hamburger sidebar toggle
                    if ui.button(RichText::new("≡").size(18.0_f32).strong()).clicked() {
                        self.state.sidebar_open = !self.state.sidebar_open;
                    }

                    ui.add_space(8.0_f32);
                    ui.label(RichText::new("📷 Gallery").size(16.0_f32).strong().color(palette.text_primary));

                    // Centered Search Box matching Windows 11 Photos
                    let available_center_width = ui.available_width() - 140.0_f32;
                    ui.add_space((available_center_width * 0.25_f32).max(10.0_f32));

                    ui.label("🔍");
                    let search_resp = ui.add(
                        egui::TextEdit::singleline(&mut self.state.search_query)
                            .hint_text("Search in Gallery...")
                            .desired_width(280.0_f32),
                    );
                    if search_resp.changed() {
                        self.state.apply_filter_and_grouping();
                    }

                    // Right side controls
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_space(8.0_f32);
                        if ui.button(RichText::new("⚙ Settings").size(13.0_f32)).clicked() {
                            self.state.show_settings_modal = true;
                        }

                        ui.label(
                            RichText::new(format!("{} items", self.state.media_items.len()))
                                .size(12.0_f32)
                                .color(palette.text_muted),
                        );
                    });
                });
            });

        // 2. Keyboard navigation and shortcut handling
        if !ctx.wants_keyboard_input() {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                if self.state.show_settings_modal {
                    self.state.show_settings_modal = false;
                } else if matches!(self.state.view_mode, ViewMode::SingleViewer(_)) {
                    self.state.close_single_view();
                }
            }

            if matches!(self.state.view_mode, ViewMode::SingleViewer(_)) {
                if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight)) {
                    self.state.next_media();
                }
                if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft)) {
                    self.state.prev_media_car_audio();
                }
                if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space)) {
                    self.state.toggle_play_pause();
                }
            }
        }

        // 3. View Mode handling
        match self.state.view_mode {
            ViewMode::Gallery => {
                // Left Fluent Sidebar Panel (when opened)
                if self.state.sidebar_open {
                    egui::SidePanel::left("fluent_sidebar")
                        .exact_width(220.0_f32)
                        .resizable(false)
                        .show(ctx, |ui| {
                            render_sidebar(&mut self.state, ui);
                        });
                }

                // Right Timeline Rail (when items present)
                if !self.state.date_groups.is_empty() {
                    egui::SidePanel::right("fluent_timeline_rail")
                        .exact_width(45.0_f32)
                        .resizable(false)
                        .show(ctx, |ui| {
                            render_timeline_rail(&mut self.state, ui);
                        });
                }

                // Central Gallery Grid (fills remaining space unobstructed!)
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_gallery_view(&mut self.state, ui);
                });
            }
            ViewMode::SingleViewer(_) => {
                // Fullscreen Single Media Viewer
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_single_viewer(&mut self.state, ui);
                });
            }
        }

        // Settings modal dialog
        self.settings_view.render(&mut self.state, ctx);
    }
}

fn render_sidebar(state: &mut AppState, ui: &mut egui::Ui) {
    let palette = FluentPalette::current(ui.ctx());

    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), ui.available_height()),
        Layout::top_down(Align::Min),
        |ui| {
            ui.add_space(10.0_f32);

            // Gallery navigation item (Active)
            let is_gallery = matches!(state.view_mode, ViewMode::Gallery);
            if ui.selectable_label(is_gallery, RichText::new("🖼  Gallery").size(14.0_f32)).clicked() {
                state.close_single_view();
            }

            // Favorites navigation item
            let _ = ui.selectable_label(false, RichText::new("♥  Favorites").size(14.0_f32));

            ui.add_space(16.0_f32);
            ui.separator();
            ui.add_space(8.0_f32);

            ui.label(RichText::new("FOLDERS").size(11.0_f32).strong().color(palette.text_muted));
            ui.add_space(6.0_f32);

            // Currently opened folder
            if let Some(ref dir) = state.current_directory {
                let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("Current Folder");
                ui.label(RichText::new(format!("📁 {name}")).size(13.0_f32).strong().color(palette.accent));
            } else {
                ui.label(RichText::new("No folder opened").size(12.0_f32).color(palette.text_muted));
            }

            ui.add_space(12.0_f32);

            // Recent Folders list
            let mut folder_to_open = None;
            if !state.settings.recent_directories.is_empty() {
                ui.label(RichText::new("Recent:").size(11.0_f32).color(palette.text_muted));
                for path_str in &state.settings.recent_directories {
                    let path = PathBuf::from(path_str);
                    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or(path_str);
                    if ui.button(format!("📂 {name}")).on_hover_text(path_str).clicked() {
                        folder_to_open = Some(path);
                    }
                }
            }

            if let Some(folder) = folder_to_open
                && folder.is_dir()
            {
                state.open_directory(&folder);
            }

            // Pinned bottom Preferences button (properly positioned with space)
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                ui.add_space(12.0_f32);
                if ui.button(RichText::new("⚙ Preferences").size(13.0_f32)).clicked() {
                    state.show_settings_modal = true;
                }
                ui.separator();
            });
        },
    );
}
