use becomeimage_core::config::Theme;
use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

// ============================================================================
// Windows 11 Fluent Design Palettes (Mica / Acrylic)
// ============================================================================

// Dark Theme (Mica dark #202020 with layered surfaces #282828, #333333, hover #383838, accent #60cdff)
pub const FLUENT_BG_DARK: Color32 = Color32::from_rgb(0x20, 0x20, 0x20);
pub const FLUENT_SIDEBAR_DARK: Color32 = Color32::from_rgb(0x1c, 0x1c, 0x1c);
pub const FLUENT_CARD_DARK: Color32 = Color32::from_rgb(0x28, 0x28, 0x28);
pub const FLUENT_CARD_HOVER: Color32 = Color32::from_rgb(0x38, 0x38, 0x38);
pub const FLUENT_CARD_ACTIVE: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
pub const FLUENT_ACCENT_BLUE: Color32 = Color32::from_rgb(0x60, 0xcd, 0xff);
pub const FLUENT_TEXT_PRIMARY: Color32 = Color32::from_rgb(0xf3, 0xf3, 0xf3);
pub const FLUENT_TEXT_MUTED: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x8a);
pub const FLUENT_BORDER_DARK: Color32 = Color32::from_rgb(0x33, 0x33, 0x33);
pub const FLUENT_BORDER_SUBTLE_DARK: Color32 = Color32::from_rgb(0x2d, 0x2d, 0x2d);

// Light Theme (Clean Fluent light palette)
pub const FLUENT_BG_LIGHT: Color32 = Color32::from_rgb(0xf3, 0xf3, 0xf3);
pub const FLUENT_SIDEBAR_LIGHT: Color32 = Color32::from_rgb(0xf9, 0xf9, 0xf9);
pub const FLUENT_CARD_LIGHT: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
pub const FLUENT_CARD_HOVER_LIGHT: Color32 = Color32::from_rgb(0xea, 0xea, 0xea);
pub const FLUENT_CARD_ACTIVE_LIGHT: Color32 = Color32::from_rgb(0xdf, 0xdf, 0xdf);
pub const FLUENT_ACCENT_BLUE_LIGHT: Color32 = Color32::from_rgb(0x00, 0x5f, 0xb8);
pub const FLUENT_TEXT_PRIMARY_LIGHT: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1b);
pub const FLUENT_TEXT_MUTED_LIGHT: Color32 = Color32::from_rgb(0x61, 0x61, 0x61);
pub const FLUENT_BORDER_LIGHT: Color32 = Color32::from_rgb(0xe5, 0xe5, 0xe5);
pub const FLUENT_BORDER_SUBTLE_LIGHT: Color32 = Color32::from_rgb(0xee, 0xee, 0xee);

/// Holds resolved Fluent palette colors for the current theme mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FluentPalette {
    pub is_dark: bool,
    pub bg: Color32,
    pub sidebar_bg: Color32,
    pub card_bg: Color32,
    pub card_hover: Color32,
    pub card_active: Color32,
    pub border: Color32,
    pub border_subtle: Color32,
    pub accent: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
}

impl FluentPalette {
    pub const fn dark() -> Self {
        Self {
            is_dark: true,
            bg: FLUENT_BG_DARK,
            sidebar_bg: FLUENT_SIDEBAR_DARK,
            card_bg: FLUENT_CARD_DARK,
            card_hover: FLUENT_CARD_HOVER,
            card_active: FLUENT_CARD_ACTIVE,
            border: FLUENT_BORDER_DARK,
            border_subtle: FLUENT_BORDER_SUBTLE_DARK,
            accent: FLUENT_ACCENT_BLUE,
            text_primary: FLUENT_TEXT_PRIMARY,
            text_muted: FLUENT_TEXT_MUTED,
        }
    }

    pub const fn light() -> Self {
        Self {
            is_dark: false,
            bg: FLUENT_BG_LIGHT,
            sidebar_bg: FLUENT_SIDEBAR_LIGHT,
            card_bg: FLUENT_CARD_LIGHT,
            card_hover: FLUENT_CARD_HOVER_LIGHT,
            card_active: FLUENT_CARD_ACTIVE_LIGHT,
            border: FLUENT_BORDER_LIGHT,
            border_subtle: FLUENT_BORDER_SUBTLE_LIGHT,
            accent: FLUENT_ACCENT_BLUE_LIGHT,
            text_primary: FLUENT_TEXT_PRIMARY_LIGHT,
            text_muted: FLUENT_TEXT_MUTED_LIGHT,
        }
    }

    /// Resolves the palette based on explicit `Theme` setting and OS preferences.
    pub fn for_theme(theme: Theme, ctx: &egui::Context) -> Self {
        if resolve_is_dark(theme, ctx) {
            Self::dark()
        } else {
            Self::light()
        }
    }

    /// Returns the currently active palette based on the `egui::Context` visuals state.
    pub fn current(ctx: &egui::Context) -> Self {
        if ctx.style().visuals.dark_mode {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

/// Resolves whether the active visual presentation should be dark mode.
pub fn resolve_is_dark(theme: Theme, ctx: &egui::Context) -> bool {
    match theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::System => ctx.system_theme() != Some(egui::Theme::Light),
    }
}

/// Applies the active theme (Dark, Light, or System) and base font size to `egui::Context`.
/// Updates visuals live whenever settings or OS system theme change without requiring restart.
pub fn apply_theme(ctx: &egui::Context, theme: Theme, font_size: f32) {
    let is_dark = resolve_is_dark(theme, ctx);
    let expected_bg = if is_dark {
        FLUENT_BG_DARK
    } else {
        FLUENT_BG_LIGHT
    };

    let current_is_dark = ctx.style().visuals.dark_mode;
    let current_panel_fill = ctx.style().visuals.panel_fill;
    let current_font_size = ctx
        .style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .map(|f| f.size)
        .unwrap_or(0.0_f32);

    let needs_update = current_is_dark != is_dark
        || current_panel_fill != expected_bg
        || (current_font_size - font_size).abs() > 0.01_f32;

    if needs_update {
        if is_dark {
            apply_fluent_dark_theme(ctx, font_size);
        } else {
            apply_fluent_light_theme(ctx, font_size);
        }
    }
}

/// Configures Windows 11 Fluent Dark visuals on the provided context.
pub fn apply_fluent_dark_theme(ctx: &egui::Context, font_size: f32) {
    let mut visuals = Visuals::dark();

    visuals.panel_fill = FLUENT_BG_DARK;
    visuals.window_fill = FLUENT_CARD_DARK;
    visuals.faint_bg_color = FLUENT_CARD_DARK;
    visuals.extreme_bg_color = FLUENT_SIDEBAR_DARK;
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.window_stroke = Stroke::new(1.0_f32, FLUENT_BORDER_DARK);

    visuals.widgets.noninteractive.bg_fill = FLUENT_CARD_DARK;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, FLUENT_TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x2d, 0x2d, 0x2d);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, FLUENT_BORDER_DARK);
    visuals.widgets.inactive.fg_stroke = Stroke::new(2.0_f32, FLUENT_TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(4);

    visuals.widgets.hovered.bg_fill = FLUENT_CARD_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0x55, 0x55, 0x55));
    visuals.widgets.hovered.fg_stroke = Stroke::new(2.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(4);

    visuals.widgets.active.bg_fill = FLUENT_ACCENT_BLUE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, FLUENT_ACCENT_BLUE);
    visuals.widgets.active.fg_stroke = Stroke::new(2.0_f32, Color32::BLACK);
    visuals.widgets.active.corner_radius = CornerRadius::same(4);

    visuals.widgets.open.bg_fill = FLUENT_CARD_HOVER;
    visuals.widgets.open.corner_radius = CornerRadius::same(6);

    visuals.selection.bg_fill = FLUENT_ACCENT_BLUE.gamma_multiply(0.35_f32);
    visuals.selection.stroke = Stroke::new(1.0_f32, FLUENT_ACCENT_BLUE);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.override_text_style = None;
    for font_id in style.text_styles.values_mut() {
        font_id.size = font_size;
    }
    ctx.set_style(style);
}

/// Configures Windows 11 Fluent Light visuals on the provided context.
pub fn apply_fluent_light_theme(ctx: &egui::Context, font_size: f32) {
    let mut visuals = Visuals::light();

    visuals.panel_fill = FLUENT_BG_LIGHT;
    visuals.window_fill = FLUENT_CARD_LIGHT;
    visuals.faint_bg_color = FLUENT_SIDEBAR_LIGHT;
    visuals.extreme_bg_color = FLUENT_SIDEBAR_LIGHT;
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.window_stroke = Stroke::new(1.0_f32, FLUENT_BORDER_LIGHT);

    visuals.widgets.noninteractive.bg_fill = FLUENT_CARD_LIGHT;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, FLUENT_TEXT_PRIMARY_LIGHT);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(0xf7, 0xf7, 0xf7);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, FLUENT_BORDER_LIGHT);
    visuals.widgets.inactive.fg_stroke = Stroke::new(2.0_f32, FLUENT_TEXT_PRIMARY_LIGHT);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(4);

    visuals.widgets.hovered.bg_fill = FLUENT_CARD_HOVER_LIGHT;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0xcc, 0xcc, 0xcc));
    visuals.widgets.hovered.fg_stroke = Stroke::new(2.0_f32, FLUENT_TEXT_PRIMARY_LIGHT);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(4);

    visuals.widgets.active.bg_fill = FLUENT_ACCENT_BLUE_LIGHT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, FLUENT_ACCENT_BLUE_LIGHT);
    visuals.widgets.active.fg_stroke = Stroke::new(2.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(4);

    visuals.widgets.open.bg_fill = FLUENT_CARD_HOVER_LIGHT;
    visuals.widgets.open.corner_radius = CornerRadius::same(6);

    visuals.selection.bg_fill = FLUENT_ACCENT_BLUE_LIGHT.gamma_multiply(0.25_f32);
    visuals.selection.stroke = Stroke::new(1.0_f32, FLUENT_ACCENT_BLUE_LIGHT);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.override_text_style = None;
    for font_id in style.text_styles.values_mut() {
        font_id.size = font_size;
    }
    ctx.set_style(style);
}
