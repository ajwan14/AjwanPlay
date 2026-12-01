use crate::config::profile::{BadgeOffset, KeymapProfile, LootDirection, MappingWidget};
use crate::ui::theme::{ACCENT_AMBER, ACCENT_CYAN, ACCENT_GREEN};
use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind};
use std::collections::HashSet;

pub fn draw_key_hint_hud(
    painter: &egui::Painter,
    viewport: Rect,
    profile: &KeymapProfile,
    active_contextual: &HashSet<String>,
) {
    let alpha = (profile.settings.hud_opacity.clamp(0.05, 1.0) * 255.0) as u8;
    let fill_alpha = (alpha as f32 * 0.45) as u8;

    for w in &profile.mappings {
        let (nx, ny) = w.position();
        let center = Pos2::new(
            viewport.min.x + nx * viewport.width(),
            viewport.min.y + ny * viewport.height(),
        );

        match w {
            MappingWidget::Dpad {
                radius,
                up,
                down,
                left,
                right,
                ..
            } => {
                let r = *radius * viewport.width().min(viewport.height());
                let stroke = Stroke::new(
                    1.5,
                    Color32::from_rgba_unmultiplied(ACCENT_GREEN.r(), ACCENT_GREEN.g(), ACCENT_GREEN.b(), alpha),
                );
                painter.circle(
                    center,
                    r,
                    Color32::from_rgba_unmultiplied(0, 0, 0, fill_alpha / 2),
                    stroke,
                );
                let font = FontId::proportional(11.0);
                let col = Color32::from_rgba_unmultiplied(235, 255, 240, alpha);
                painter.text(center + egui::vec2(0.0, -r * 0.65), Align2::CENTER_CENTER, up, font.clone(), col);
                painter.text(center + egui::vec2(0.0, r * 0.65), Align2::CENTER_CENTER, down, font.clone(), col);
                painter.text(center + egui::vec2(-r * 0.65, 0.0), Align2::CENTER_CENTER, left, font.clone(), col);
                painter.text(center + egui::vec2(r * 0.65, 0.0), Align2::CENTER_CENTER, right, font, col);
            }
            MappingWidget::AimArea { .. } => {
                // Hidden during normal gameplay so the yellow AIM box never obstructs view
            }
            MappingWidget::LootList {
                id,
                direction,
                spacing,
                keys,
                contextual,
                badge_offset,
                ..
            } => {
                if *contextual && !active_contextual.contains(id) {
                    continue;
                }
                let offset = match badge_offset {
                    BadgeOffset::Center => egui::vec2(0.0, 0.0),
                    BadgeOffset::Left => egui::vec2(-32.0, 0.0),
                    BadgeOffset::Right => egui::vec2(32.0, 0.0),
                };
                for (idx, k) in keys.iter().enumerate() {
                    let (sx, sy) = match direction {
                        LootDirection::Vertical => (center.x, center.y + idx as f32 * *spacing * viewport.height()),
                        LootDirection::Horizontal => (center.x + idx as f32 * *spacing * viewport.width(), center.y),
                    };
                    let p = Pos2::new(sx, sy) + offset;
                    let r = Rect::from_center_size(p, egui::vec2(26.0, 20.0));
                    painter.rect(
                        r,
                        4.0,
                        Color32::from_rgba_unmultiplied(15, 22, 34, 215),
                        Stroke::new(1.3, ACCENT_CYAN),
                        StrokeKind::Middle,
                    );
                    painter.text(
                        p,
                        Align2::CENTER_CENTER,
                        short_key_label(k),
                        FontId::proportional(11.0),
                        Color32::WHITE,
                    );
                }
            }
            MappingWidget::Tap {
                id,
                key,
                label,
                contextual,
                badge_offset,
                ..
            } => {
                if *contextual {
                    if !active_contextual.contains(id) {
                        continue;
                    }
                    // Smart Pop-Up Pill
                    let short = short_key_label(key);
                    let offset = match badge_offset {
                        BadgeOffset::Center => egui::vec2(0.0, 0.0),
                        BadgeOffset::Left => egui::vec2(-46.0, 0.0),
                        BadgeOffset::Right => egui::vec2(46.0, 0.0),
                    };
                    let pill_center = center + offset;
                    let pill_rect = Rect::from_center_size(pill_center, egui::vec2(68.0, 24.0));
                    painter.rect(
                        pill_rect,
                        6.0,
                        Color32::from_rgba_unmultiplied(15, 22, 34, 230),
                        Stroke::new(1.8, ACCENT_AMBER),
                        StrokeKind::Middle,
                    );
                    painter.text(
                        pill_center,
                        Align2::CENTER_CENTER,
                        format!("[{short}] {label}"),
                        FontId::proportional(11.0),
                        Color32::WHITE,
                    );
                } else {
                    let short = short_key_label(key);
                    let r = 15.0;
                    painter.circle(
                        center,
                        r,
                        Color32::from_rgba_unmultiplied(15, 17, 23, fill_alpha),
                        Stroke::new(
                            1.3,
                            Color32::from_rgba_unmultiplied(ACCENT_CYAN.r(), ACCENT_CYAN.g(), ACCENT_CYAN.b(), alpha),
                        ),
                    );
                    painter.text(
                        center,
                        Align2::CENTER_CENTER,
                        short,
                        FontId::proportional(11.0),
                        Color32::from_rgba_unmultiplied(245, 248, 255, alpha),
                    );
                }
            }
            MappingWidget::FreeLook { key, .. } => {
                let short = short_key_label(key);
                let r = 15.0;
                painter.circle(
                    center,
                    r,
                    Color32::from_rgba_unmultiplied(15, 17, 23, fill_alpha),
                    Stroke::new(
                        1.3,
                        Color32::from_rgba_unmultiplied(ACCENT_CYAN.r(), ACCENT_CYAN.g(), ACCENT_CYAN.b(), alpha),
                    ),
                );
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    short,
                    FontId::proportional(11.0),
                    Color32::from_rgba_unmultiplied(245, 248, 255, alpha),
                );
            }
        }
    }
}

pub fn short_key_label(key: &str) -> String {
    match key.to_uppercase().as_str() {
        "MOUSE_LEFT" => "LMB".to_string(),
        "MOUSE_RIGHT" => "RMB".to_string(),
        "SPACE" => "SPC".to_string(),
        "LSHIFT" => "SHF".to_string(),
        "LCTRL" => "CTRL".to_string(),
        "LALT" => "ALT".to_string(),
        other => other.to_string(),
    }
}
