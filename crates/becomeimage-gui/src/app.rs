use crate::state::{AppState, ViewMode};
use crate::theme::apply_fluent_dark_theme;
use crate::views::gallery::render_gallery_view;
use crate::views::settings_modal::SettingsModalView;
use crate::views::viewer::render_single_viewer;
use becomeimage_core::PortablePaths;
use eframe::egui;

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
        apply_fluent_dark_theme(ctx, self.state.settings.font_size);

        egui::CentralPanel::default().show(ctx, |ui| match self.state.view_mode {
            ViewMode::Gallery => {
                render_gallery_view(&mut self.state, ui);
            }
            ViewMode::SingleViewer(_) => {
                render_single_viewer(&mut self.state, ui);
            }
        });

        self.settings_view.render(&mut self.state, ctx);
    }
}
