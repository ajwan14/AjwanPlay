use crate::config::manager::ProfileManager;
use crate::config::profile::{AimActivationMode, BadgeOffset, LootDirection, MappingWidget, TapMode};
use crate::ui::key_hint_hud::short_key_label;
use crate::ui::theme::{
    ACCENT_AMBER, ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED, BG_ELEVATED, BG_PANEL, TEXT_MUTED,
    TEXT_PRIMARY,
};
use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind};

pub struct EditorState {
    pub selected_id: Option<String>,
    pub awaiting_rebind_id: Option<String>,
    pub capture_template_for: Option<String>,
    pub status_msg: String,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            selected_id: None,
            awaiting_rebind_id: None,
            capture_template_for: None,
            status_msg: String::new(),
        }
    }
}

pub struct EditorActions {
    pub close_and_save: bool,
    pub cancel_changes: bool,
    pub export_profile: bool,
    pub import_profile: bool,
}

pub fn draw_editor_panels(
    ui: &mut egui::Ui,
    profile_mgr: &mut ProfileManager,
    editor: &mut EditorState,
) -> EditorActions {
    let mut actions = EditorActions {
        close_and_save: false,
        cancel_changes: false,
        export_profile: false,
        import_profile: false,
    };

    // Right side panel: Widget Palette + Property Inspector
    egui::Panel::right("keybind_editor_panel")
        .resizable(false)
        .default_size(275.0)
        .frame(
            egui::Frame::new()
                .fill(BG_PANEL)
                .inner_margin(egui::Margin::same(12)),
        )
        .show(ui, |ui| {
            ui.label(
                RichText::new("WIDGET PALETTE")
                    .strong()
                    .size(12.0)
                    .color(ACCENT_CYAN),
            );
            ui.label(
                RichText::new("Klik untuk tambah ke layar game:")
                    .size(11.0)
                    .color(TEXT_MUTED),
            );
            ui.add_space(4.0);

            ui.columns(2, |cols| {
                if cols[0].button("+ Tap / Hold").clicked() {
                    let id = format!("tap_{}", profile_mgr.active.mappings.len() + 1);
                    profile_mgr.add_widget(MappingWidget::Tap {
                        id: id.clone(),
                        label: "Action".to_string(),
                        key: "K".to_string(),
                        x: 0.50,
                        y: 0.50,
                        mode: TapMode::Tap,
                        require_aim_mode: false,
                        contextual: false,
                        priority: 0,
                        badge_offset: BadgeOffset::Center,
                        icon_template: None,
                    });
                    editor.selected_id = Some(id);
                }
                if cols[1].button("+ D-Pad WASD").clicked() {
                    let id = format!("dpad_{}", profile_mgr.active.mappings.len() + 1);
                    profile_mgr.add_widget(MappingWidget::Dpad {
                        id: id.clone(),
                        label: "Move".to_string(),
                        x: 0.16,
                        y: 0.72,
                        radius: 0.11,
                        up: "W".to_string(),
                        down: "S".to_string(),
                        left: "A".to_string(),
                        right: "D".to_string(),
                        walk_modifier: Some("LSHIFT".to_string()),
                        walk_radius_scale: 0.45,
                    });
                    editor.selected_id = Some(id);
                }
                if cols[0].button("+ Aim Area").clicked() {
                    let id = format!("aim_{}", profile_mgr.active.mappings.len() + 1);
                    profile_mgr.add_widget(MappingWidget::AimArea {
                        id: id.clone(),
                        label: "Aim / Camera".to_string(),
                        x: 0.68,
                        y: 0.45,
                        width: 0.35,
                        height: 0.50,
                        recenter_margin: 0.05,
                    });
                    editor.selected_id = Some(id);
                }
                if cols[1].button("+ Free-Look").clicked() {
                    let id = format!("freelook_{}", profile_mgr.active.mappings.len() + 1);
                    profile_mgr.add_widget(MappingWidget::FreeLook {
                        id: id.clone(),
                        label: "Free-Look".to_string(),
                        key: "LALT".to_string(),
                        x: 0.75,
                        y: 0.25,
                        sensitivity: 1.1,
                    });
                    editor.selected_id = Some(id);
                }
            });
            if ui.button("+ Loot List (F, G, H)").clicked() {
                let id = format!("loot_{}", profile_mgr.active.mappings.len() + 1);
                profile_mgr.add_widget(MappingWidget::LootList {
                    id: id.clone(),
                    label: "Loot".to_string(),
                    x: 0.65,
                    y: 0.30,
                    direction: LootDirection::Vertical,
                    spacing: 0.065,
                    keys: vec![
                        "F".into(),
                        "G".into(),
                        "H".into(),
                        "J".into(),
                        "K".into(),
                        "L".into(),
                    ],
                    contextual: false,
                    badge_offset: BadgeOffset::Left,
                    icon_template: None,
                });
                editor.selected_id = Some(id);
            }

            ui.separator();

            // Global Aim / Mode Tembak Settings
            ui.label(
                RichText::new("MODE TEMBAK (AIM)")
                    .strong()
                    .size(12.0)
                    .color(ACCENT_AMBER),
            );
            ui.horizontal(|ui| {
                ui.label("Tombol:");
                let rebinding_aim = editor.awaiting_rebind_id.as_deref() == Some("__aim_toggle__");
                let btn_txt = if rebinding_aim {
                    "Tekan tombol...".to_string()
                } else {
                    profile_mgr.active.settings.aim_toggle_key.clone()
                };
                if ui.button(btn_txt).clicked() {
                    editor.awaiting_rebind_id = Some("__aim_toggle__".to_string());
                }
                egui::ComboBox::from_id_salt("aim_act_mode")
                    .selected_text(match profile_mgr.active.settings.aim_activation_mode {
                        AimActivationMode::Toggle => "Toggle",
                        AimActivationMode::Hold => "Hold",
                    })
                    .width(75.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut profile_mgr.active.settings.aim_activation_mode,
                            AimActivationMode::Toggle,
                            "Toggle",
                        );
                        ui.selectable_value(
                            &mut profile_mgr.active.settings.aim_activation_mode,
                            AimActivationMode::Hold,
                            "Hold",
                        );
                    });
            });
            ui.add(
                egui::Slider::new(&mut profile_mgr.active.settings.aim_sensitivity_x, 0.2..=4.0)
                    .text("Sens X"),
            );
            ui.add(
                egui::Slider::new(&mut profile_mgr.active.settings.aim_sensitivity_y, 0.2..=4.0)
                    .text("Sens Y"),
            );
            ui.add(
                egui::Slider::new(&mut profile_mgr.active.settings.ads_sensitivity_scale, 0.2..=1.5)
                    .text("Sens ADS"),
            );

            ui.separator();

            // Selected Widget Inspector
            ui.label(
                RichText::new("INSPECTOR WIDGET")
                    .strong()
                    .size(12.0)
                    .color(ACCENT_CYAN),
            );
            if let Some(sel_id) = editor.selected_id.clone() {
                if let Some(mut widget) = profile_mgr
                    .active
                    .mappings
                    .iter()
                    .find(|w| w.id() == sel_id)
                    .cloned()
                {
                    let mut changed = false;
                    match &mut widget {
                        MappingWidget::Tap {
                            label,
                            key,
                            mode,
                            require_aim_mode,
                            contextual,
                            priority,
                            badge_offset,
                            icon_template,
                            ..
                        } => {
                            changed |= ui.text_edit_singleline(label).changed();
                            ui.horizontal(|ui| {
                                ui.label("Keybind:");
                                let is_wait = editor.awaiting_rebind_id.as_deref() == Some(&sel_id);
                                let txt = if is_wait {
                                    "Tekan tombol...".to_string()
                                } else {
                                    key.clone()
                                };
                                if ui.button(txt).clicked() {
                                    editor.awaiting_rebind_id = Some(sel_id.clone());
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label("Mode:");
                                changed |= ui
                                    .selectable_value(mode, TapMode::Tap, "Tap")
                                    .changed();
                                changed |= ui
                                    .selectable_value(mode, TapMode::Hold, "Hold")
                                    .changed();
                                changed |= ui
                                    .selectable_value(mode, TapMode::Toggle, "Toggle")
                                    .changed();
                            });
                            changed |= ui
                                .checkbox(require_aim_mode, "Hanya saat Mode Tembak ON")
                                .changed();
                            changed |= ui
                                .checkbox(contextual, "Smart Pop-up (Contextual)")
                                .changed();
                            if *contextual {
                                ui.horizontal(|ui| {
                                    ui.label("Priority:");
                                    changed |= ui
                                        .add(egui::DragValue::new(priority).range(0..=100))
                                        .changed();
                                    egui::ComboBox::from_id_salt("badge_off")
                                        .selected_text(match badge_offset {
                                            BadgeOffset::Center => "Center",
                                            BadgeOffset::Left => "Left",
                                            BadgeOffset::Right => "Right",
                                        })
                                        .width(70.0)
                                        .show_ui(ui, |ui| {
                                            changed |= ui
                                                .selectable_value(badge_offset, BadgeOffset::Center, "Center")
                                                .changed();
                                            changed |= ui
                                                .selectable_value(badge_offset, BadgeOffset::Left, "Left")
                                                .changed();
                                            changed |= ui
                                                .selectable_value(badge_offset, BadgeOffset::Right, "Right")
                                                .changed();
                                        });
                                });
                                ui.horizontal(|ui| {
                                    if ui.button("Capture Icon").clicked() {
                                        editor.capture_template_for = Some(sel_id.clone());
                                    }
                                    if icon_template.is_some() {
                                        ui.label(RichText::new("Template OK").color(ACCENT_GREEN).size(11.0));
                                        if ui.small_button("Reset").clicked() {
                                            *icon_template = None;
                                            changed = true;
                                        }
                                    } else {
                                        ui.label(RichText::new("Belum capture").color(ACCENT_AMBER).size(11.0));
                                    }
                                });
                            }
                        }
                        MappingWidget::Dpad {
                            label,
                            radius,
                            walk_radius_scale,
                            ..
                        } => {
                            changed |= ui.text_edit_singleline(label).changed();
                            changed |= ui
                                .add(egui::Slider::new(radius, 0.05..=0.25).text("Radius"))
                                .changed();
                            changed |= ui
                                .add(
                                    egui::Slider::new(walk_radius_scale, 0.2..=0.8)
                                        .text("Walk Scale"),
                                )
                                .changed();
                        }
                        MappingWidget::AimArea {
                            label,
                            width,
                            height,
                            ..
                        } => {
                            changed |= ui.text_edit_singleline(label).changed();
                            changed |= ui
                                .add(egui::Slider::new(width, 0.15..=0.60).text("Lebar"))
                                .changed();
                            changed |= ui
                                .add(egui::Slider::new(height, 0.20..=0.80).text("Tinggi"))
                                .changed();
                        }
                        MappingWidget::FreeLook {
                            label,
                            key,
                            sensitivity,
                            ..
                        } => {
                            changed |= ui.text_edit_singleline(label).changed();
                            ui.horizontal(|ui| {
                                ui.label("Keybind:");
                                let is_wait = editor.awaiting_rebind_id.as_deref() == Some(&sel_id);
                                let txt = if is_wait {
                                    "Tekan tombol...".to_string()
                                } else {
                                    key.clone()
                                };
                                if ui.button(txt).clicked() {
                                    editor.awaiting_rebind_id = Some(sel_id.clone());
                                }
                            });
                            changed |= ui
                                .add(egui::Slider::new(sensitivity, 0.3..=3.0).text("Sens"))
                                .changed();
                        }
                        MappingWidget::LootList {
                            label,
                            direction,
                            spacing,
                            keys,
                            contextual,
                            badge_offset,
                            icon_template,
                            ..
                        } => {
                            changed |= ui.text_edit_singleline(label).changed();
                            ui.horizontal(|ui| {
                                ui.label("Arah:");
                                changed |= ui
                                    .selectable_value(direction, LootDirection::Vertical, "Ke Bawah")
                                    .changed();
                                changed |= ui
                                    .selectable_value(direction, LootDirection::Horizontal, "Ke Samping")
                                    .changed();
                            });
                            changed |= ui
                                .add(egui::Slider::new(spacing, 0.03..=0.14).text("Jarak"))
                                .changed();
                            let mut joined = keys.join(",");
                            if ui.text_edit_singleline(&mut joined).changed() {
                                *keys = joined
                                    .split(',')
                                    .map(|s| s.trim().to_uppercase())
                                    .filter(|s| !s.is_empty())
                                    .collect();
                                changed = true;
                            }
                            changed |= ui
                                .checkbox(contextual, "Smart Pop-up (Contextual)")
                                .changed();
                            if *contextual {
                                ui.horizontal(|ui| {
                                    if ui.button("Capture Header").clicked() {
                                        editor.capture_template_for = Some(sel_id.clone());
                                    }
                                    if icon_template.is_some() {
                                        ui.label(RichText::new("Template OK").color(ACCENT_GREEN).size(11.0));
                                        if ui.small_button("Reset").clicked() {
                                            *icon_template = None;
                                            changed = true;
                                        }
                                    } else {
                                        ui.label(RichText::new("Belum capture").color(ACCENT_AMBER).size(11.0));
                                    }
                                });
                            }
                            let _ = badge_offset;
                        }
                    }

                    if changed {
                        profile_mgr.update_widget(&sel_id, widget);
                    }

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Duplikat").clicked() {
                            if let Some(new_id) = profile_mgr.duplicate_widget(&sel_id) {
                                editor.selected_id = Some(new_id);
                            }
                        }
                        if ui
                            .add(egui::Button::new(RichText::new("Hapus").color(Color32::WHITE)).fill(ACCENT_RED))
                            .clicked()
                        {
                            profile_mgr.remove_widget(&sel_id);
                            editor.selected_id = None;
                        }
                    });
                }
            } else {
                ui.label(
                    RichText::new("Klik widget di layar untuk mengedit properti, geser posisi, atau klik kanan untuk hapus.")
                        .size(11.0)
                        .color(TEXT_MUTED),
                );
            }

            // Conflict Warning Banner
            let conflicts = profile_mgr.detect_conflicts();
            if !conflicts.is_empty() {
                ui.separator();
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(255, 77, 79, 35))
                    .stroke(Stroke::new(1.0, ACCENT_RED))
                    .corner_radius(6.0)
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("! Konflik Tombol Terdeteksi:")
                                .strong()
                                .color(ACCENT_RED)
                                .size(11.5),
                        );
                        for c in conflicts.iter().take(3) {
                            ui.label(
                                RichText::new(format!("• {} ({} aksi)", c.key, c.widget_ids.len()))
                                    .size(11.0)
                                    .color(TEXT_PRIMARY),
                            );
                        }
                    });
            }
        });

    // Bottom Floating Action Bar
    egui::Panel::bottom("editor_bottom_bar")
        .frame(
            egui::Frame::new()
                .fill(BG_PANEL)
                .inner_margin(egui::Margin::symmetric(14, 8)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Undo (Ctrl+Z)").clicked() {
                    profile_mgr.undo();
                }
                if ui.button("Redo (Ctrl+Y)").clicked() {
                    profile_mgr.redo();
                }
                if ui.button("Reset").clicked() {
                    let _ = profile_mgr.reload_active();
                    editor.selected_id = None;
                }
                ui.separator();
                if ui.button("Export JSON").clicked() {
                    actions.export_profile = true;
                }
                if ui.button("Import JSON").clicked() {
                    actions.import_profile = true;
                }
                if !editor.status_msg.is_empty() {
                    ui.label(RichText::new(&editor.status_msg).size(11.0).color(ACCENT_CYAN));
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Simpan & Terapkan").color(Color32::BLACK).strong())
                                .fill(ACCENT_GREEN),
                        )
                        .clicked()
                    {
                        actions.close_and_save = true;
                    }
                    if ui
                        .add(egui::Button::new("Batal").fill(BG_ELEVATED))
                        .clicked()
                    {
                        actions.cancel_changes = true;
                    }
                });
            });
        });

    actions
}

/// Draws interactive drag-and-drop keybind widgets directly over the game viewport.
pub fn draw_editor_canvas(
    ui: &mut egui::Ui,
    viewport: Rect,
    profile_mgr: &mut ProfileManager,
    editor: &mut EditorState,
) {
    let painter = ui.painter();
    let mappings = profile_mgr.active.mappings.clone();

    for mut w in mappings {
        let wid = w.id().to_string();
        let is_sel = editor.selected_id.as_deref() == Some(&wid);
        let (nx, ny) = w.position();
        let center = Pos2::new(
            viewport.min.x + nx * viewport.width(),
            viewport.min.y + ny * viewport.height(),
        );

        let hit_rect = match &w {
            MappingWidget::Dpad { radius, .. } => {
                let r = (*radius * viewport.width().min(viewport.height())).max(24.0);
                Rect::from_center_size(center, egui::vec2(r * 2.0, r * 2.0))
            }
            MappingWidget::AimArea { width, height, .. } => Rect::from_center_size(
                center,
                egui::vec2(width * viewport.width(), height * viewport.height()),
            ),
            MappingWidget::Tap { .. } | MappingWidget::FreeLook { .. } => {
                Rect::from_center_size(center, egui::vec2(38.0, 38.0))
            }
            MappingWidget::LootList { .. } => Rect::from_center_size(center, egui::vec2(48.0, 32.0)),
        };

        let resp = ui.interact(hit_rect, egui::Id::new(("widget", &wid)), Sense::click_and_drag());
        if resp.clicked() {
            editor.selected_id = Some(wid.clone());
        }
        if resp.double_clicked() {
            editor.selected_id = Some(wid.clone());
            editor.awaiting_rebind_id = Some(wid.clone());
        }
        if resp.dragged() {
            editor.selected_id = Some(wid.clone());
            let delta = resp.drag_delta();
            let new_nx = (nx + delta.x / viewport.width().max(1.0)).clamp(0.02, 0.98);
            let new_ny = (ny + delta.y / viewport.height().max(1.0)).clamp(0.02, 0.98);
            w.set_position(new_nx, new_ny);
            profile_mgr.update_widget(&wid, w.clone());
        }

        let accent = if is_sel {
            ACCENT_CYAN
        } else {
            match &w {
                MappingWidget::Dpad { .. } => ACCENT_GREEN,
                MappingWidget::AimArea { .. } => ACCENT_AMBER,
                MappingWidget::Tap { require_aim_mode: true, .. } => ACCENT_RED,
                _ => Color32::WHITE,
            }
        };

        match &w {
            MappingWidget::Dpad {
                radius,
                up,
                down,
                left,
                right,
                ..
            } => {
                let r = *radius * viewport.width().min(viewport.height());
                painter.circle(
                    center,
                    r,
                    Color32::from_rgba_unmultiplied(15, 25, 20, 120),
                    Stroke::new(if is_sel { 2.5 } else { 1.8 }, accent),
                );
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    format!("{up}/{left}/{down}/{right}"),
                    FontId::proportional(12.0),
                    accent,
                );
                if is_sel {
                    let handle_pos = center + egui::vec2(r, 0.0);
                    let h_rect = Rect::from_center_size(handle_pos, egui::vec2(14.0, 14.0));
                    let h_resp = ui.interact(h_rect, egui::Id::new(("resize_dpad", &wid)), Sense::drag());
                    if h_resp.dragged() {
                        let d = h_resp.drag_delta().x / viewport.width().min(viewport.height()).max(1.0);
                        if let MappingWidget::Dpad { radius: ref mut rad, .. } = w {
                            *rad = (*rad + d).clamp(0.05, 0.25);
                            profile_mgr.update_widget(&wid, w.clone());
                        }
                    }
                    painter.circle_filled(handle_pos, 6.0, ACCENT_CYAN);
                }
            }
            MappingWidget::AimArea { width, height, .. } => {
                let rect = Rect::from_center_size(
                    center,
                    egui::vec2(width * viewport.width(), height * viewport.height()),
                );
                painter.rect(
                    rect,
                    8.0,
                    Color32::from_rgba_unmultiplied(245, 158, 11, 24),
                    Stroke::new(if is_sel { 2.5 } else { 1.6 }, accent),
                    StrokeKind::Middle,
                );
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    format!("AIM ({})", profile_mgr.active.settings.aim_toggle_key),
                    FontId::proportional(13.0),
                    accent,
                );
                if is_sel {
                    let corner = rect.max;
                    let h_rect = Rect::from_center_size(corner, egui::vec2(14.0, 14.0));
                    let h_resp = ui.interact(h_rect, egui::Id::new(("resize_aim", &wid)), Sense::drag());
                    if h_resp.dragged() {
                        let delta = h_resp.drag_delta();
                        if let MappingWidget::AimArea {
                            width: ref mut aw,
                            height: ref mut ah,
                            ..
                        } = w
                        {
                            *aw = (*aw + delta.x * 2.0 / viewport.width().max(1.0)).clamp(0.15, 0.65);
                            *ah = (*ah + delta.y * 2.0 / viewport.height().max(1.0)).clamp(0.20, 0.85);
                            profile_mgr.update_widget(&wid, w.clone());
                        }
                    }
                    painter.rect_filled(Rect::from_center_size(corner, egui::vec2(10.0, 10.0)), 2.0, ACCENT_CYAN);
                }
            }
            MappingWidget::Tap { key, label, .. } | MappingWidget::FreeLook { key, label, .. } => {
                let is_wait = editor.awaiting_rebind_id.as_deref() == Some(&wid);
                let txt = if is_wait {
                    "...".to_string()
                } else {
                    short_key_label(key)
                };
                painter.circle(
                    center,
                    18.0,
                    Color32::from_rgba_unmultiplied(20, 24, 34, 210),
                    Stroke::new(if is_sel { 2.5 } else { 1.8 }, accent),
                );
                painter.text(center, Align2::CENTER_CENTER, txt, FontId::proportional(12.0), Color32::WHITE);
                painter.text(
                    center + egui::vec2(0.0, 24.0),
                    Align2::CENTER_TOP,
                    label,
                    FontId::proportional(10.0),
                    TEXT_PRIMARY,
                );
            }
            MappingWidget::LootList {
                direction,
                spacing,
                keys,
                ..
            } => {
                for (idx, k) in keys.iter().enumerate() {
                    let (sx, sy) = match direction {
                        LootDirection::Vertical => (center.x, center.y + idx as f32 * *spacing * viewport.height()),
                        LootDirection::Horizontal => (center.x + idx as f32 * *spacing * viewport.width(), center.y),
                    };
                    let p = Pos2::new(sx, sy);
                    let r = Rect::from_center_size(p, egui::vec2(30.0, 22.0));
                    painter.rect(
                        r,
                        5.0,
                        Color32::from_rgba_unmultiplied(20, 24, 34, 210),
                        Stroke::new(if is_sel { 2.2 } else { 1.4 }, accent),
                        StrokeKind::Middle,
                    );
                    painter.text(p, Align2::CENTER_CENTER, short_key_label(k), FontId::proportional(11.0), Color32::WHITE);
                }
            }
        }
    }
}
