# Product Requirements Document (PRD)
## Nama Proyek: **PCREMOTEANDRO** (Android-to-PC Low-Latency Game Mirroring & Keymapper)

**Versi Dokumen:** 1.0  
**Tanggal:** 1 Desember 2026  
**Status:** Draft Final  
**Target Platform:** Host PC (Windows 10/11 x64) & Target Device (Android 10–15+, Non-Root)

---

## 1. Ringkasan Eksekutif & Visi Produk

### 1.1 Latar Belakang
Bermain game mobile kompetitif seperti **PUBG Mobile** di layar smartphone memiliki keterbatasan ergonomis dan presisi (layar kecil, jari menutupi pandangan, kontrol sentuh multi-jari yang melelahkan). Di sisi lain, penggunaan emulator Android di PC sering kali menghadapi masalah performa berat, kebutuhan spesifikasi tinggi, serta pemisahan *matchmaking* (deteksi emulator) atau risiko keamanan akun.

### 1.2 Visi Produk
**PCREMOTEANDRO** adalah aplikasi desktop ringan untuk Windows yang melakukan *screen mirroring* layar Android ke PC dengan latensi ultra-rendah, sekaligus menerjemahkan input **Mouse & Keyboard PC** menjadi **Multi-Touch Input Injection** secara *real-time* ke perangkat Android **tanpa memerlukan akses Root** dan **tanpa memodifikasi file APK/memori game**.

### 1.3 Nilai Utama (Value Proposition)
1. **Performa Native Android:** Game tetap berjalan di hardware Android asli, PC hanya bertugas melakukan *hardware-accelerated decoding* dan pengiriman input.
2. **Kontrol Presisi PC (FPS-Grade):** Dukungan penuh untuk *raw mouse delta* (Mouse-Look/Aiming tanpa akselerasi OS), pergerakan `WASD`, `Peek (Q/E)`, `Looting` dengan kursor bebas, dan aksi simultan multi-touch.
3. **Zero Game Modification:** Tidak menyentuh file instalasi atau memori game, menjaga integritas sistem Android.
4. **Hemat Baterai & Anti-Overheat:** Layar fisik Android dapat dimatikan (*screen-off mirroring*) selama sesi bermain di PC.

---

## 2. Target Pengguna & Persona

| Persona | Deskripsi | Kebutuhan Utama |
| :--- | :--- | :--- |
| **Competitive Mobile Gamer** | Pemain PUBG Mobile / FPS mobile yang ingin kontrol mouse & keyboard dengan respons instan. | Latensi < 35ms, aim mouse presisi tanpa patah, multi-touch stabil (`WASD` + `Aim` + `Shoot` bersamaan). |
| **Casual Gamer / Ergonomic User** | Pemain yang lelah menatap layar kecil dan ingin bermain di monitor besar. | Setup mudah (plug & play USB), preset PUBG siap pakai, audio masuk ke headset PC. |
| **Streamer / Content Creator** | Kreator konten mobile gaming yang merekam gameplay via OBS di PC. | Video bersih (overlay keybind bisa disembunyikan di capture/toggle), FPS stabil 60/90/120fps, audio jernih. |

---

## 3. Ruang Lingkup Produk (Scope)

### 3.1 In-Scope (Versi 1.0)
- **Koneksi:** USB (ADB) sebagai jalur utama ultra-low latency, serta Wireless ADB (Wi-Fi 5GHz/6) sebagai opsi sekunder.
- **Video Mirroring:** Streaming H.264/H.265 dengan *hardware encoding* (Android `MediaCodec`) dan *hardware decoding* (PC DXVA2/D3D11/FFmpeg).
- **Audio Forwarding:** Penangkapan audio internal Android (Android 11+ via `AudioPlaybackCapture` / protokol audio ADB) ke output audio PC dengan sinkronisasi latensi rendah.
- **Keymapping Engine:**
  - Single Tap / Hold Key
  - 8-Way D-Pad / Joystick (`WASD` + modifier Walk/Sprint)
  - FPS Mouse-Look / Camera Aiming (*Cursor Lock* + *Seamless Touch Recentering*)
  - Mode Switcher (*Combat Aim Mode* vs *Free Cursor Mode* untuk looting/map/tas)
  - Free-Look (`Alt` + Mouse pada ikon mata PUBG)
  - Multi-touch pointer management (hingga 10 pointer simultan)
  - Mouse Wheel (ganti senjata / zoom map / scroll loot)
- **UI & Overlay:**
  - Visual Keymap Editor (*drag-and-drop* di atas live preview game)
  - Translucent Key-Hint HUD (dapat diatur opasitas atau disembunyikan)
  - Preset bawaan khusus **PUBG Mobile** (serta kemampuan ekspor/impor profil JSON).
- **Device Utilities:** Screen-off saat mirroring, Stay Awake, Screenshot, dan Recording lokal.

### 3.2 Out-of-Scope (Untuk Versi Awal)
- Dukungan iOS / iPadOS.
- Dukungan Linux / macOS (fokus Windows 10/11 untuk v1.0).
- Koneksi jarak jauh via internet publik (fokus lokal USB & LAN).
- Fitur otomatisasi ilegal (aimbot, auto-recoil berbasis pembacaan layar/AI, memory hacking).

---

## 4. Arsitektur Sistem & Rekomendasi Tech Stack

### 4.1 Arsitektur High-Level
Sistem terbagi menjadi dua komponen yang berkomunikasi melalui socket TCP/ADB (`adb forward` / `adb reverse`) dengan protokol biner custom ber-overhead minimal:

```text
+-----------------------------------+          USB / Wi-Fi (ADB)         +-----------------------------------+
|         ANDROID DEVICE            | <================================> |            WINDOWS PC             |
|-----------------------------------|                                    |-----------------------------------|
| 1. Display Capture (SurfaceControl|  --- Video Stream (H.264/H.265) -> | 1. Video Decoder (D3D11 / FFmpeg) |
|    + MediaCodec H/W Encoder)      |                                    | 2. Audio Player (Opus -> WASAPI)  |
| 2. Audio Capture (AudioRecord /   |  --- Audio Stream (Opus) --------> | 3. Raw Input Hook (Mouse/Key)     |
|    AudioPlaybackCapture)          |                                    | 4. Keymap & Multi-Touch Engine    |
| 3. Input Injector (InputManager / |  <-- Control Packet (Touch/Key) -- | 5. Renderer + Visual Overlay UI   |
|    Virtual Touchscreen / UHID)    |                                    |                                   |
+-----------------------------------+                                    +-----------------------------------+
```

### 4.2 Rekomendasi Tech Stack
1. **Android Agent (Device-Side):**
   - Dijalankan sebagai proses ringan via `app_process` melalui ADB (konsep arsitektur *scrcpy-server*), sehingga **tidak wajib install APK** secara permanen dan **tidak butuh Root**.
   - Bahasa: Java / Kotlin (Android Framework APIs: `MediaCodec`, `InputManager`, `AudioRecord`).
2. **PC Client Core (Host-Side):**
   - **Backend/Engine:** Rust atau C++ (untuk performa tinggi, manajemen memori aman, dan akses langsung ke Windows API).
   - **Video Rendering & Windowing:** SDL2 / Direct3D 11 + FFmpeg (`libavcodec` dengan `d3d11va` / `dxva2` / `nvdec`).
   - **Audio Playback:** `libopus` + Windows WASAPI (shared/exclusive low-latency mode).
   - **Input Capture:** Windows **Raw Input API (`WM_INPUT`)** untuk menangkap pergerakan mouse mentah (*raw delta* tanpa akselerasi/smoothing Windows) dan `WH_KEYBOARD_LL` / SDL keyboard events.
   - **UI & Keymap Overlay:** Dear ImGui (terintegrasi langsung di pipeline D3D11 tanpa overhead browser) atau Tauri/WebView2 transparan di atas viewport. *Rekomendasi utama: Direct3D 11 + Dear ImGui untuk latensi terendah.*

---

## 5. Kebutuhan Fungsional (Functional Requirements)

### FR-1: Koneksi & Manajemen Perangkat
- **FR-1.1 Auto-Discovery:** Mendeteksi otomatis perangkat Android yang terhubung via USB dengan USB Debugging aktif.
- **FR-1.2 Wireless Pairing:** Mendukung koneksi Wireless ADB (`adb pair` Android 11+ via IP:Port/Pairing Code dan `adb connect`).
- **FR-1.3 Konfigurasi Stream:** Pengguna dapat mengatur:
  - Resolusi maksimal (Native, 1080p, 720p).
  - Target FPS (60, 90, 120 FPS — menyesuaikan refresh rate layar HP).
  - Bitrate video (4 Mbps – 32 Mbps, default 16 Mbps untuk USB).
  - Codec video (H.264 untuk latensi terendah, H.265/HEVC untuk efisiensi bandwidth Wi-Fi).
- **FR-1.4 Power & Display Control:** Opsi mematikan layar fisik HP (`DisplayPowerMode: OFF`) selama mirroring dan mencegah HP sleep (`Stay Awake`).

### FR-2: Video Mirroring & Rendering
- **FR-2.1 Hardware Decoding:** Wajib menggunakan akselerasi GPU PC (DXVA2/D3D11VA/NVDEC) dengan fallback software decoding jika GPU tidak mendukung.
- **FR-2.2 Dynamic Orientation:** Otomatis menyesuaikan orientasi layar PC saat PUBG Mobile berpindah dari Portrait (loading/lobby tertentu) ke Landscape.
- **FR-2.3 Display Modes:** Mendukung mode Windowed, Borderless Fullscreen (`F11`), dan Aspect Ratio Lock (dengan letterbox hitam agar koordinat keybind tidak meleset).

### FR-3: Audio Forwarding
- **FR-3.1 Internal Audio Capture:** Menangkap audio game dari Android (Android 11+) dan mengirimkannya ke perangkat audio default PC menggunakan codec Opus.
- **FR-3.2 Audio Controls:** Slider volume independen dan tombol mute cepat di toolbar/shortcut.
- **FR-3.3 Sinkronisasi:** Buffer audio adaptif agar langkah kaki/tembakan di PUBG Mobile sinkron dengan visual (< 40ms offset).

### FR-4: Keymapping & Multi-Touch Engine (Core Feature)
Semua koordinat disimpan dalam nilai ternormalisasi `(0.000 - 1.000)` relatif terhadap resolusi layar game agar profil tetap akurat meski resolusi stream diubah.

- **FR-4.1 Manajemen Multi-Touch (`pointerId` Pool):**
  - Engine mengalokasikan ID pointer unik (`0` hingga `9`) untuk setiap aksi yang aktif secara bersamaan.
  - Setiap perubahan status tombol mengirimkan event Android `MotionEvent` yang tepat (`ACTION_DOWN`, `ACTION_POINTER_DOWN`, `ACTION_MOVE`, `ACTION_POINTER_UP`, `ACTION_UP`).
  - *Contoh skenario PUBG:* Pemain menahan `W+D` (Pointer 0), menggerakkan Mouse Aim (Pointer 1), menahan `Klik Kiri` untuk menembak (Pointer 2), dan menekan `E` untuk Peek (Pointer 3) — keempatnya harus berjalan mulus tanpa saling memutus sentuhan.

- **FR-4.2 Komponen Kontrol (Mapping Widgets):**
  1. **D-Pad / Analog (`WASD`):**
     - Mengirimkan sentuhan di titik tengah joystick virtual, lalu menggeser ke 8 arah sesuai kombinasi `W/A/S/D`.
     - Mendukung tombol modifier **Walk/Slow** (misal menahan `Shift` atau `Ctrl` mengurangi radius geseran menjadi 45% agar karakter berjalan pelan tanpa suara langkah keras).
     - Opsi *Sprint Lock* jika radius penuh.
  2. **Mode Tembak / FPS Aim (`Aim Widget`):**
     - **Tombol Aktivasi (Default `CTRL`, Customizable):** Pengguna dapat menekan `CTRL` (atau mengubahnya di pengaturan keybinds ke tombol lain seperti `~`, `F1`, atau `Klik Tengah`, dengan pilihan mode *Toggle* atau *Hold*) untuk keluar/masuk **Mode Tembak (Combat Aim Mode)**.
     - Saat **Mode Tembak ON (Mouse = Aim Senjata):**
       - Kursor mouse Windows otomatis disembunyikan dan dikunci di dalam jendela game (`ClipCursor`).
       - Setiap gerakan mouse (`Raw Mouse Delta dx, dy`) langsung mengarahkan kamera/bidikan senjata (*aim*) layaknya game FPS/TPS PC native.
       - `Klik Kiri` otomatis berfungsi sebagai **Tembak (Fire)** dan `Klik Kanan` sebagai **Scope/ADS**.
       - **Seamless Touch Recentering:** Ketika koordinat sentuhan virtual mendekati batas kotak area kamera di layar HP, engine secara otomatis melakukan `POINTER_UP` -> memindahkan posisi ke titik pusat widget -> `POINTER_DOWN` dalam satu siklus frame (< 1ms) sehingga pemain bisa memutar aim 360° tanpa batas.
       - Pengaturan sensitivitas sumbu X dan Y terpisah (*X/Y Sensitivity*).
     - Saat **Mode Tembak OFF (Mode Kursor Bebas):**
       - Tekan `CTRL` lagi maka kursor Windows muncul kembali dan bebas digerakkan; `Klik Kiri` kembali bekerja sebagai sentuhan langsung (*direct touch*) pada posisi kursor untuk looting cepat, mengatur tas, memilih menu game, atau menandai peta.
  3. **Fire & Scope (`Left Click` / `Right Click`):**
     - Terikat khusus saat **Aim Mode ON** (saat Aim Mode OFF, klik kiri berfungsi sebagai klik UI biasa).
     - Klik kiri = tekan tombol tembak; Klik kanan = tekan tombol Scope/ADS.
  4. **Free-Look (`Eye Icon`):**
     - Menahan tombol (default: `Alt`) akan melakukan `POINTER_DOWN` pada ikon mata PUBG dan mengalihkan pergerakan mouse sementara ke pointer mata tersebut; saat `Alt` dilepas, pointer dilepas dan kamera kembali ke depan.
  5. **Tap / Hold Key:**
     - Pemetaan tombol keyboard/mouse tunggal ke titik `(x, y)` (misal: `Space` = Lompat, `C` = Jongkok, `Z` = Tiarap, `R` = Reload, `F` = Ambil/Buka Pintu, `Q/E` = Peek, `1/2/3` = Senjata, `4/5/6` = Medkit/Granat, `M` = Map, `Tab` = Tas).
  6. **Smart Auto-Unlock Cursor (Opsional/Preset):**
     - Menekan `Tab` (buka tas) atau `M` (buka map) dapat dikonfigurasi untuk otomatis mematikan *Aim Mode* sementara (menampilkan kursor untuk drag item/klik map), dan kembali ke *Aim Mode* saat `Tab`/`M` ditekan lagi.
  7. **Scroll Wheel:**
     - Memetakan `Scroll Up` / `Scroll Down` ke tap tombol tertentu (misal ganti senjata) atau simulasi *vertical swipe* (untuk scroll daftar loot/tas).

### FR-5: Pengaturan Keybinds, Visual Editor & Profile Manager
- **FR-5.1 Live Overlay Editor:** Pengguna dapat membuka mode pengaturan keybinds (`F12` atau tombol toolbar) tepat di atas layar game PUBG Mobile yang sedang terbuka (misal di menu *Training Ground* atau *Customize Controls*) tanpa harus menutup game.
- **FR-5.2 Manajemen Keybinds Lengkap (CRUD & Kustomisasi):**
  - **Tambah Keybind Baru:** Klik langsung di area layar game atau tarik widget dari palet (Tap/Hold, D-Pad, Aim Area, Free-Look, Swipe/Scroll, Macro/Combo) lalu tekan tombol keyboard atau klik mouse untuk menetapkan binding.
  - **Edit Keybind:**
    - Mengubah tombol pemicu (*rebind* keyboard/mouse/kombinasi tombol seperti `Ctrl+1`).
    - Menggeser posisi koordinat `(x, y)` secara *drag-and-drop* atau input angka presisi, serta mengatur ukuran/radius area widget.
    - Mengubah properti lanjutan per-keybind: label/nama tampilan (misal `"Granat"`, `"First Aid"`), mode aksi (*Tap*, *Hold*, atau *Toggle*), batas kondisi (*hanya aktif saat Aim Mode ON* / *selalu aktif*), dan sensitivitas khusus (untuk Aim/Free-Look).
  - **Hapus & Duplikat:** Menghapus keybind individual (via tombol `Del` atau ikon hapus pada widget) serta menduplikasi keybind yang sudah ada.
  - **Deteksi Konflik (Conflict Warning):** Memberikan peringatan visual jika satu tombol keyboard/mouse yang sama terikat pada dua aksi yang saling bertabrakan di mode yang sama (dengan opsi *overwrite* atau izinkan *multi-bind* jika disengaja).
  - **Undo / Redo & Reset:** Mendukung `Ctrl+Z` / `Ctrl+Y` saat mengedit layout serta tombol *Discard Changes* atau *Reset to Default*.
- **FR-5.3 Profile Management:**
  - **CRUD Profil:** Buat profil baru, ubah nama (*rename*), duplikat (*clone*) profil yang ada untuk variasi layout, dan hapus profil.
  - Simpan banyak profil per game / per layout (misal: `PUBG_Classic_4Finger.json`, `PUBG_TDM.json`, `PUBG_Sniper.json`) dengan opsi *Quick Switch* via dropdown atau shortcut.
  - Built-in **Preset PUBG Mobile (Default Layout)** yang siap pakai (dengan opsi *Reset to Preset Default*).
  - Ekspor & impor file profil `.json` untuk dibagikan atau *backup*.
- **FR-5.4 Key-Hint HUD:** Menampilkan label tombol transparan di atas layar game. Opasitas dapat diatur (0% - 100%), ukuran font/ikon dapat disesuaikan, dan dapat di-toggle cepat dengan `F2`.

### FR-6: Keamanan Sesi & Recovery
- **FR-6.1 Panic Release / Unstick:** Jika jendela kehilangan fokus (`Alt+Tab`), koneksi ADB terputus, atau pengguna menekan shortcut darurat (`Ctrl+Alt+R`), engine wajib langsung mengirimkan `ACTION_UP` untuk semua pointer aktif agar karakter tidak terus berjalan atau menembak tanpa henti.

---

## 6. Kebutuhan Non-Fungsional (Non-Functional Requirements)

| Kategori | Target / Spesifikasi |
| :--- | :--- |
| **Video Latency (USB)** | ≤ 35 ms (*glass-to-glass*) pada 60 FPS; ≤ 25 ms pada 90/120 FPS. |
| **Video Latency (Wi-Fi 5GHz)** | ≤ 60 ms dalam kondisi sinyal optimal. |
| **Input Latency** | ≤ 5 ms dari event Windows Raw Input hingga paket kontrol terkirim ke socket ADB. |
| **Resource Usage (PC)** | CPU < 10% (saat hardware decode aktif), RAM < 250 MB. |
| **Kompatibilitas Android** | Android 10, 11, 12, 13, 14, 15+ (Non-Root, USB Debugging enabled). |
| **Kompatibilitas PC** | Windows 10 (1903+) & Windows 11 (64-bit). |
| **Reliabilitas** | Zero memory leak pada sesi bermain panjang (> 4 jam nonstop). |
| **Keamanan & Privasi** | 100% offline/lokal. Tidak ada perekaman keystroke di luar jendela aplikasi, tidak ada pengiriman data ke server eksternal. |

---

## 7. Alur Pengguna Utama (User Flows)

### 7.1 Setup Awal (First-Time Onboarding)
1. Pengguna mengaktifkan **Developer Options** & **USB Debugging** di Android.
2. Pengguna menghubungkan Android ke PC menggunakan kabel USB data berkualitas baik (disarankan USB 3.0 / kabel ori).
3. Pengguna membuka **PCREMOTEANDRO** di PC -> Aplikasi mendeteksi perangkat -> Pengguna klik **"Allow USB Debugging"** di layar HP.
4. Layar Android langsung tampil di PC. Pengguna memilih preset **"PUBG Mobile"** dari daftar profil.

### 7.2 Sesi Bermain PUBG Mobile
1. Pengguna membuka PUBG Mobile di HP (atau langsung klik ikonnya di layar PC).
2. Di lobby, kursor bebas aktif untuk memilih mode & menekan **Start**.
3. Saat masuk ke pulau/pesawat, pengguna menekan `CTRL` (atau tombol custom di pengaturan) untuk masuk ke **Mode Tembak (FPS Aim Mode)** sehingga kursor hilang dan mouse langsung mengarahkan bidikan senjata.
4. Saat terjun & mendarat:
   - `W/A/S/D` menggerakkan karakter, `F` untuk mengambil loot, `Mouse` untuk melihat sekitar.
   - Menekan `Tab` untuk membuka tas -> kursor otomatis muncul untuk mengatur attachment/buang item -> tekan `Tab` lagi untuk kembali ke mode Aim.
   - Klik kanan untuk Scope, klik kiri untuk menembak sambil menggeser mouse untuk kontrol recoil, `Q`/`E` untuk peek.
5. Setelah selesai, pengguna menutup jendela aplikasi PC -> semua pointer dilepas dan layar HP menyala normal kembali.

---

## 8. Skema Data Konfigurasi Keymap (JSON Schema)

Berikut adalah contoh struktur standar file profil (`pubg_mobile.json`) yang digunakan oleh Keymapping Engine:

```json
{
  "profile_name": "PUBG Mobile - Classic",
  "package_hint": "com.tencent.ig",
  "version": 1,
  "settings": {
    "aim_toggle_key": "LCTRL",
    "aim_activation_mode": "toggle",
    "aim_sensitivity_x": 1.25,
    "aim_sensitivity_y": 1.05,
    "hud_opacity": 0.45,
    "cursor_unlock_keys": ["VK_TAB", "VK_M"]
  },
  "mappings": [
    {
      "id": "dpad_move",
      "type": "dpad",
      "x": 0.16,
      "y": 0.72,
      "radius": 0.11,
      "keys": {
        "up": "W",
        "down": "S",
        "left": "A",
        "right": "D",
        "walk_modifier": "LSHIFT"
      },
      "walk_radius_scale": 0.45
    },
    {
      "id": "camera_aim",
      "type": "aim_area",
      "x": 0.68,
      "y": 0.45,
      "width": 0.35,
      "height": 0.50,
      "recenter_margin": 0.05
    },
    {
      "id": "fire_primary",
      "type": "tap",
      "key": "MOUSE_LEFT",
      "x": 0.86,
      "y": 0.73,
      "require_aim_mode": true
    },
    {
      "id": "ads_scope",
      "type": "tap",
      "key": "MOUSE_RIGHT",
      "x": 0.92,
      "y": 0.52,
      "require_aim_mode": true
    },
    {
      "id": "free_look",
      "type": "freelook",
      "key": "LALT",
      "x": 0.75,
      "y": 0.25,
      "sensitivity": 1.1
    },
    {
      "id": "jump",
      "type": "tap",
      "key": "SPACE",
      "x": 0.93,
      "y": 0.68,
      "require_aim_mode": false
    }
  ]
}
```

---

## 9. Roadmap & Milestone Pengembangan

### Phase 1: Core Engine & Mirroring MVP (Minggu 1–3)
- Implementasi ADB device manager & auto-connect (USB).
- Integrasi server Android (`MediaCodec` H.264 stream + `InputManager` single/multi-touch injector).
- Integrasi PC D3D11/FFmpeg hardware decoder & window renderer.
- Uji coba streaming 60fps dengan klik mouse langsung (direct touch).

### Phase 2: Keymapping & FPS Aim Engine (Minggu 4–6)
- Implementasi Windows Raw Input (`WM_INPUT`) & Cursor Lock (`ClipCursor`).
- Pembangunan `PointerPool` (multi-touch 10 jari simultan tanpa konflik).
- Implementasi widget **D-Pad (`WASD`)**, **Aim Area (Seamless Recentering)**, **Tap/Hold**, dan **Free-Look (`Alt`)**.
- Implementasi Panic Release (`Alt+Tab` / disconnect safety).

### Phase 3: Visual Editor, Audio & Presets (Minggu 7–9)
- Implementasi **Visual Keymap Editor** (Drag & Drop di atas live game).
- Implementasi **Key-Hint HUD Overlay** + toggle opacity/visibility.
- Implementasi **Audio Forwarding** (Android 11+ -> Opus -> PC WASAPI).
- Pembuatan & kalibrasi preset bawaan **PUBG Mobile**.

### Phase 4: Wireless, Polish & Optimasi (Minggu 10–12)
- Dukungan Wireless ADB pairing & reconnect.
- Fitur utilitas: Screen-off HP, Screenshot, Local Recording.
- Optimasi *frame pacing* dan pengurangan latensi pipeline.
- Pengujian ekstensif (*stress test* sesi 3+ jam, uji berbagai resolusi HP 16:9, 19.5:9, 20:9) dan pembuatan installer Windows.

---

## 10. Risiko Teknis & Strategi Mitigasi

| Risiko | Dampak | Mitigasi |
| :--- | :--- | :--- |
| **Deteksi Anti-Cheat / Fair Play** | Akun game berisiko terkena peringatan atau pembatasan jika sistem mendeteksi pola input tidak wajar. | **Jangan pernah** memodifikasi APK/memori game. Gunakan injeksi `MotionEvent` standar dengan *pointerId* valid, hindari macro auto-recoil/rapid-fire ekstrem yang memiliki interval identik konstan. |
| **Cursor Stuck / Karakter Lari Terus** | Pengalaman bermain rusak saat `Alt+Tab` atau kabel USB tersenggol. | Terapkan *focus-loss hook* (`WM_KILLFOCUS`) dan *heartbeat* socket; jika putus/kehilangan fokus, langsung kirim `ACTION_UP` ke semua pointer aktif. |
| **Akselerasi Mouse Windows Mengganggu Aim** | Aim terasa tidak konsisten/melompat saat menggerakkan mouse cepat. | Gunakan **Windows Raw Input API (`WM_INPUT`)** yang membaca delta sensor mouse langsung sebelum diproses kurva akselerasi pointer Windows. |
| **Smartphone Overheat / Throttling** | FPS game drop drastis karena HP bekerja keras merender game + encode video + layar menyala. | Wajib sediakan fitur **Screen-Off Mirroring** (mematikan panel layar HP saat mirroring aktif) yang secara signifikan menurunkan suhu dan konsumsi daya HP. |
| **Perbedaan Aspek Rasio Layar HP** | Koordinat tombol meleset saat berganti HP atau resolusi stream. | Simpan seluruh koordinat keymap dalam format **rasio ternormalisasi (`0.0 - 1.0`)** dan kunci aspek rasio viewport rendering di PC. |

---

## 11. Metrik Keberhasilan (KPIs)
1. **End-to-End Video Latency:** Rata-rata ≤ 35ms melalui USB 3.0 pada 60 FPS.
2. **Input Accuracy:** 0% *dropped touch* atau *stuck pointer* dalam sesi uji coba 2 jam bermain PUBG Mobile.
3. **Framerate Stability:** ≥ 58 FPS rata-rata di sisi PC saat HP menjalankan PUBG Mobile pada pengaturan *Smooth - Extreme (60fps)*.
4. **Time-to-Play:** Pengguna baru dapat terhubung dan bermain menggunakan preset PUBG Mobile dalam waktu < 3 menit sejak aplikasi dibuka.
