use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

pub const FLUENT_BG_DARK: Color32 = Color32::from_rgb(0x20, 0x20, 0x20);
pub const FLUENT_SIDEBAR_DARK: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1c);
pub const FLUENT_CARD_DARK: Color32 = Color32::from_rgb(0x2b, 0x2b, 0x2b);
pub const FLUENT_CARD_HOVER: Color32 = Color32::from_rgb(0x38, 0x38, 0x38);
pub const FLUENT_ACCENT_BLUE: Color32 = Color32::from_rgb(0x60, 0xcd, 0xff);
pub const FLUENT_TEXT_PRIMARY: Color32 = Color32::from_rgb(0xf3, 0xf3, 0xf3);
pub const FLUENT_TEXT_MUTED: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x8a);
pub const FLUENT_BORDER_DARK: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);

pub fn apply_fluent_dark_theme(ctx: &egui::Context, font_size: f32) {
    let mut visuals = Visuals::dark();

    visuals.panel_fill = FLUENT_BG_DARK;
    visuals.window_fill = FLUENT_BG_DARK;
    visuals.faint_bg_color = FLUENT_CARD_DARK;
    visuals.extreme_bg_color = FLUENT_SIDEBAR_DARK;

    visuals.widgets.noninteractive.bg_fill = FLUENT_CARD_DARK;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, FLUENT_TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = FLUENT_CARD_DARK;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, FLUENT_TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = FLUENT_CARD_HOVER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = FLUENT_ACCENT_BLUE;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::BLACK);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.override_text_style = None;
    for font_id in style.text_styles.values_mut() {
        font_id.size = font_size;
    }
    ctx.set_style(style);
}
