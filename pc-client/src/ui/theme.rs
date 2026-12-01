use egui::{Color32, CornerRadius, Stroke, Style, Visuals};

pub const BG_DARK: Color32 = Color32::from_rgb(15, 17, 23);       // #0F1117
pub const BG_PANEL: Color32 = Color32::from_rgb(24, 27, 36);      // #181B24
pub const BG_ELEVATED: Color32 = Color32::from_rgb(34, 38, 50);   // #222632
pub const ACCENT_CYAN: Color32 = Color32::from_rgb(0, 212, 255);  // #00D4FF
pub const ACCENT_GREEN: Color32 = Color32::from_rgb(34, 197, 94); // #22C55E
pub const ACCENT_RED: Color32 = Color32::from_rgb(255, 77, 79);   // #FF4D4F
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 11);// #F59E0B
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(240, 242, 248);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(150, 158, 175);

pub fn apply_gaming_theme(ctx: &egui::Context) {
    let mut style = Style::default();
    let mut visuals = Visuals::dark();

    visuals.panel_fill = BG_PANEL;
    visuals.window_fill = BG_PANEL;
    visuals.extreme_bg_color = BG_DARK;
    visuals.faint_bg_color = BG_ELEVATED;

    visuals.widgets.noninteractive.bg_fill = BG_ELEVATED;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = BG_ELEVATED;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(46, 52, 68);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_CYAN);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = Color32::from_rgb(0, 130, 165);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0, 212, 255, 65);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT_CYAN);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    ctx.set_style_of(egui::Theme::Dark, style);
}
