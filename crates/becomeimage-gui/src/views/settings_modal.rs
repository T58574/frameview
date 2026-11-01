use crate::state::AppState;
use crate::theme::FluentPalette;
use becomeimage_core::config::Theme;
use becomeimage_win::registry::FileAssociationManager;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, Rect, RichText,
    Stroke, Vec2, Window,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Appearance,
    Performance,
    WindowsIntegration,
    Diagnostics,
}

pub struct SettingsModalView {
    pub current_tab: SettingsTab,
    pub status_message: Option<String>,
}

impl Default for SettingsModalView {
    fn default() -> Self {
        Self {
            current_tab: SettingsTab::Appearance,
            status_message: None,
        }
    }
}

impl SettingsModalView {
    pub fn render(&mut self, app: &mut AppState, ctx: &egui::Context) {
        if !app.show_settings_modal {
            return;
        }

        let mut is_open = app.show_settings_modal;
        let palette = FluentPalette::current(ctx);

        // Escape closes preferences modal
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            is_open = false;
        }

        Window::new("⚙ Preferences")
            .open(&mut is_open)
            .collapsible(false)
            .resizable(true)
            .default_size(Vec2::new(720.0_f32, 520.0_f32))
            .min_size(Vec2::new(680.0_f32, 480.0_f32))
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.screen_rect().center())
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Left navigation rail
                    ui.allocate_ui_with_layout(
                        Vec2::new(160.0_f32, ui.available_height()),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.add_space(6.0_f32);
                            ui.label(
                                RichText::new("SETTINGS")
                                    .size(11.0_f32)
                                    .strong()
                                    .color(palette.text_muted),
                            );
                            ui.add_space(8.0_f32);

                            if render_tab_button(
                                ui,
                                &palette,
                                self.current_tab == SettingsTab::Appearance,
                                "🎨",
                                "Appearance",
                            ) {
                                self.current_tab = SettingsTab::Appearance;
                            }
                            ui.add_space(4.0_f32);

                            if render_tab_button(
                                ui,
                                &palette,
                                self.current_tab == SettingsTab::Performance,
                                "⚡",
                                "Performance",
                            ) {
                                self.current_tab = SettingsTab::Performance;
                            }
                            ui.add_space(4.0_f32);

                            if render_tab_button(
                                ui,
                                &palette,
                                self.current_tab == SettingsTab::WindowsIntegration,
                                "🔗",
                                "Windows Shell",
                            ) {
                                self.current_tab = SettingsTab::WindowsIntegration;
                            }
                            ui.add_space(4.0_f32);

                            if render_tab_button(
                                ui,
                                &palette,
                                self.current_tab == SettingsTab::Diagnostics,
                                "🛠",
                                "Diagnostics",
                            ) {
                                self.current_tab = SettingsTab::Diagnostics;
                            }
                        },
                    );

                    ui.separator();

                    // Right content column
                    ui.allocate_ui_with_layout(
                        Vec2::new(ui.available_width(), ui.available_height()),
                        Layout::top_down(Align::Min),
                        |ui| {
                            // Bottom Action Bar pinned to bottom
                            ui.with_layout(Layout::bottom_up(Align::Max), |ui| {
                                ui.add_space(8.0_f32);
                                ui.horizontal(|ui| {
                                    let close_btn = egui::Button::new(
                                        RichText::new("Close")
                                            .size(13.0_f32)
                                            .strong()
                                            .color(palette.text_primary),
                                    )
                                    .fill(palette.card_hover)
                                    .stroke(Stroke::new(1.0_f32, palette.border))
                                    .corner_radius(CornerRadius::same(6))
                                    .min_size(Vec2::new(84.0_f32, 30.0_f32));

                                    if ui.add(close_btn).clicked() {
                                        app.show_settings_modal = false;
                                    }
                                });
                                ui.add_space(6.0_f32);
                                ui.separator();
                                ui.add_space(10.0_f32);

                                // Active tab content fills remaining space with breathing room
                                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                    match self.current_tab {
                                        SettingsTab::Appearance => {
                                            self.render_appearance_tab(app, ui, &palette);
                                        }
                                        SettingsTab::Performance => {
                                            self.render_performance_tab(app, ui, &palette);
                                        }
                                        SettingsTab::WindowsIntegration => {
                                            self.render_windows_tab(app, ui, &palette);
                                        }
                                        SettingsTab::Diagnostics => {
                                            self.render_diagnostics_tab(app, ui, &palette);
                                        }
                                    }
                                });
                            });
                        },
                    );
                });
            });

        app.show_settings_modal = is_open;
    }

    fn render_appearance_tab(
        &mut self,
        app: &mut AppState,
        ui: &mut egui::Ui,
        palette: &FluentPalette,
    ) {
        ui.heading(
            RichText::new("Appearance & Visuals")
                .size(18.0_f32)
                .strong()
                .color(palette.text_primary),
        );
        ui.label(
            RichText::new("Customize the theme and interface font scaling")
                .size(12.0_f32)
                .color(palette.text_muted),
        );
        ui.add_space(10.0_f32);

        // Card 1: Theme Engine
        render_fluent_card(ui, palette, |ui| {
            ui.label(RichText::new("Theme Mode").strong().color(palette.text_primary));
            ui.label(
                RichText::new("Select Dark (Fluent Mica), Light (Clean Surface), or follow Windows system theme.")
                    .size(12.0_f32)
                    .color(palette.text_muted),
            );
            ui.add_space(10.0_f32);

            // Single clean Fluent segmented control row
            ui.horizontal(|ui| {
                let themes = [
                    (Theme::Dark, "🌙 Dark"),
                    (Theme::Light, "☀ Light"),
                    (Theme::System, "💻 System"),
                ];

                for (theme_opt, label) in themes {
                    let is_selected = app.settings.theme == theme_opt;
                    let (stroke_color, text_color, fill_color) = if is_selected {
                        (palette.accent, palette.accent, palette.card_active)
                    } else {
                        (palette.border, palette.text_primary, palette.card_bg)
                    };

                    let btn_resp = ui.add(
                        egui::Button::new(
                            RichText::new(label)
                                .size(13.0_f32)
                                .strong()
                                .color(text_color),
                        )
                        .fill(fill_color)
                        .stroke(Stroke::new(if is_selected { 1.5_f32 } else { 1.0_f32 }, stroke_color))
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(104.0_f32, 32.0_f32)),
                    );

                    if btn_resp.clicked() && app.settings.theme != theme_opt {
                        app.settings.theme = theme_opt;
                        let _ = app.settings.save_to(&app.portable_paths.settings_file);
                    }
                }
            });
        });

        ui.add_space(12.0_f32);

        // Card 2: Typography & Integer Font Slider (12 to 24 px)
        render_fluent_card(ui, palette, |ui| {
            ui.label(RichText::new("Interface Typography").strong().color(palette.text_primary));
            ui.label(
                RichText::new("Configure application base font size (12 to 24 px). Live scaled.")
                    .size(12.0_f32)
                    .color(palette.text_muted),
            );
            ui.add_space(10.0_f32);

            let font_slider = ui.add(
                egui::Slider::new(&mut app.settings.font_size, 12.0_f32..=24.0_f32)
                    .step_by(1.0_f64)
                    .suffix(" px")
                    .text("Base Size"),
            );

            if font_slider.changed() {
                app.settings.font_size = app.settings.font_size.round().clamp(12.0_f32, 24.0_f32);
                let _ = app.settings.save_to(&app.portable_paths.settings_file);
            }

            ui.add_space(8.0_f32);

            // Live Typography Preview
            Frame::new()
                .fill(palette.card_hover)
                .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Aa Bb Gg 123 — Fluent Typography Preview")
                            .size(app.settings.font_size)
                            .color(palette.text_primary),
                    );
                });
        });
    }

    fn render_performance_tab(
        &mut self,
        app: &mut AppState,
        ui: &mut egui::Ui,
        palette: &FluentPalette,
    ) {
        ui.heading(
            RichText::new("Performance & Background Workers")
                .size(18.0_f32)
                .strong()
                .color(palette.text_primary),
        );
        ui.label(
            RichText::new("Configure multi-threaded decoding and system resource caching")
                .size(12.0_f32)
                .color(palette.text_muted),
        );
        ui.add_space(10.0_f32);

        render_fluent_card(ui, palette, |ui| {
            if render_fluent_checkbox_item(
                ui,
                palette,
                &mut app.settings.preload_adjacent,
                "Preload adjacent images in background",
                "Pre-decodes next and previous images asynchronously into RAM for instant switching.",
            ) {
                let _ = app.settings.save_to(&app.portable_paths.settings_file);
            }

            ui.add_space(14.0_f32);

            if render_fluent_checkbox_item(
                ui,
                palette,
                &mut app.settings.recursive_scan,
                "Recursive folder scanning",
                "Scans all child directories when opening a folder in the gallery.",
            ) {
                let _ = app.settings.save_to(&app.portable_paths.settings_file);
            }

            ui.add_space(14.0_f32);

            if render_fluent_checkbox_item(
                ui,
                palette,
                &mut app.settings.minimize_to_tray_on_close,
                "Minimize to system tray on window close",
                "Leaves BecomeImage running in the Windows taskbar notification area.",
            ) {
                let _ = app.settings.save_to(&app.portable_paths.settings_file);
            }
        });
    }

    fn render_windows_tab(
        &mut self,
        _app: &mut AppState,
        ui: &mut egui::Ui,
        palette: &FluentPalette,
    ) {
        ui.heading(
            RichText::new("Windows Shell Integration")
                .size(18.0_f32)
                .strong()
                .color(palette.text_primary),
        );
        ui.label(
            RichText::new("Configure file associations and shell integration under Current User (HKCU)")
                .size(12.0_f32)
                .color(palette.text_muted),
        );
        ui.add_space(10.0_f32);

        render_fluent_card(ui, palette, |ui| {
            ui.label(
                RichText::new("File Type Associations (HKCU)")
                    .strong()
                    .color(palette.text_primary),
            );
            ui.label(
                RichText::new("Registers image/media extensions without requiring administrator privileges.")
                    .size(12.0_f32)
                    .color(palette.text_muted),
            );
            ui.add_space(14.0_f32);

            ui.horizontal(|ui| {
                let primary_fg = if palette.is_dark {
                    Color32::BLACK
                } else {
                    Color32::WHITE
                };

                let primary_btn = egui::Button::new(
                    RichText::new("Register as Recommended Viewer (HKCU)")
                        .strong()
                        .color(primary_fg),
                )
                .fill(palette.accent)
                .corner_radius(CornerRadius::same(6))
                .min_size(Vec2::new(0.0_f32, 32.0_f32));

                if ui.add(primary_btn).clicked() {
                    let manager = FileAssociationManager::new(
                        becomeimage_core::PortablePaths::discover_executable_dir().join("becomeimage.exe"),
                    );
                    let res = manager.generate_reg_add_commands();
                    self.status_message = Some(match res {
                        Ok(cmds) => format!("Generated {} HKCU registration commands successfully!", cmds.len()),
                        Err(e) => format!("Registration status: {e}"),
                    });
                }

                ui.add_space(8.0_f32);

                let secondary_btn = egui::Button::new(
                    RichText::new("Clean Unregister All HKCU Entries")
                        .color(palette.text_primary),
                )
                .fill(palette.card_hover)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(CornerRadius::same(6))
                .min_size(Vec2::new(0.0_f32, 32.0_f32));

                if ui.add(secondary_btn).clicked() {
                    let manager = FileAssociationManager::new(
                        becomeimage_core::PortablePaths::discover_executable_dir().join("becomeimage.exe"),
                    );
                    let res = manager.generate_unregister_commands();
                    self.status_message = Some(match res {
                        Ok(cmds) => format!("Generated {} clean unregister commands successfully!", cmds.len()),
                        Err(e) => format!("Unregister status: {e}"),
                    });
                }
            });

            if let Some(ref msg) = self.status_message {
                ui.add_space(12.0_f32);
                Frame::new()
                    .fill(palette.card_hover)
                    .stroke(Stroke::new(1.0_f32, palette.accent))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.label(RichText::new(msg).color(palette.accent));
                    });
            }
        });
    }

    fn render_diagnostics_tab(
        &mut self,
        app: &mut AppState,
        ui: &mut egui::Ui,
        palette: &FluentPalette,
    ) {
        ui.heading(
            RichText::new("Diagnostics & Crash Reports")
                .size(18.0_f32)
                .strong()
                .color(palette.text_primary),
        );
        ui.label(
            RichText::new("Application storage paths and system environment state")
                .size(12.0_f32)
                .color(palette.text_muted),
        );
        ui.add_space(10.0_f32);

        render_fluent_card(ui, palette, |ui| {
            ui.label(
                RichText::new("Portable Storage Paths")
                    .strong()
                    .color(palette.text_primary),
            );
            ui.add_space(6.0_f32);

            ui.monospace(format!("Settings:      {}", app.portable_paths.settings_file.display()));
            ui.monospace(format!("Thumbnail DB:  {}", app.portable_paths.thumbnail_db_file.display()));
            ui.monospace(format!("Crash Reports: {}", app.portable_paths.crash_reports_dir.display()));

            ui.add_space(12.0_f32);

            let copy_btn = egui::Button::new(
                RichText::new("📋 Copy Diagnostics to Clipboard")
                    .strong()
                    .color(palette.text_primary),
            )
            .fill(palette.card_hover)
            .stroke(Stroke::new(1.0_f32, palette.border))
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0_f32, 32.0_f32));

            if ui.add(copy_btn).clicked() {
                let diag = format!(
                    "BecomeImage Diagnostics\nItems loaded: {}\nTheme: {:?}\nBase Font Size: {} px\nVolume: {}\nPortable base: {}",
                    app.media_items.len(),
                    app.settings.theme,
                    app.settings.font_size,
                    app.settings.volume,
                    app.portable_paths.base_dir.display()
                );
                ui.ctx().copy_text(diag);
                self.status_message = Some("Copied diagnostics to clipboard!".into());
            }

            if let Some(ref msg) = self.status_message {
                ui.add_space(8.0_f32);
                ui.label(RichText::new(msg).color(palette.accent));
            }
        });
    }
}

fn render_fluent_checkbox_item(
    ui: &mut egui::Ui,
    palette: &FluentPalette,
    value: &mut bool,
    title: &str,
    description: &str,
) -> bool {
    let cb = ui.checkbox(
        value,
        RichText::new(title).strong().color(palette.text_primary),
    );
    ui.horizontal(|ui| {
        ui.add_space(24.0_f32);
        ui.label(
            RichText::new(description)
                .size(12.0_f32)
                .color(palette.text_muted),
        );
    });
    cb.changed()
}

fn render_tab_button(
    ui: &mut egui::Ui,
    palette: &FluentPalette,
    selected: bool,
    icon: &str,
    title: &str,
) -> bool {
    let desired_size = Vec2::new(ui.available_width(), 36.0_f32);
    let (rect, response) = ui.allocate_exact_size(desired_size, egui::Sense::click());

    let bg_color = if selected {
        palette.card_active
    } else if response.hovered() {
        palette.card_hover
    } else {
        Color32::TRANSPARENT
    };

    if bg_color != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(6), bg_color);
    }

    if selected {
        let bar_rect = Rect::from_min_size(
            pos2(rect.min.x + 2.0_f32, rect.min.y + 8.0_f32),
            vec2(3.0_f32, 20.0_f32),
        );
        ui.painter().rect_filled(bar_rect, CornerRadius::same(2), palette.accent);
    }

    let text_color = if selected || response.hovered() {
        palette.text_primary
    } else {
        palette.text_muted
    };

    let text_pos = pos2(rect.min.x + 14.0_f32, rect.center().y);
    ui.painter().text(
        text_pos,
        Align2::LEFT_CENTER,
        format!("{icon}  {title}"),
        egui::FontId::proportional(13.0_f32),
        text_color,
    );

    response.clicked()
}

fn render_fluent_card<R>(
    ui: &mut egui::Ui,
    palette: &FluentPalette,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    Frame::new()
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12))
        .show(ui, add_contents)
        .inner
}
