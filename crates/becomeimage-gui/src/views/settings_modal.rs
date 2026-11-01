use crate::state::AppState;
use crate::theme::{FLUENT_ACCENT_BLUE, FLUENT_TEXT_MUTED};
use becomeimage_core::config::Theme;
use becomeimage_win::registry::FileAssociationManager;
use eframe::egui::{self, Align, Layout, RichText, Vec2, Window};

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

        Window::new("⚙ Preferences")
            .open(&mut is_open)
            .collapsible(false)
            .resizable(false)
            .fixed_size(Vec2::new(560.0, 420.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Left navigation column
                    ui.allocate_ui_with_layout(
                        Vec2::new(150.0, ui.available_height()),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.add_space(4.0);
                            if ui
                                .selectable_label(self.current_tab == SettingsTab::Appearance, "🎨 Appearance")
                                .clicked()
                            {
                                self.current_tab = SettingsTab::Appearance;
                            }
                            if ui
                                .selectable_label(self.current_tab == SettingsTab::Performance, "⚡ Performance")
                                .clicked()
                            {
                                self.current_tab = SettingsTab::Performance;
                            }
                            if ui
                                .selectable_label(
                                    self.current_tab == SettingsTab::WindowsIntegration,
                                    "🔗 Windows Shell",
                                )
                                .clicked()
                            {
                                self.current_tab = SettingsTab::WindowsIntegration;
                            }
                            if ui
                                .selectable_label(self.current_tab == SettingsTab::Diagnostics, "🛠 Diagnostics")
                                .clicked()
                            {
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
                            match self.current_tab {
                                SettingsTab::Appearance => {
                                    ui.label(RichText::new("Theme & Font Settings").strong());
                                    ui.add_space(8.0);

                                    ui.horizontal(|ui| {
                                        ui.label("Theme:");
                                        if ui.radio_value(&mut app.settings.theme, Theme::Dark, "Dark (Classic)").clicked() {
                                            let _ = app.settings.save_to(&app.portable_paths.settings_file);
                                        }
                                        if ui.radio_value(&mut app.settings.theme, Theme::Light, "Light").clicked() {
                                            let _ = app.settings.save_to(&app.portable_paths.settings_file);
                                        }
                                        if ui.radio_value(&mut app.settings.theme, Theme::System, "System").clicked() {
                                            let _ = app.settings.save_to(&app.portable_paths.settings_file);
                                        }
                                    });

                                    ui.add_space(12.0);
                                    let font_slider = ui.add(
                                        egui::Slider::new(&mut app.settings.font_size, 12.0..=32.0)
                                            .text("Font Size (px)"),
                                    );
                                    if font_slider.changed() {
                                        let _ = app.settings.save_to(&app.portable_paths.settings_file);
                                    }
                                }
                                SettingsTab::Performance => {
                                    ui.label(RichText::new("Performance & Preloading").strong());
                                    ui.add_space(8.0);

                                    let preload_checkbox = ui.checkbox(
                                        &mut app.settings.preload_adjacent,
                                        "Preload adjacent images in background",
                                    );
                                    if preload_checkbox.changed() {
                                        let _ = app.settings.save_to(&app.portable_paths.settings_file);
                                    }

                                    let recursive_checkbox = ui.checkbox(
                                        &mut app.settings.recursive_scan,
                                        "Recursive directory scanning (include subfolders)",
                                    );
                                    if recursive_checkbox.changed() {
                                        let _ = app.settings.save_to(&app.portable_paths.settings_file);
                                    }

                                    let tray_checkbox = ui.checkbox(
                                        &mut app.settings.minimize_to_tray_on_close,
                                        "Minimize to system tray on window close",
                                    );
                                    if tray_checkbox.changed() {
                                        let _ = app.settings.save_to(&app.portable_paths.settings_file);
                                    }
                                }
                                SettingsTab::WindowsIntegration => {
                                    ui.label(RichText::new("Windows 'Open With' & File Associations").strong());
                                    ui.label(
                                        RichText::new("Registers under HKCU without requiring administrative privileges.")
                                            .size(12.0)
                                            .color(FLUENT_TEXT_MUTED),
                                    );
                                    ui.add_space(10.0);

                                    if ui.button("Register as Recommended Viewer (HKCU)").clicked() {
                                        let manager = FileAssociationManager::new(
                                            becomeimage_core::PortablePaths::discover_executable_dir().join("becomeimage.exe"),
                                        );
                                        let res = manager.generate_reg_add_commands();
                                        self.status_message = Some(match res {
                                            Ok(cmds) => format!("Generated {} HKCU registration commands!", cmds.len()),
                                            Err(e) => format!("Registration status: {e}"),
                                        });
                                    }

                                    ui.add_space(6.0);

                                    if ui.button("Clean Unregister All HKCU Entries").clicked() {
                                        let manager = FileAssociationManager::new(
                                            becomeimage_core::PortablePaths::discover_executable_dir().join("becomeimage.exe"),
                                        );
                                        let res = manager.generate_unregister_commands();
                                        self.status_message = Some(match res {
                                            Ok(cmds) => format!("Generated {} clean unregister commands!", cmds.len()),
                                            Err(e) => format!("Unregister status: {e}"),
                                        });
                                    }

                                    if let Some(ref msg) = self.status_message {
                                        ui.add_space(8.0);
                                        ui.label(RichText::new(msg).color(FLUENT_ACCENT_BLUE));
                                    }
                                }
                                SettingsTab::Diagnostics => {
                                    ui.label(RichText::new("Crash Reporting & Diagnostics").strong());
                                    ui.add_space(8.0);

                                    ui.label(format!(
                                        "Settings file: {}",
                                        app.portable_paths.settings_file.display()
                                    ));
                                    ui.label(format!(
                                        "Thumbnail DB: {}",
                                        app.portable_paths.thumbnail_db_file.display()
                                    ));
                                    ui.label(format!(
                                        "Crash reports dir: {}",
                                        app.portable_paths.crash_reports_dir.display()
                                    ));

                                    ui.add_space(10.0);
                                    if ui.button("📋 Copy Diagnostics to Clipboard").clicked() {
                                        let diag = format!(
                                            "BecomeImage Diagnostics\nItems loaded: {}\nTheme: {:?}\nVolume: {}\nPortable dir: {}",
                                            app.media_items.len(),
                                            app.settings.theme,
                                            app.settings.volume,
                                            app.portable_paths.base_dir.display()
                                        );
                                        ui.ctx().copy_text(diag);
                                        self.status_message = Some("Copied diagnostics to clipboard!".into());
                                    }
                                }
                            }

                            ui.with_layout(Layout::bottom_up(Align::Max), |ui| {
                                if ui.button("Close").clicked() {
                                    app.show_settings_modal = false;
                                }
                            });
                        },
                    );
                });
            });

        app.show_settings_modal = is_open;
    }
}
