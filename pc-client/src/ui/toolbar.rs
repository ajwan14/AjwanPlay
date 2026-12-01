use crate::adb::client::AdbClient;
use crate::config::manager::ProfileManager;
use crate::ui::theme::{
    ACCENT_AMBER, ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED, BG_PANEL, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::updater::{
    check_for_update, download_and_apply_update, is_newer_version, save_update_config,
    UpdateConfig, VersionManifest, APP_VERSION,
};
use egui::{Color32, RichText};

pub struct ToolbarActions {
    pub toggle_editor: bool,
    pub toggle_hud: bool,
    pub toggle_audio: bool,
    pub toggle_phone_screen: bool,
    pub toggle_fullscreen: bool,
    pub toggle_aim_mode: bool,
    pub open_wireless_modal: bool,
    pub open_sens_modal: bool,
    pub open_update_modal: bool,
    pub open_about_modal: bool,
    pub take_screenshot: bool,
}

pub struct UpdateModalState {
    pub open: bool,
    pub config: UpdateConfig,
    pub latest: Option<VersionManifest>,
    pub status_msg: String,
    pub is_error: bool,
}

#[derive(Default)]
pub struct WirelessModalState {
    pub open: bool,
    pub ip_port: String,
    pub pair_code: String,
    pub status_msg: String,
}

#[allow(clippy::too_many_arguments)]
pub fn draw_top_toolbar(
    ui: &mut egui::Ui,
    device_label: Option<&str>,
    fps: u32,
    aim_mode: bool,
    editor_mode: bool,
    show_hud: bool,
    audio_muted: bool,
    phone_screen_on: bool,
    fullscreen: bool,
    profile_mgr: &mut ProfileManager,
) -> ToolbarActions {
    let mut actions = ToolbarActions {
        toggle_editor: false,
        toggle_hud: false,
        toggle_audio: false,
        toggle_phone_screen: false,
        toggle_fullscreen: false,
        toggle_aim_mode: false,
        open_wireless_modal: false,
        open_sens_modal: false,
        open_update_modal: false,
        open_about_modal: false,
        take_screenshot: false,
    };

    egui::Panel::top("top_toolbar")
        .frame(
            egui::Frame::new()
                .fill(BG_PANEL)
                .inner_margin(egui::Margin::symmetric(12, 7)),
        )
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("AJWANPLAY")
                        .strong()
                        .size(14.0)
                        .color(ACCENT_CYAN),
                );
                ui.separator();

                if let Some(serial) = device_label {
                    ui.label(RichText::new("●").color(ACCENT_GREEN));
                    ui.label(RichText::new(format!("{serial} • {fps} FPS")).color(TEXT_PRIMARY).size(12.0));
                } else {
                    ui.label(RichText::new("●").color(ACCENT_RED));
                    ui.label(RichText::new("Menunggu HP...").color(TEXT_MUTED).size(12.0));
                }
                if ui.small_button("📶 Wi-Fi").on_hover_text("Hubungkan Wireless ADB").clicked() {
                    actions.open_wireless_modal = true;
                }
                ui.separator();

                let profiles = profile_mgr.list_profiles();
                let current_name = profile_mgr.active.profile_name.clone();
                egui::ComboBox::from_id_salt("profile_selector")
                    .selected_text(current_name)
                    .width(145.0)
                    .show_ui(ui, |ui| {
                        for p in &profiles {
                            let fname = p
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("profile");
                            if ui.selectable_label(false, fname).clicked() {
                                let _ = profile_mgr.switch_profile(p);
                            }
                        }
                    });
                if ui.small_button("+ Clone").on_hover_text("Duplikat profil aktif").clicked() {
                    let idx = profiles.len() + 1;
                    let name = format!("{} ({idx})", profile_mgr.active.profile_name);
                    let file = format!("custom_profile_{idx}.json");
                    let _ = profile_mgr.clone_profile(&name, &file);
                }
                ui.separator();

                let aim_key = &profile_mgr.active.settings.aim_toggle_key;
                let (aim_txt, aim_col) = if aim_mode {
                    (format!("🎯 Aim: ON ({aim_key})"), ACCENT_RED)
                } else {
                    (format!("🖱 Bebas ({aim_key})"), Color32::from_rgb(70, 78, 98))
                };
                let aim_btn = egui::Button::new(RichText::new(aim_txt).color(Color32::WHITE).strong())
                    .fill(aim_col);
                if ui.add(aim_btn).clicked() {
                    actions.toggle_aim_mode = true;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("ⓘ").on_hover_text("Tentang Aplikasi").clicked() {
                        actions.open_about_modal = true;
                    }
                    if ui.button("🔄").on_hover_text("Cek Update (LAN / Private VPN)").clicked() {
                        actions.open_update_modal = true;
                    }

                    let fs_label = if fullscreen { "🗗 Exit" } else { "⛶ Full" };
                    if ui.button(fs_label).on_hover_text("Fullscreen (F11)").clicked() {
                        actions.toggle_fullscreen = true;
                    }

                    if ui.button("📷").on_hover_text("Screenshot PNG").clicked() {
                        actions.take_screenshot = true;
                    }

                    let scr_txt = if phone_screen_on { "📱 ON" } else { "📱 OFF" };
                    if ui.button(scr_txt).on_hover_text("Layar HP (F3)").clicked() {
                        actions.toggle_phone_screen = true;
                    }

                    let aud_txt = if audio_muted { "🔇" } else { "🔊" };
                    if ui.button(aud_txt).on_hover_text("Audio (F5)").clicked() {
                        actions.toggle_audio = true;
                    }

                    ui.add(
                        egui::Slider::new(&mut profile_mgr.active.settings.hud_opacity, 0.05..=1.0)
                            .show_value(false)
                            .text("HUD"),
                    )
                    .on_hover_text("Opasitas Key-Hint HUD");

                    let hud_txt = if show_hud { "👁 ON" } else { "👁 OFF" };
                    if ui.button(hud_txt).on_hover_text("Key-Hint HUD (F2)").clicked() {
                        actions.toggle_hud = true;
                    }

                    let ed_btn = if editor_mode {
                        egui::Button::new(RichText::new("⌨ Tutup Editor").color(Color32::BLACK).strong())
                            .fill(ACCENT_CYAN)
                    } else {
                        egui::Button::new("⌨ Keybinds (F12)")
                    };
                    if ui.add(ed_btn).clicked() {
                        actions.toggle_editor = true;
                    }

                    if ui.button("🎯 Sens").on_hover_text("Pengaturan Sensitivitas Mouse & Scroll").clicked() {
                        actions.open_sens_modal = true;
                    }
                });
            });
        });

    actions
}

pub fn draw_wireless_modal(ctx: &egui::Context, modal: &mut WirelessModalState) {
    if !modal.open {
        return;
    }
    let mut open = modal.open;
    egui::Window::new("📶 Wireless ADB Pairing & Connect")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Aktifkan Wireless Debugging di Developer Options Android:")
                    .size(12.0)
                    .color(TEXT_MUTED),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("IP:Port :");
                ui.text_edit_singleline(&mut modal.ip_port)
                    .on_hover_text("Contoh: 192.168.1.10:5555");
            });
            ui.horizontal(|ui| {
                ui.label("Pair Code:");
                ui.text_edit_singleline(&mut modal.pair_code)
                    .on_hover_text("Opsional untuk Android 11+ adb pair");
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Pair (Android 11+)").clicked() {
                    let adb = AdbClient::discover();
                    modal.status_msg = adb
                        .pair_wireless(modal.ip_port.trim(), modal.pair_code.trim())
                        .unwrap_or_else(|e| e);
                }
                if ui
                    .add(egui::Button::new(RichText::new("Connect").color(Color32::BLACK).strong()).fill(ACCENT_CYAN))
                    .clicked()
                {
                    let adb = AdbClient::discover();
                    modal.status_msg = adb
                        .connect_wireless(modal.ip_port.trim())
                        .unwrap_or_else(|e| e);
                }
            });
            if !modal.status_msg.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(&modal.status_msg).size(11.5).color(ACCENT_GREEN));
            }
        });
    modal.open = open;
}

pub fn draw_sensitivity_modal(
    ctx: &egui::Context,
    open_flag: &mut bool,
    profile_mgr: &mut ProfileManager,
) {
    if !*open_flag {
        return;
    }
    let mut open = *open_flag;
    egui::Window::new("🎯 Mouse Sensitivity & Scroll")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            let s = &mut profile_mgr.active.settings;
            ui.add(egui::Slider::new(&mut s.aim_sensitivity_x, 0.2..=4.0).text("Sensitivity X"));
            ui.add(egui::Slider::new(&mut s.aim_sensitivity_y, 0.2..=4.0).text("Sensitivity Y"));
            ui.add(egui::Slider::new(&mut s.ads_sensitivity_scale, 0.2..=1.5).text("ADS / Scope Scale"));
            ui.add(egui::Slider::new(&mut s.mouse_smoothing, 0.0..=0.70).text("Mouse Smoothing"));
            ui.add(egui::Slider::new(&mut s.scroll_swipe_distance, 0.04..=0.30).text("Scroll Loot Dist"));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new(RichText::new("✔ Simpan").color(Color32::BLACK).strong()).fill(ACCENT_GREEN))
                    .clicked()
                {
                    let _ = profile_mgr.save_active();
                }
            });
        });
    *open_flag = open;
}

pub fn draw_about_modal(ctx: &egui::Context, open_flag: &mut bool) {
    if !*open_flag {
        return;
    }
    let mut open = *open_flag;
    egui::Window::new("ⓘ Tentang AjwanPlay")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(
                RichText::new("AjwanPlay v0.2.0")
                    .strong()
                    .size(16.0)
                    .color(ACCENT_CYAN),
            );
            ui.label(
                RichText::new("Low-Latency Android Game Mirroring & Smart Keymapper")
                    .size(12.0)
                    .color(TEXT_PRIMARY),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Created by ajwan1401 • © 2026 ajwan1401")
                    .strong()
                    .color(ACCENT_GREEN),
            );
            ui.separator();
            ui.label(RichText::new("Shortcut Cepat:").strong().size(12.0));
            ui.label(RichText::new("• CTRL : Mode Tembak (Aim) / Kursor Bebas").size(11.5).color(TEXT_MUTED));
            ui.label(RichText::new("• F12  : Visual Keybind Editor (Drag & Drop)").size(11.5).color(TEXT_MUTED));
            ui.label(RichText::new("• F2   : Toggle Key-Hint HUD").size(11.5).color(TEXT_MUTED));
            ui.label(RichText::new("• F3   : Layar Fisik HP ON/OFF").size(11.5).color(TEXT_MUTED));
            ui.label(RichText::new("• F5   : Mute / Unmute Audio").size(11.5).color(TEXT_MUTED));
            ui.label(RichText::new("• F11  : Fullscreen | = : Auto-Sprint").size(11.5).color(TEXT_MUTED));
        });
    *open_flag = open;
}

pub fn draw_update_modal(ctx: &egui::Context, modal: &mut UpdateModalState) {
    if !modal.open {
        return;
    }
    let mut open = modal.open;
    egui::Window::new("🔄 Auto-Update AjwanPlay (GitHub Releases)")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!("Versi Terpasang: v{APP_VERSION}"))
                    .strong()
                    .color(ACCENT_CYAN),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("GitHub Releases API / version.json URL:")
                    .size(11.5)
                    .color(TEXT_MUTED),
            );
            ui.text_edit_singleline(&mut modal.config.update_url);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("🔍 Cek Update").clicked() {
                    let _ = save_update_config(&modal.config);
                    match check_for_update(&modal.config.update_url) {
                        Ok(m) => {
                            if is_newer_version(&m.version, APP_VERSION) {
                                modal.status_msg = format!("Update tersedia: v{} ({})", m.version, m.notes);
                                modal.is_error = false;
                                modal.latest = Some(m);
                            } else {
                                modal.status_msg = format!("Sudah versi terbaru (v{APP_VERSION})");
                                modal.is_error = false;
                                modal.latest = None;
                            }
                        }
                        Err(e) => {
                            modal.status_msg = e;
                            modal.is_error = true;
                            modal.latest = None;
                        }
                    }
                }
                if let Some(ref m) = modal.latest.clone() {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("⬇ Install Update").color(Color32::BLACK).strong())
                                .fill(ACCENT_GREEN),
                        )
                        .clicked()
                    {
                        if let Err(e) = download_and_apply_update(m) {
                            modal.status_msg = e;
                            modal.is_error = true;
                        }
                    }
                }
            });
            if !modal.status_msg.is_empty() {
                ui.add_space(4.0);
                let col = if modal.is_error { ACCENT_RED } else { ACCENT_AMBER };
                ui.label(RichText::new(&modal.status_msg).size(11.5).color(col));
            }
        });
    modal.open = open;
}
