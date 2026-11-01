use becomeimage_core::PortablePaths;
use becomeimage_gui::BecomeImageApp;
use eframe::egui::Vec2;
use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    // 1. Install crash handler and diagnostics
    let paths = PortablePaths::discover_portable();
    becomeimage_win::install_panic_hook(Some(paths.crash_reports_dir.clone()));

    // 2. Build application state
    let mut app = BecomeImageApp::new(paths.clone());

    // 3. Handle command-line arguments (e.g. Explorer "Open With <file>")
    let mut args = std::env::args().skip(1);
    if let Some(arg) = args.next() {
        let path = PathBuf::from(arg);
        if path.is_file() {
            app.state.open_file_directly(&path);
        } else if path.is_dir() {
            app.state.open_directory(&path);
        }
    }

    // 4. Native window options
    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("BecomeImage")
            .with_inner_size(Vec2::new(
                app.state.settings.window_width as f32,
                app.state.settings.window_height as f32,
            ))
            .with_min_inner_size(Vec2::new(800.0, 500.0)),
        ..Default::default()
    };

    let _result = eframe::run_native(
        "BecomeImage",
        native_options,
        Box::new(|_cc| Ok(Box::new(app))),
    );

    // Guaranteed termination of all background worker threads on window close
    std::process::exit(0);
}
