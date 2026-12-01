#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adb;
mod config;
mod input;
mod ios;
mod media;
mod ui;
mod updater;
mod vision;

use adb::client::{AdbClient, AUDIO_PORT, CONTROL_PORT, VIDEO_PORT};
use config::manager::ProfileManager;
use config::profile::{KeymapProfile, MappingWidget};
use input::control_client::ControlClient;
use input::keymap_engine::{DirectTouchAction, KeymapEngine};
use input::raw_input::{read_raw_mouse_delta, register_raw_mouse, set_cursor_locked, vk_to_name};
use ios::{list_usb_devices, local_lan_ip, DevicePlatform};
use media::audio::run_audio_stream;
use media::d3d11::D3d11Context;
use media::decoder::{run_video_stream, DecodedFrame, WM_APP_NEW_FRAME};
use ui::key_hint_hud::draw_key_hint_hud;
use ui::keymap_editor::{draw_editor_canvas, draw_editor_panels, EditorState};
use ui::theme::{apply_gaming_theme, BG_DARK, TEXT_MUTED};
use ui::toolbar::{
    draw_about_modal, draw_sensitivity_modal, draw_top_toolbar, draw_tutorial_modal,
    draw_update_modal, draw_wireless_modal, TutorialModalState, UpdateModalState,
    WirelessModalState,
};
use updater::{check_for_update, has_update, load_update_config, VersionManifest};
use vision::smart_detector::{extract_edge_signature, SmartDetector};

use egui::{ColorImage, Event, Key, Modifiers, PointerButton, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_BACK, VK_CONTROL, VK_DELETE, VK_F11, VK_F12, VK_F2, VK_F3, VK_F5, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::*;

struct AppState {
    profile_mgr: ProfileManager,
    engine: KeymapEngine,
    smart_detector: SmartDetector,
    control: ControlClient,
    d3d: D3d11Context,
    egui_ctx: egui::Context,
    egui_events: Vec<Event>,
    video_tex: Option<TextureHandle>,
    video_size: (u32, u32),
    last_rgba: Vec<u8>,
    latest_frame: Arc<Mutex<Option<DecodedFrame>>>,
    connected_device: Arc<Mutex<Option<String>>>,
    available_devices: Arc<Mutex<Vec<String>>>,
    selected_device: Arc<Mutex<Option<String>>>,
    ios_devices: Arc<Mutex<Vec<String>>>,
    ios_usbmuxd_ok: Arc<AtomicBool>,
    platform: DevicePlatform,
    lan_ip: String,
    last_error: Arc<Mutex<Option<String>>>,
    audio_muted: Arc<AtomicBool>,
    audio_volume: f32,
    audio_volume_bits: Arc<AtomicU32>,
    phone_screen_on: bool,
    show_hud: bool,
    editor_mode: bool,
    editor_state: EditorState,
    wireless_modal: WirelessModalState,
    update_modal: UpdateModalState,
    tutorial_modal: TutorialModalState,
    startup_update: Arc<Mutex<Option<VersionManifest>>>,
    sens_modal_open: bool,
    about_modal_open: bool,
    fps_count: u32,
    fps_timer: Instant,
    current_fps: u32,
    pending_dx: i32,
    pending_dy: i32,
    last_mouse_flush: Instant,
    cursor_locked: bool,
    fullscreen: bool,
    saved_placement: WINDOWPLACEMENT,
    viewport_rect: Rect,
    start_time: Instant,
}

impl AppState {
    fn sync_cursor_lock(&mut self, hwnd: HWND) {
        let should_lock = self.engine.is_aim_mode() && !self.editor_mode;
        if self.cursor_locked != should_lock {
            self.cursor_locked = should_lock;
            set_cursor_locked(hwnd, should_lock);
        }
    }

    fn toggle_fullscreen(&mut self, hwnd: HWND) {
        unsafe {
            if !self.fullscreen {
                self.saved_placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
                let _ = GetWindowPlacement(hwnd, &mut self.saved_placement);
                let style = GetWindowLongW(hwnd, GWL_STYLE);
                SetWindowLongW(hwnd, GWL_STYLE, style & !(WS_OVERLAPPEDWINDOW.0 as i32));
                let sw = GetSystemMetrics(SM_CXSCREEN);
                let sh = GetSystemMetrics(SM_CYSCREEN);
                let _ = SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, sw, sh, SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
                self.fullscreen = true;
            } else {
                let style = GetWindowLongW(hwnd, GWL_STYLE);
                SetWindowLongW(hwnd, GWL_STYLE, style | (WS_OVERLAPPEDWINDOW.0 as i32));
                let _ = SetWindowPlacement(hwnd, &self.saved_placement);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED,
                );
                self.fullscreen = false;
            }
        }
    }

    fn render_frame(&mut self, hwnd: HWND) {
        if let Ok(mut guard) = self.latest_frame.lock() {
            if let Some(frame) = guard.take() {
                self.fps_count += 1;
                if self.fps_timer.elapsed() >= Duration::from_secs(1) {
                    self.current_fps = self.fps_count;
                    self.fps_count = 0;
                    self.fps_timer = Instant::now();
                }
                self.video_size = (frame.width, frame.height);
                let img = ColorImage::from_rgba_unmultiplied(
                    [frame.width as usize, frame.height as usize],
                    &frame.rgba,
                );
                self.last_rgba = frame.rgba;
                match &mut self.video_tex {
                    Some(tex) => tex.set(img, TextureOptions::LINEAR),
                    None => {
                        self.video_tex = Some(self.egui_ctx.load_texture(
                            "android_screen",
                            img,
                            TextureOptions::LINEAR,
                        ));
                    }
                }
            }
        }

        if let Some(target_id) = self.editor_state.capture_template_for.take() {
            if !self.last_rgba.is_empty() {
                if let Some(mut w) = self
                    .profile_mgr
                    .active
                    .mappings
                    .iter()
                    .find(|m| m.id() == target_id)
                    .cloned()
                {
                    let (nx, ny) = w.position();
                    if let Some(sig) =
                        extract_edge_signature(&self.last_rgba, self.video_size.0, self.video_size.1, nx, ny)
                    {
                        match w {
                            MappingWidget::Tap {
                                ref mut icon_template,
                                ..
                            }
                            | MappingWidget::LootList {
                                ref mut icon_template,
                                ..
                            } => {
                                *icon_template = Some(sig);
                                self.profile_mgr.update_widget(&target_id, w);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        if !self.editor_mode && !self.last_rgba.is_empty() {
            if self.smart_detector.update(
                &self.last_rgba,
                self.video_size.0,
                self.video_size.1,
                &self.profile_mgr.active.mappings,
            ) {
                self.engine
                    .set_active_contextual(self.smart_detector.active_ids().clone());
            }
        }

        let mut raw_input = egui::RawInput::default();
        raw_input.time = Some(self.start_time.elapsed().as_secs_f64());
        raw_input.screen_rect = Some(Rect::from_min_size(
            Pos2::ZERO,
            Vec2::new(self.d3d.width as f32, self.d3d.height as f32),
        ));
        raw_input.events = std::mem::take(&mut self.egui_events);

        let dev_label = self
            .connected_device
            .lock()
            .ok()
            .and_then(|g| g.clone());
        let avail_devs = self
            .available_devices
            .lock()
            .ok()
            .map(|g| g.clone())
            .unwrap_or_default();
        let ios_devs = self
            .ios_devices
            .lock()
            .ok()
            .map(|g| g.clone())
            .unwrap_or_default();
        let usbmuxd_ok = self.ios_usbmuxd_ok.load(Ordering::Relaxed);
        let startup_upd = self
            .startup_update
            .lock()
            .ok()
            .and_then(|g| g.clone());
        if self.update_modal.latest.is_none() {
            if let Some(ref m) = startup_upd {
                self.update_modal.status_msg = format!("Update tersedia: v{} ({})", m.version, m.notes);
                self.update_modal.latest = Some(m.clone());
            }
        }
        let update_available = startup_upd.is_some();
        let aim_mode = self.engine.is_aim_mode();
        let audio_muted = self.audio_muted.load(Ordering::Relaxed);

        let mut toolbar_actions = None;
        let mut editor_actions = None;
        let mut new_viewport = self.viewport_rect;

        let full_output = self.egui_ctx.run_ui(raw_input, |ui| {
            if !(self.fullscreen && aim_mode && !self.editor_mode) {
                toolbar_actions = Some(draw_top_toolbar(
                    ui,
                    self.platform,
                    dev_label.as_deref(),
                    &avail_devs,
                    &ios_devs,
                    self.current_fps,
                    aim_mode,
                    self.editor_mode,
                    self.show_hud,
                    audio_muted,
                    self.phone_screen_on,
                    self.fullscreen,
                    update_available,
                    &mut self.profile_mgr,
                ));
            }

            if self.editor_mode {
                editor_actions = Some(draw_editor_panels(
                    ui,
                    &mut self.profile_mgr,
                    &mut self.editor_state,
                ));
            }

            draw_wireless_modal(ui.ctx(), &mut self.wireless_modal);
            draw_update_modal(ui.ctx(), &mut self.update_modal);
            draw_sensitivity_modal(
                ui.ctx(),
                &mut self.sens_modal_open,
                &mut self.audio_volume,
                &mut self.profile_mgr,
            );
            self.audio_volume_bits
                .store(self.audio_volume.to_bits(), Ordering::Relaxed);
            draw_about_modal(ui.ctx(), &mut self.about_modal_open);
            draw_tutorial_modal(
                ui.ctx(),
                &mut self.tutorial_modal,
                usbmuxd_ok,
                &ios_devs,
                &self.lan_ip,
            );

            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(BG_DARK).inner_margin(0.0))
                .show(ui, |ui| {
                    let avail = ui.available_rect_before_wrap();
                    if let Some(ref tex) = self.video_tex {
                        let (vw, vh) = (self.video_size.0.max(1) as f32, self.video_size.1.max(1) as f32);
                        let src_aspect = vw / vh;
                        let dst_aspect = avail.width() / avail.height().max(1.0);
                        let draw_size = if dst_aspect > src_aspect {
                            Vec2::new(avail.height() * src_aspect, avail.height())
                        } else {
                            Vec2::new(avail.width(), avail.width() / src_aspect)
                        };
                        let vp = Rect::from_center_size(avail.center(), draw_size);
                        new_viewport = vp;
                        ui.painter().image(
                            tex.id(),
                            vp,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );

                        if self.editor_mode {
                            draw_editor_canvas(ui, vp, &mut self.profile_mgr, &mut self.editor_state);
                        } else if self.show_hud {
                            draw_key_hint_hud(
                                ui.painter(),
                                vp,
                                &self.profile_mgr.active,
                                self.smart_detector.active_ids(),
                            );
                        }
                    } else {
                        new_viewport = avail;
                        ui.centered_and_justified(|ui| {
                            let err_msg = self.last_error.lock().ok().and_then(|g| g.clone());
                            if let Some(err) = err_msg {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "AjwanPlay — Menunggu HP...\nError terakhir: {err}"
                                    ))
                                    .color(ui::theme::ACCENT_RED)
                                    .size(14.0),
                                );
                            } else if self.platform == DevicePlatform::IosMirror {
                                ui.label(
                                    egui::RichText::new(
                                        "Mode iPhone (iOS Mirror) aktif — Klik 'Tutorial' di toolbar untuk panduan Screen Mirroring & USB",
                                    )
                                    .color(TEXT_MUTED)
                                    .size(15.0),
                                );
                            } else {
                                ui.label(
                                    egui::RichText::new(
                                        "AjwanPlay — Hubungkan Android via USB (USB Debugging ON) atau klik 'Tutorial'",
                                    )
                                    .color(TEXT_MUTED)
                                    .size(16.0),
                                );
                            }
                        });
                    }
                });
        });

        self.viewport_rect = new_viewport;
        self.d3d.render_egui(&self.egui_ctx, full_output);

        if let Some(act) = toolbar_actions {
            if act.toggle_editor {
                self.editor_mode = !self.editor_mode;
                if !self.editor_mode {
                    let _ = self.profile_mgr.save_active();
                }
                self.sync_cursor_lock(hwnd);
            }
            if act.toggle_hud {
                self.show_hud = !self.show_hud;
            }
            if act.toggle_audio {
                let prev = self.audio_muted.load(Ordering::Relaxed);
                self.audio_muted.store(!prev, Ordering::Relaxed);
            }
            if act.toggle_phone_screen {
                self.phone_screen_on = !self.phone_screen_on;
                self.control.send_screen_power(self.phone_screen_on);
            }
            if act.toggle_fullscreen {
                self.toggle_fullscreen(hwnd);
            }
            if act.toggle_aim_mode {
                let pkts = self
                    .engine
                    .set_aim_mode(!self.engine.is_aim_mode(), &self.profile_mgr.active);
                self.control.send_touch_batch(&pkts);
                self.sync_cursor_lock(hwnd);
            }
            if act.open_wireless_modal {
                self.wireless_modal.open = !self.wireless_modal.open;
            }
            if act.open_update_modal {
                self.update_modal.open = !self.update_modal.open;
            }
            if act.open_sens_modal {
                self.sens_modal_open = !self.sens_modal_open;
            }
            if act.open_about_modal {
                self.about_modal_open = !self.about_modal_open;
            }
            if act.open_tutorial_modal {
                self.tutorial_modal.open = !self.tutorial_modal.open;
            }
            if let Some(plat) = act.switch_platform {
                self.platform = plat;
            }
            if let Some(dev) = act.select_device {
                if let Ok(mut g) = self.selected_device.lock() {
                    *g = Some(dev);
                }
            }
            if act.take_screenshot && !self.last_rgba.is_empty() {
                let _ = save_screenshot_png(self.video_size.0, self.video_size.1, &self.last_rgba);
            }
        }

        if let Some(ed) = editor_actions {
            if ed.close_and_save {
                let _ = self.profile_mgr.save_active();
                self.editor_mode = false;
                self.editor_state.awaiting_rebind_id = None;
                self.sync_cursor_lock(hwnd);
            } else if ed.cancel_changes {
                let _ = self.profile_mgr.reload_active();
                self.editor_mode = false;
                self.editor_state.awaiting_rebind_id = None;
                self.sync_cursor_lock(hwnd);
            } else if ed.export_profile {
                if let Some(path) = pick_json_file_dialog(true, &self.profile_mgr.active.profile_name) {
                    match self.profile_mgr.active.save_to_file(&path) {
                        Ok(()) => self.editor_state.status_msg = format!("Export OK: {}", path.display()),
                        Err(e) => self.editor_state.status_msg = e,
                    }
                }
            } else if ed.import_profile {
                if let Some(path) = pick_json_file_dialog(false, "profile") {
                    match KeymapProfile::load_from_file(&path) {
                        Ok(prof) => {
                            self.profile_mgr.active = prof;
                            let _ = self.profile_mgr.save_active();
                            self.editor_state.status_msg = format!("Import OK: {}", path.display());
                        }
                        Err(e) => self.editor_state.status_msg = e,
                    }
                }
            }
        }
    }
}

fn pick_json_file_dialog(save: bool, default_name: &str) -> Option<PathBuf> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let safe_name: String = default_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let script = if save {
        format!(
            "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.SaveFileDialog; $d.Filter = 'JSON (*.json)|*.json'; $d.FileName = '{safe_name}.json'; if ($d.ShowDialog() -eq 'OK') {{ $d.FileName }}"
        )
    } else {
        "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Filter = 'JSON (*.json)|*.json'; if ($d.ShowDialog() -eq 'OK') { $d.FileName }".to_string()
    };
    let out = Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-STA", "-Command", &script])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(PathBuf::from(s))
    }
}

fn resolve_repo_path(rel: &str) -> Option<PathBuf> {
    let mut bases = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        bases.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            bases.push(dir.to_path_buf());
        }
    }
    for base in bases {
        let mut cur = base;
        for _ in 0..5 {
            let candidate = cur.join(rel);
            if candidate.exists() {
                return Some(candidate);
            }
            if !cur.pop() {
                break;
            }
        }
    }
    None
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let adb_cli = AdbClient::discover();
    if args.len() >= 4 && args[1] == "--pair" {
        if let Ok(msg) = adb_cli.pair_wireless(&args[2], &args[3]) {
            println!("{msg}");
        }
    } else if args.len() >= 3 && args[1] == "--connect" {
        if let Ok(msg) = adb_cli.connect_wireless(&args[2]) {
            println!("{msg}");
        }
    }

    let default_profile = resolve_repo_path("profiles/pubg_mobile_default.json")
        .expect("Failed to locate profiles/pubg_mobile_default.json");
    let profiles_dir = default_profile.parent().unwrap().to_path_buf();
    let profile_mgr = ProfileManager::new(&profiles_dir, &default_profile)
        .expect("Failed to load profiles/pubg_mobile_default.json");

    let control = ControlClient::new();
    let latest_frame = Arc::new(Mutex::new(None::<DecodedFrame>));
    let connected_device = Arc::new(Mutex::new(None::<String>));
    let available_devices = Arc::new(Mutex::new(Vec::<String>::new()));
    let selected_device = Arc::new(Mutex::new(None::<String>));
    let ios_devices = Arc::new(Mutex::new(Vec::<String>::new()));
    let ios_usbmuxd_ok = Arc::new(AtomicBool::new(false));
    let last_error = Arc::new(Mutex::new(None::<String>));
    let audio_muted = Arc::new(AtomicBool::new(false));
    let audio_volume_bits = Arc::new(AtomicU32::new(1.0f32.to_bits()));
    let startup_update = Arc::new(Mutex::new(None::<VersionManifest>));
    let update_cfg = load_update_config();
    let lan_ip = local_lan_ip();

    if update_cfg.auto_check_update {
        let cfg_clone = update_cfg.clone();
        let upd_slot = startup_update.clone();
        std::thread::spawn(move || {
            if let Ok(m) = check_for_update(&cfg_clone.update_url) {
                if has_update(&m, &cfg_clone) {
                    if let Ok(mut g) = upd_slot.lock() {
                        *g = Some(m);
                    }
                }
            }
        });
    }

    unsafe {
        let hinstance = GetModuleHandleW(None).unwrap();
        let class_name = w!("PCREMOTEANDRO_WND");
        let icon = LoadIconW(Some(hinstance.into()), PCWSTR(1 as *const u16))
            .unwrap_or_else(|_| LoadIconW(None, IDI_APPLICATION).unwrap());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            hIcon: icon,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap(),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class_name,
            w!("AjwanPlay - Android Game Mirroring & Smart Keymapper (by ajwan1401)"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1440,
            720,
            None,
            None,
            Some(hinstance.into()),
            None,
        )
        .expect("Failed to create window");

        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let d3d = D3d11Context::new(hwnd, (rc.right - rc.left) as u32, (rc.bottom - rc.top) as u32)
            .expect("Failed to initialize Direct3D 11");
        let egui_ctx = egui::Context::default();
        apply_gaming_theme(&egui_ctx);

        let state = Box::new(AppState {
            profile_mgr,
            engine: KeymapEngine::new(),
            smart_detector: SmartDetector::new(),
            control: control.clone(),
            d3d,
            egui_ctx,
            egui_events: Vec::new(),
            video_tex: None,
            video_size: (1600, 720),
            last_rgba: Vec::new(),
            latest_frame: latest_frame.clone(),
            connected_device: connected_device.clone(),
            available_devices: available_devices.clone(),
            selected_device: selected_device.clone(),
            ios_devices: ios_devices.clone(),
            ios_usbmuxd_ok: ios_usbmuxd_ok.clone(),
            platform: DevicePlatform::Android,
            lan_ip,
            last_error: last_error.clone(),
            audio_muted: audio_muted.clone(),
            audio_volume: 1.0,
            audio_volume_bits: audio_volume_bits.clone(),
            phone_screen_on: true,
            show_hud: true,
            editor_mode: false,
            editor_state: EditorState::default(),
            wireless_modal: WirelessModalState {
                open: false,
                ip_port: update_cfg.last_wireless_ip.clone(),
                pair_code: String::new(),
                status_msg: String::new(),
            },
            update_modal: UpdateModalState {
                open: false,
                config: update_cfg,
                latest: None,
                status_msg: String::new(),
                is_error: false,
            },
            tutorial_modal: TutorialModalState::default(),
            startup_update,
            sens_modal_open: false,
            about_modal_open: false,
            fps_count: 0,
            fps_timer: Instant::now(),
            current_fps: 0,
            pending_dx: 0,
            pending_dy: 0,
            last_mouse_flush: Instant::now(),
            cursor_locked: false,
            fullscreen: false,
            saved_placement: WINDOWPLACEMENT::default(),
            viewport_rect: Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 720.0)),
            start_time: Instant::now(),
        });
        let state_ptr = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

        let _ = register_raw_mouse(hwnd);
        let hwnd_raw = hwnd.0 as isize;

        // Background ADB & streaming connector (+ iOS USB polling)
        let ctrl_bg = control;
        let audio_muted_bg = audio_muted;
        let audio_vol_bg = audio_volume_bits;
        let frame_slot_bg = latest_frame;
        let dev_slot_bg = connected_device;
        let avail_slot_bg = available_devices;
        let sel_slot_bg = selected_device;
        let ios_slot_bg = ios_devices;
        let ios_ok_bg = ios_usbmuxd_ok;
        let err_slot_bg = last_error;
        std::thread::spawn(move || {
            let adb = AdbClient::discover();
            let agent_path = resolve_repo_path("android-agent/build/agent.jar");
            if agent_path.is_none() {
                eprintln!("[PCREMOTEANDRO] agent.jar not found!");
            }

            loop {
                let (mux_ok, ios_list) = list_usb_devices();
                ios_ok_bg.store(mux_ok, Ordering::Relaxed);
                if let Ok(mut g) = ios_slot_bg.lock() {
                    *g = ios_list.into_iter().map(|d| d.udid).collect();
                }

                if let Ok(devices) = adb.list_devices() {
                    let online: Vec<String> = devices
                        .into_iter()
                        .filter(|d| d.state == "device")
                        .map(|d| d.serial)
                        .collect();
                    if let Ok(mut g) = avail_slot_bg.lock() {
                        *g = online.clone();
                    }
                    let preferred = sel_slot_bg.lock().ok().and_then(|g| g.clone());
                    let chosen = preferred
                        .filter(|s| online.contains(s))
                        .or_else(|| online.into_iter().next());

                    if let Some(serial) = chosen {
                        if let Some(ref jar) = agent_path {
                            if let Ok(mut g) = dev_slot_bg.lock() {
                                *g = Some(serial.clone());
                            }
                            if let Ok(mut child) =
                                adb.push_and_launch_agent(&serial, jar, 1600, 720, 60, 10_000_000)
                            {
                                if let Some(stdout) = child.stdout.take() {
                                    use std::io::{BufRead, BufReader};
                                    let mut reader = BufReader::new(stdout);
                                    let mut line = String::new();
                                    let _ = reader.read_line(&mut line);
                                    std::thread::spawn(move || {
                                        for l in reader.lines().map_while(Result::ok) {
                                            println!("[Android] {l}");
                                        }
                                    });
                                } else {
                                    std::thread::sleep(Duration::from_millis(1200));
                                }

                                std::thread::sleep(Duration::from_millis(300));
                                let _ = ctrl_bg.connect(&format!("127.0.0.1:{CONTROL_PORT}"));
                                let muted_flag = audio_muted_bg.clone();
                                let vol_bits = audio_vol_bg.clone();
                                std::thread::spawn(move || {
                                    let _ = run_audio_stream(
                                        format!("127.0.0.1:{AUDIO_PORT}"),
                                        muted_flag,
                                        vol_bits,
                                    );
                                });
                                for attempt in 0..8 {
                                    match run_video_stream(
                                        format!("127.0.0.1:{VIDEO_PORT}"),
                                        frame_slot_bg.clone(),
                                        hwnd_raw,
                                    ) {
                                        Ok(()) => {
                                            if let Ok(mut eg) = err_slot_bg.lock() {
                                                *eg = None;
                                            }
                                            break;
                                        }
                                        Err(e) if attempt < 7 && e.contains("header") => {
                                            std::thread::sleep(Duration::from_millis(250));
                                        }
                                        Err(e) => {
                                            if let Ok(mut eg) = err_slot_bg.lock() {
                                                *eg = Some(e.clone());
                                            }
                                            log_error_file(&e);
                                            break;
                                        }
                                    }
                                }
                                ctrl_bg.disconnect();
                                let _ = child.kill();
                            }
                            if let Ok(mut g) = dev_slot_bg.lock() {
                                *g = None;
                            }
                        }
                    }
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });

        SetTimer(Some(hwnd), 1, 8, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        drop(Box::from_raw(state_ptr));
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    match msg {
        WM_SIZE => {
            let w = (lparam.0 & 0xFFFF) as u32;
            let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
            state.d3d.resize(w, h);
            state.render_frame(hwnd);
            LRESULT(0)
        }
        WM_APP_NEW_FRAME | WM_TIMER => {
            if state.engine.is_aim_mode()
                && !state.editor_mode
                && (state.pending_dx != 0 || state.pending_dy != 0)
                && state.last_mouse_flush.elapsed() >= Duration::from_millis(6)
            {
                let dx = std::mem::take(&mut state.pending_dx);
                let dy = std::mem::take(&mut state.pending_dy);
                state.last_mouse_flush = Instant::now();
                let pkts = state.engine.on_mouse_move_raw(
                    dx,
                    dy,
                    state.viewport_rect.width().max(1.0),
                    state.viewport_rect.height().max(1.0),
                    &state.profile_mgr.active,
                );
                state.control.send_touch_batch(&pkts);
            }
            state.render_frame(hwnd);
            LRESULT(0)
        }
        WM_INPUT => {
            if state.engine.is_aim_mode() && !state.editor_mode {
                if let Some((dx, dy)) = read_raw_mouse_delta(lparam.0) {
                    state.pending_dx += dx;
                    state.pending_dy += dy;
                    if state.last_mouse_flush.elapsed() >= Duration::from_millis(7) {
                        let fdx = std::mem::take(&mut state.pending_dx);
                        let fdy = std::mem::take(&mut state.pending_dy);
                        state.last_mouse_flush = Instant::now();
                        let pkts = state.engine.on_mouse_move_raw(
                            fdx,
                            fdy,
                            state.viewport_rect.width().max(1.0),
                            state.viewport_rect.height().max(1.0),
                            &state.profile_mgr.active,
                        );
                        state.control.send_touch_batch(&pkts);
                    }
                }
            }
            LRESULT(0)
        }
        WM_CHAR => {
            if state.editor_mode && state.editor_state.awaiting_rebind_id.is_none() {
                if let Some(ch) = char::from_u32(wparam.0 as u32) {
                    if !ch.is_control() {
                        state.egui_events.push(Event::Text(ch.to_string()));
                    }
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = wparam.0 as u16;
            if vk == VK_F2.0 {
                state.show_hud = !state.show_hud;
                return LRESULT(0);
            }
            if vk == VK_F3.0 {
                state.phone_screen_on = !state.phone_screen_on;
                state.control.send_screen_power(state.phone_screen_on);
                return LRESULT(0);
            }
            if vk == VK_F5.0 {
                let prev = state.audio_muted.load(Ordering::Relaxed);
                state.audio_muted.store(!prev, Ordering::Relaxed);
                return LRESULT(0);
            }
            if vk == VK_F11.0 {
                state.toggle_fullscreen(hwnd);
                return LRESULT(0);
            }
            if vk == VK_F12.0 {
                state.editor_mode = !state.editor_mode;
                if !state.editor_mode {
                    let _ = state.profile_mgr.save_active();
                    state.editor_state.awaiting_rebind_id = None;
                }
                state.sync_cursor_lock(hwnd);
                return LRESULT(0);
            }

            if state.editor_mode {
                if vk == windows::Win32::UI::Input::KeyboardAndMouse::VK_F4.0
                    || vk == windows::Win32::UI::Input::KeyboardAndMouse::VK_TAB.0
                {
                    let alt_down = (GetKeyState(windows::Win32::UI::Input::KeyboardAndMouse::VK_MENU.0 as i32)
                        & (0x8000u16 as i16))
                        != 0;
                    if alt_down {
                        return DefWindowProcW(hwnd, msg, wparam, lparam);
                    }
                }
                if let Some(target_id) = state.editor_state.awaiting_rebind_id.clone() {
                    if let Some(key_name) = vk_to_name(vk) {
                        apply_rebind(&mut state.profile_mgr, &target_id, key_name);
                        state.editor_state.awaiting_rebind_id = None;
                        return LRESULT(0);
                    }
                }

                let ctrl_down = (GetKeyState(VK_CONTROL.0 as i32) & (0x8000u16 as i16)) != 0;
                if ctrl_down && vk == b'Z' as u16 {
                    state.profile_mgr.undo();
                    return LRESULT(0);
                }
                if ctrl_down && vk == b'Y' as u16 {
                    state.profile_mgr.redo();
                    return LRESULT(0);
                }
                if ctrl_down && vk == b'D' as u16 {
                    if let Some(ref sel) = state.editor_state.selected_id.clone() {
                        if let Some(new_id) = state.profile_mgr.duplicate_widget(sel) {
                            state.editor_state.selected_id = Some(new_id);
                        }
                    }
                    return LRESULT(0);
                }
                if vk == VK_DELETE.0 && !state.egui_ctx.egui_wants_keyboard_input() {
                    if let Some(ref sel) = state.editor_state.selected_id.clone() {
                        if state.profile_mgr.remove_widget(sel) {
                            state.editor_state.selected_id = None;
                        }
                    }
                    return LRESULT(0);
                }
                if vk == VK_BACK.0 {
                    state.egui_events.push(Event::Key {
                        key: Key::Backspace,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    });
                } else if vk == VK_RETURN.0 {
                    state.egui_events.push(Event::Key {
                        key: Key::Enter,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    });
                }
                return LRESULT(0);
            }

            if let Some(key_name) = vk_to_name(vk) {
                let pkts = state.engine.on_key_event(&key_name, true, &state.profile_mgr.active);
                state.control.send_touch_batch(&pkts);
                state.sync_cursor_lock(hwnd);
            }
            LRESULT(0)
        }
        WM_KEYUP | WM_SYSKEYUP => {
            let vk = wparam.0 as u16;
            if !state.editor_mode {
                if let Some(key_name) = vk_to_name(vk) {
                    let pkts = state.engine.on_key_event(&key_name, false, &state.profile_mgr.active);
                    state.control.send_touch_batch(&pkts);
                    state.sync_cursor_lock(hwnd);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let (mx, my) = client_pos(lparam.0);
            if !state.engine.is_aim_mode() || state.editor_mode {
                state.egui_events.push(Event::PointerMoved(Pos2::new(mx, my)));
            }
            if !state.editor_mode && !state.engine.is_aim_mode() {
                if let Some((nx, ny)) = to_viewport_norm(mx, my, state.viewport_rect) {
                    let pkts = state.engine.on_direct_touch(DirectTouchAction::Move, nx, ny);
                    state.control.send_touch_batch(&pkts);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let (mx, my) = client_pos(lparam.0);
            if state.editor_mode {
                if let Some(target_id) = state.editor_state.awaiting_rebind_id.clone() {
                    apply_rebind(&mut state.profile_mgr, &target_id, "MOUSE_LEFT".to_string());
                    state.editor_state.awaiting_rebind_id = None;
                    return LRESULT(0);
                }
                state.egui_events.push(Event::PointerButton {
                    pos: Pos2::new(mx, my),
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                });
            } else if state.engine.is_aim_mode() {
                let pkts = state.engine.on_key_event("MOUSE_LEFT", true, &state.profile_mgr.active);
                state.control.send_touch_batch(&pkts);
            } else {
                state.egui_events.push(Event::PointerButton {
                    pos: Pos2::new(mx, my),
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                });
                if !state.wireless_modal.open
                    && !state.update_modal.open
                    && !state.sens_modal_open
                    && !state.about_modal_open
                {
                    if let Some((nx, ny)) = to_viewport_norm(mx, my, state.viewport_rect) {
                        let pkts = state.engine.on_direct_touch(DirectTouchAction::Down, nx, ny);
                        state.control.send_touch_batch(&pkts);
                    }
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (mx, my) = client_pos(lparam.0);
            if state.editor_mode || !state.engine.is_aim_mode() {
                state.egui_events.push(Event::PointerButton {
                    pos: Pos2::new(mx, my),
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                });
            }
            if !state.editor_mode && state.engine.is_aim_mode() {
                let pkts = state.engine.on_key_event("MOUSE_LEFT", false, &state.profile_mgr.active);
                state.control.send_touch_batch(&pkts);
            } else if !state.editor_mode {
                if let Some((nx, ny)) = to_viewport_norm(mx, my, state.viewport_rect) {
                    let pkts = state.engine.on_direct_touch(DirectTouchAction::Up, nx, ny);
                    state.control.send_touch_batch(&pkts);
                }
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            let (mx, my) = client_pos(lparam.0);
            if state.editor_mode {
                if let Some(target_id) = state.editor_state.awaiting_rebind_id.clone() {
                    apply_rebind(&mut state.profile_mgr, &target_id, "MOUSE_RIGHT".to_string());
                    state.editor_state.awaiting_rebind_id = None;
                    return LRESULT(0);
                }
                state.egui_events.push(Event::PointerButton {
                    pos: Pos2::new(mx, my),
                    button: PointerButton::Secondary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                });
            } else if state.engine.is_aim_mode() {
                let pkts = state.engine.on_key_event("MOUSE_RIGHT", true, &state.profile_mgr.active);
                state.control.send_touch_batch(&pkts);
            }
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let (mx, my) = client_pos(lparam.0);
            if state.editor_mode {
                state.egui_events.push(Event::PointerButton {
                    pos: Pos2::new(mx, my),
                    button: PointerButton::Secondary,
                    pressed: false,
                    modifiers: Modifiers::NONE,
                });
            } else if state.engine.is_aim_mode() {
                let pkts = state.engine.on_key_event("MOUSE_RIGHT", false, &state.profile_mgr.active);
                state.control.send_touch_batch(&pkts);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if !state.editor_mode {
                let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
                if state.engine.is_aim_mode() {
                    let pkts = state.engine.on_aim_scroll_loot(delta, &state.profile_mgr.active);
                    state.control.send_swipe_sequence(pkts);
                } else {
                    let mut pt = windows::Win32::Foundation::POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    let _ = windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut pt);
                    if let Some((nx, ny)) = to_viewport_norm(pt.x as f32, pt.y as f32, state.viewport_rect) {
                        let pkts = state.engine.on_scroll_swipe(delta, nx, ny, &state.profile_mgr.active);
                        state.control.send_swipe_sequence(pkts);
                    }
                }
            }
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            let pkts = state.engine.panic_release(&state.profile_mgr.active);
            state.control.send_touch_batch(&pkts);
            state.sync_cursor_lock(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            let pkts = state.engine.panic_release(&state.profile_mgr.active);
            state.control.send_touch_batch(&pkts);
            set_cursor_locked(hwnd, false);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn client_pos(lparam: isize) -> (f32, f32) {
    let mx = (lparam & 0xFFFF) as i16 as f32;
    let my = ((lparam >> 16) & 0xFFFF) as i16 as f32;
    (mx, my)
}

fn to_viewport_norm(mx: f32, my: f32, vp: Rect) -> Option<(f32, f32)> {
    if !vp.contains(Pos2::new(mx, my)) || vp.width() <= 0.0 || vp.height() <= 0.0 {
        return None;
    }
    let nx = ((mx - vp.min.x) / vp.width()).clamp(0.0, 1.0);
    let ny = ((my - vp.min.y) / vp.height()).clamp(0.0, 1.0);
    Some((nx, ny))
}

fn apply_rebind(profile_mgr: &mut ProfileManager, target_id: &str, new_key: String) {
    if target_id == "__aim_toggle__" {
        profile_mgr.active.settings.aim_toggle_key = new_key;
        return;
    }
    if let Some(mut w) = profile_mgr
        .active
        .mappings
        .iter()
        .find(|m| m.id() == target_id)
        .cloned()
    {
        match &mut w {
            MappingWidget::Tap { key, .. } | MappingWidget::FreeLook { key, .. } => {
                *key = new_key;
            }
            _ => {}
        }
        profile_mgr.update_widget(target_id, w);
    }
}

fn save_screenshot_png(width: u32, height: u32, rgba: &[u8]) -> Result<PathBuf, String> {
    if width == 0 || height == 0 || rgba.len() < (width as usize) * (height as usize) * 4 {
        return Err("Invalid frame buffer for screenshot".to_string());
    }
    let dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("screenshots")))
        .unwrap_or_else(|| PathBuf::from("screenshots"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("Create dir failed: {e}"))?;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("shot_{ts}.png"));
    let file = std::fs::File::create(&path).map_err(|e| format!("File create failed: {e}"))?;
    let w = std::io::BufWriter::new(file);
    let mut encoder = png::Encoder::new(w, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| format!("PNG header failed: {e}"))?;
    writer
        .write_image_data(rgba)
        .map_err(|e| format!("PNG write failed: {e}"))?;
    Ok(path)
}

fn log_error_file(msg: &str) {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let log_path = dir.join("pcremoteandro_error.log");
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(log_path) {
                use std::io::Write;
                let _ = writeln!(f, "{msg}");
            }
        }
    }
}
