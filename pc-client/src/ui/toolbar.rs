use crate::adb::client::AdbClient;
use crate::config::manager::ProfileManager;
use crate::ios::DevicePlatform;
use crate::ui::theme::{
    ACCENT_AMBER, ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED, BG_PANEL, TEXT_MUTED, TEXT_PRIMARY,
};
use crate::updater::{
    check_for_update, download_and_apply_update, has_update, load_update_config, save_update_config,
    UpdateConfig, VersionManifest, APP_VERSION, BUILD_ID,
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
    pub open_tutorial_modal: bool,
    pub take_screenshot: bool,
    pub select_device: Option<String>,
    pub switch_platform: Option<DevicePlatform>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TutorialTab {
    Android,
    Iphone,
}

impl Default for TutorialTab {
    fn default() -> Self {
        Self::Android
    }
}

#[derive(Default)]
pub struct TutorialModalState {
    pub open: bool,
    pub tab: TutorialTab,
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
    platform: DevicePlatform,
    device_label: Option<&str>,
    available_devices: &[String],
    ios_devices: &[String],
    fps: u32,
    aim_mode: bool,
    editor_mode: bool,
    show_hud: bool,
    audio_muted: bool,
    phone_screen_on: bool,
    fullscreen: bool,
    update_available: bool,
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
        open_tutorial_modal: false,
        take_screenshot: false,
        select_device: None,
        switch_platform: None,
    };

    egui::Panel::top("top_toolbar")
        .frame(
            egui::Frame::new()
                .fill(BG_PANEL)
                .inner_margin(egui::Margin::symmetric(12, 7)),
        )
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(5.0, 4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("AJWANPLAY")
                        .strong()
                        .size(13.5)
                        .color(ACCENT_CYAN),
                );
                ui.separator();

                let mut plat = platform;
                egui::ComboBox::from_id_salt("platform_selector")
                    .selected_text(match plat {
                        DevicePlatform::Android => "Android",
                        DevicePlatform::IosMirror => "iPhone",
                    })
                    .width(66.0)
                    .show_ui(ui, |ui| {
                        if ui.selectable_value(&mut plat, DevicePlatform::Android, "Android (ADB)").changed() {
                            actions.switch_platform = Some(DevicePlatform::Android);
                        }
                        if ui.selectable_value(&mut plat, DevicePlatform::IosMirror, "iPhone (iOS)").changed() {
                            actions.switch_platform = Some(DevicePlatform::IosMirror);
                        }
                    });

                if platform == DevicePlatform::Android {
                    if let Some(serial) = device_label {
                        let short = if serial.len() > 8 {
                            format!("{}..", &serial[..8])
                        } else {
                            serial.to_string()
                        };
                        ui.label(RichText::new("●").color(ACCENT_GREEN));
                        if available_devices.len() > 1 {
                            let mut cur = serial.to_string();
                            egui::ComboBox::from_id_salt("device_picker")
                                .selected_text(format!("{short} • {fps} FPS"))
                                .width(125.0)
                                .show_ui(ui, |ui| {
                                    for d in available_devices {
                                        if ui.selectable_value(&mut cur, d.clone(), d).changed() {
                                            actions.select_device = Some(d.clone());
                                        }
                                    }
                                });
                        } else {
                            ui.label(RichText::new(format!("{short} • {fps} FPS")).color(TEXT_PRIMARY).size(12.0))
                                .on_hover_text(serial);
                        }
                    } else {
                        ui.label(RichText::new("●").color(ACCENT_RED));
                        ui.label(RichText::new("Menunggu HP...").color(TEXT_MUTED).size(12.0));
                    }
                    if ui.small_button("Wi-Fi").on_hover_text("Hubungkan Wireless ADB").clicked() {
                        actions.open_wireless_modal = true;
                    }
                } else if let Some(udid) = ios_devices.first() {
                    ui.label(RichText::new("●").color(ACCENT_GREEN));
                    let short = &udid[..udid.len().min(8)];
                    ui.label(RichText::new(format!("iPhone ({short}..)")).color(TEXT_PRIMARY).size(12.0))
                        .on_hover_text(udid);
                } else {
                    ui.label(RichText::new("●").color(ACCENT_AMBER));
                    ui.label(RichText::new("iOS Mirror Mode").color(TEXT_MUTED).size(12.0));
                }
                ui.separator();

                let profiles = profile_mgr.list_profiles();
                let current_name = profile_mgr.active.profile_name.clone();
                egui::ComboBox::from_id_salt("profile_selector")
                    .selected_text(current_name)
                    .width(125.0)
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
                if ui.small_button("+").on_hover_text("Clone profil aktif").clicked() {
                    let idx = profiles.len() + 1;
                    let name = format!("{} ({idx})", profile_mgr.active.profile_name);
                    let file = format!("custom_profile_{idx}.json");
                    let _ = profile_mgr.clone_profile(&name, &file);
                }
                ui.separator();

                let aim_key = &profile_mgr.active.settings.aim_toggle_key;
                let (aim_txt, aim_col) = if aim_mode {
                    (format!("AIM: ON ({aim_key})"), ACCENT_RED)
                } else {
                    (format!("BEBAS ({aim_key})"), Color32::from_rgb(64, 72, 92))
                };
                let aim_btn = egui::Button::new(RichText::new(aim_txt).color(Color32::WHITE).strong())
                    .fill(aim_col);
                if ui.add(aim_btn).clicked() {
                    actions.toggle_aim_mode = true;
                }
                ui.separator();

                if ui.button("Sens").on_hover_text("Sensitivitas Mouse, Scroll & Audio").clicked() {
                    actions.open_sens_modal = true;
                }

                let ed_btn = if editor_mode {
                    egui::Button::new(RichText::new("Tutup Editor").color(Color32::BLACK).strong())
                        .fill(ACCENT_CYAN)
                } else {
                    egui::Button::new("Keybinds (F12)")
                };
                if ui.add(ed_btn).clicked() {
                    actions.toggle_editor = true;
                }

                let hud_txt = if show_hud { "HUD:ON" } else { "HUD:OFF" };
                if ui.button(hud_txt).on_hover_text("Key-Hint HUD (F2)").clicked() {
                    actions.toggle_hud = true;
                }

                ui.spacing_mut().slider_width = 55.0;
                ui.add(
                    egui::Slider::new(&mut profile_mgr.active.settings.hud_opacity, 0.05..=1.0)
                        .show_value(false),
                )
                .on_hover_text("Opasitas Key-Hint HUD");

                let aud_txt = if audio_muted { "Mute" } else { "Audio" };
                if ui.button(aud_txt).on_hover_text("Audio (F5)").clicked() {
                    actions.toggle_audio = true;
                }

                let scr_txt = if phone_screen_on { "HP:ON" } else { "HP:OFF" };
                if ui.button(scr_txt).on_hover_text("Layar HP (F3)").clicked() {
                    actions.toggle_phone_screen = true;
                }

                if ui.button("Shot").on_hover_text("Screenshot PNG").clicked() {
                    actions.take_screenshot = true;
                }

                let fs_label = if fullscreen { "Exit Full" } else { "Full" };
                if ui.button(fs_label).on_hover_text("Fullscreen (F11)").clicked() {
                    actions.toggle_fullscreen = true;
                }

                let upd_btn = if update_available {
                    egui::Button::new(RichText::new("Update!").color(Color32::BLACK).strong()).fill(ACCENT_AMBER)
                } else {
                    egui::Button::new("Update")
                };
                if ui.add(upd_btn).on_hover_text("Cek Update (GitHub Releases)").clicked() {
                    actions.open_update_modal = true;
                }

                if ui
                    .add(egui::Button::new(RichText::new("Tutorial").color(ACCENT_CYAN)))
                    .on_hover_text("Panduan Setup Android & iPhone")
                    .clicked()
                {
                    actions.open_tutorial_modal = true;
                }

                if ui.button("Info").on_hover_text("Tentang AjwanPlay").clicked() {
                    actions.open_about_modal = true;
                }
            });
        });

    actions
}

pub fn draw_wireless_modal(ctx: &egui::Context, modal: &mut WirelessModalState) {
    if !modal.open {
        return;
    }
    let mut open = modal.open;
    egui::Window::new("Wireless ADB Pairing & Connect")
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
                    let ip = modal.ip_port.trim().to_string();
                    let adb = AdbClient::discover();
                    modal.status_msg = adb
                        .connect_wireless(&ip)
                        .unwrap_or_else(|e| e);
                    if !ip.is_empty() {
                        let mut cfg = load_update_config();
                        cfg.last_wireless_ip = ip;
                        let _ = save_update_config(&cfg);
                    }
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
    audio_volume: &mut f32,
    profile_mgr: &mut ProfileManager,
) {
    if !*open_flag {
        return;
    }
    let mut open = *open_flag;
    egui::Window::new("Sensitivitas, Scroll & Audio")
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
            ui.separator();
            ui.add(egui::Slider::new(audio_volume, 0.0..=1.5).text("Volume Audio PC"));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new(RichText::new("Simpan").color(Color32::BLACK).strong()).fill(ACCENT_GREEN))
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
    egui::Window::new("Tentang AjwanPlay")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!("AjwanPlay v{APP_VERSION} ({BUILD_ID})"))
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
    egui::Window::new("Auto-Update AjwanPlay (GitHub Releases)")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!("Versi Terpasang: v{APP_VERSION} ({BUILD_ID})"))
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
                if ui.button("Cek Update").clicked() {
                    let _ = save_update_config(&modal.config);
                    match check_for_update(&modal.config.update_url) {
                        Ok(m) => {
                            if has_update(&m, &modal.config) {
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
                            egui::Button::new(RichText::new("Install Update").color(Color32::BLACK).strong())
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


pub fn draw_tutorial_modal(
    ctx: &egui::Context,
    modal: &mut TutorialModalState,
    usbmuxd_ok: bool,
    ios_devices: &[String],
    lan_ip: &str,
) {
    if !modal.open {
        return;
    }
    let mut open = modal.open;
    egui::Window::new("Tutorial Setup & Koneksi (Android & iPhone)")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(520.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut modal.tab, TutorialTab::Android, "Android (Semua Merk)");
                ui.selectable_value(&mut modal.tab, TutorialTab::Iphone, "iPhone (iOS Mirror)");
            });
            ui.separator();

            egui::ScrollArea::vertical().max_height(370.0).show(ui, |ui| {
                match modal.tab {
                    TutorialTab::Android => {
                        ui.label(RichText::new("1. Langkah Umum (Wajib Semua HP Android)").strong().color(ACCENT_CYAN));
                        ui.label("• Buka Pengaturan -> Tentang Ponsel -> tap 'Nomor Build / Versi OS' 7x hingga Opsi Pengembang aktif.");
                        ui.label("• Buka Pengaturan -> Opsi Pengembang -> aktifkan 'USB Debugging'.");
                        ui.label("• Colok kabel USB ke PC -> pilih mode 'Transfer File' -> centang 'Selalu izinkan' & tekan OK.");
                        ui.label("• Untuk Wireless: nyalakan 'Wireless Debugging', klik 'Wi-Fi' di toolbar atas, lalu Pair/Connect.");
                        ui.add_space(6.0);

                        ui.label(RichText::new("2. Setting Khusus Merk HP (Agar Sentuhan & Keyboard Jalan!)").strong().color(ACCENT_AMBER));
                        ui.label("• Xiaomi / Redmi / POCO (MIUI / HyperOS): Wajib aktifkan 'USB Debugging (Security Settings)' di bawah USB Debugging!");
                        ui.label("• OPPO / Realme / OnePlus (ColorOS): Scroll paling bawah Opsi Pengembang -> aktifkan 'Disable Permission Monitoring'.");
                        ui.label("• Vivo / iQOO (FuntouchOS / OriginOS): Aktifkan 'USB Debugging (Security Settings)' & izinkan simulasi input.");
                        ui.label("• Samsung (OneUI): Gunakan kabel data bagus, pilih 'Transferring files / Android Auto', lalu Allow popup RSA.");
                        ui.add_space(6.0);

                        ui.label(RichText::new("3. Kontrol & Kalibrasi Game").strong().color(ACCENT_GREEN));
                        ui.label("• Tekan CTRL untuk masuk/keluar Mode Tembak (Aim) & Kursor Bebas.");
                        ui.label("• Tekan F12 untuk atur posisi tombol, klik 'Capture Icon' pada tombol kontekstual (Drive, Open, Loot, Senjata) agar muncul otomatis.");
                        ui.label("• Tombol F, G, H otomatis mengambil urutan item loot; Scroll Wheel untuk geser daftar loot atau Adjust Scope saat ADS.");
                    }
                    TutorialTab::Iphone => {
                        ui.label(RichText::new("Status Driver & Koneksi iOS di PC Ini:").strong().color(ACCENT_CYAN));
                        let driver_txt = if usbmuxd_ok {
                            "Apple Mobile Device (usbmuxd): TERDETEKSI"
                        } else {
                            "Apple Mobile Device (usbmuxd): BELUM TERDETEKSI (Install Apple Devices / iTunes dari Microsoft Store)"
                        };
                        let driver_col = if usbmuxd_ok { ACCENT_GREEN } else { ACCENT_AMBER };
                        ui.label(RichText::new(driver_txt).color(driver_col).size(11.5));
                        ui.label(RichText::new(format!("IP Jaringan PC (Wi-Fi yang sama): {lan_ip}")).size(11.5).color(TEXT_MUTED));
                        if ios_devices.is_empty() {
                            ui.label(RichText::new("iPhone USB: Belum ada yang tercolok.").size(11.5).color(TEXT_MUTED));
                        } else {
                            ui.label(RichText::new(format!("iPhone USB Terdeteksi: {}", ios_devices.join(", "))).size(11.5).color(ACCENT_GREEN));
                        }
                        ui.add_space(6.0);

                        ui.label(RichText::new("1. Persiapan iPhone (Opsi A — Mirror Mode)").strong().color(ACCENT_CYAN));
                        ui.label("• Pastikan iTunes atau aplikasi 'Apple Devices' terpasang di Windows agar driver USB (usbmuxd) aktif.");
                        ui.label("• Colok kabel Lightning / USB-C ke PC -> ketuk 'Percayai Komputer Ini (Trust)' & masukkan passcode iPhone.");
                        ui.label("• Pastikan iPhone dan PC terhubung di jaringan Wi-Fi yang sama untuk AirPlay Screen Mirroring.");
                        ui.add_space(6.0);

                        ui.label(RichText::new("2. Cara Mirror Layar iPhone").strong().color(ACCENT_GREEN));
                        ui.label("• Pilih platform 'iPhone' pada dropdown kiri atas toolbar.");
                        ui.label("• Buka Control Center di iPhone (swipe dari kanan atas) -> ketuk 'Screen Mirroring' -> pilih receiver PC / AirPlay.");
                        ui.add_space(6.0);

                        ui.label(RichText::new("3. Catatan Penting Kontrol iOS").strong().color(ACCENT_AMBER));
                        ui.label("• Apple memblokir injeksi sentuhan langsung dari PC Windows pada iPhone non-jailbreak.");
                        ui.label("• Gunakan mode ini untuk mirroring layar + audio, sementara kontrol tetap langsung di layar iPhone atau melalui Bluetooth HID bridge.");
                    }
                }
            });
        });
    modal.open = open;
}
