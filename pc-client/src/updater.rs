use serde::{Deserialize, Serialize};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BUILD_ID: &str = env!("AJWAN_BUILD_ID");

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateConfig {
    pub update_url: String,
    #[serde(default)]
    pub last_asset_updated_at: String,
    #[serde(default)]
    pub last_wireless_ip: String,
    #[serde(default = "default_true")]
    pub auto_check_update: bool,
}

impl Default for UpdateConfig {
    fn default() -> Self {
        Self {
            update_url: "https://api.github.com/repos/ajwan14/AjwanPlay/releases/latest".to_string(),
            last_asset_updated_at: String::new(),
            last_wireless_ip: String::new(),
            auto_check_update: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifest {
    pub version: String,
    #[serde(default)]
    pub build_id: String,
    pub zip_url: String,
    pub sha256: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub asset_updated_at: String,
}

pub fn config_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("update_config.json")))
        .unwrap_or_else(|| PathBuf::from("update_config.json"))
}

pub fn load_update_config() -> UpdateConfig {
    let p = config_path();
    if let Ok(raw) = fs::read_to_string(&p) {
        if let Ok(cfg) = serde_json::from_str::<UpdateConfig>(&raw) {
            return cfg;
        }
    }
    UpdateConfig::default()
}

pub fn save_update_config(cfg: &UpdateConfig) -> Result<(), String> {
    let json = serde_json::to_string_pretty(cfg).map_err(|e| format!("{e}"))?;
    fs::write(config_path(), json).map_err(|e| format!("Gagal simpan update_config.json: {e}"))
}

pub fn validate_http_url(url: &str) -> Result<(), String> {
    let u = url.trim();
    if !(u.starts_with("http://") || u.starts_with("https://")) {
        return Err("URL harus diawali http:// atau https://".to_string());
    }
    if u.len() > 256 || u.chars().any(|c| c.is_control() || c == '\'' || c == '"' || c == ';') {
        return Err("URL mengandung karakter tidak valid".to_string());
    }
    Ok(())
}

pub fn is_newer_version(remote: &str, local: &str) -> bool {
    let parse = |s: &str| -> (u32, u32, u32) {
        let mut parts = s.trim_start_matches('v').split('.');
        let maj = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let min = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let pat = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        (maj, min, pat)
    };
    parse(remote) > parse(local)
}

pub fn has_update(manifest: &VersionManifest, cfg: &UpdateConfig) -> bool {
    has_update_for(manifest, cfg, APP_VERSION, BUILD_ID)
}

pub fn has_update_for(
    manifest: &VersionManifest,
    cfg: &UpdateConfig,
    local_version: &str,
    local_build_id: &str,
) -> bool {
    if is_newer_version(&manifest.version, local_version) {
        return true;
    }
    if !manifest.build_id.is_empty() && manifest.build_id != local_build_id {
        return true;
    }
    if !manifest.asset_updated_at.is_empty() && manifest.asset_updated_at != cfg.last_asset_updated_at {
        return true;
    }
    false
}

fn extract_field(body: &str, prefix: &str) -> String {
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            let val = rest.trim();
            if !val.is_empty() {
                return val.to_string();
            }
        }
    }
    String::new()
}

pub fn check_for_update(url: &str) -> Result<VersionManifest, String> {
    validate_http_url(url)?;
    let out = Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoProfile",
            "-Command",
            "(Invoke-WebRequest -UseBasicParsing -TimeoutSec 5 -Uri $env:AJWAN_UPDATE_URL).Content",
        ])
        .env("AJWAN_UPDATE_URL", url.trim())
        .output()
        .map_err(|e| format!("Gagal cek update: {e}"))?;

    if !out.status.success() {
        return Err(format!(
            "Server update tidak terjangkau ({})",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let body = String::from_utf8_lossy(&out.stdout);
    parse_manifest_response(&body)
}

pub fn parse_manifest_response(body: &str) -> Result<VersionManifest, String> {
    if let Ok(m) = serde_json::from_str::<VersionManifest>(body) {
        return Ok(m);
    }
    if let Ok(gh) = serde_json::from_str::<GithubRelease>(body) {
        let asset = gh
            .assets
            .iter()
            .find(|a| a.name.to_lowercase().ends_with(".zip"))
            .ok_or_else(|| "Asset .zip tidak ditemukan di GitHub Release".to_string())?;
        return Ok(VersionManifest {
            version: gh.tag_name.trim_start_matches('v').to_string(),
            build_id: extract_field(&gh.body, "Build ID:"),
            zip_url: asset.browser_download_url.clone(),
            sha256: extract_field(&gh.body, "SHA256:"),
            notes: gh.body.lines().next().unwrap_or("GitHub Release").to_string(),
            asset_updated_at: asset.updated_at.clone(),
        });
    }
    Err("Format respon update tidak dikenali (bukan version.json atau GitHub Release)".to_string())
}

pub fn download_and_apply_update(manifest: &VersionManifest) -> Result<(), String> {
    validate_http_url(&manifest.zip_url)?;
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .ok_or_else(|| "Gagal membaca folder aplikasi".to_string())?;

    let tmp_dir = std::env::temp_dir().join("ajwanplay_update");
    let _ = fs::remove_dir_all(&tmp_dir);
    fs::create_dir_all(&tmp_dir).map_err(|e| format!("{e}"))?;
    let zip_path = tmp_dir.join("update.zip");
    let stage_dir = tmp_dir.join("extracted");

    // 1. Download ZIP & verify SHA-256
    let dl_out = Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoProfile",
            "-Command",
            "Invoke-WebRequest -UseBasicParsing -TimeoutSec 60 -Uri $env:AJWAN_ZIP_URL -OutFile $env:AJWAN_ZIP_PATH; (Get-FileHash -Algorithm SHA256 $env:AJWAN_ZIP_PATH).Hash",
        ])
        .env("AJWAN_ZIP_URL", manifest.zip_url.trim())
        .env("AJWAN_ZIP_PATH", &zip_path)
        .output()
        .map_err(|e| format!("Download gagal: {e}"))?;

    if !dl_out.status.success() {
        return Err("Gagal mengunduh file update".to_string());
    }
    let actual_hash = String::from_utf8_lossy(&dl_out.stdout).trim().to_uppercase();
    let expected_hash = manifest.sha256.trim().to_uppercase();
    if !expected_hash.is_empty() && actual_hash != expected_hash {
        return Err(format!("SHA-256 mismatch! File dibatalkan ({actual_hash})"));
    }

    // 2. Extract to staging
    let ex_out = Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoProfile",
            "-Command",
            "Expand-Archive -Force -Path $env:AJWAN_ZIP_PATH -DestinationPath $env:AJWAN_STAGE",
        ])
        .env("AJWAN_ZIP_PATH", &zip_path)
        .env("AJWAN_STAGE", &stage_dir)
        .output()
        .map_err(|e| format!("Ekstrak gagal: {e}"))?;
    if !ex_out.status.success() {
        return Err("Gagal mengekstrak update.zip".to_string());
    }

    // 3. Write detached updater script that waits for AjwanPlay.exe to close, swaps files (preserving profiles), and relaunches
    let script_path = tmp_dir.join("apply_update.ps1");
    let pid = std::process::id();
    let script = format!(
        r#"
$ErrorActionPreference = 'Stop'
Wait-Process -Id {pid} -Timeout 10 -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 400
$src = "{}"
$dst = "{}"
$exe = "$dst\AjwanPlay.exe"
$bak = "$dst\AjwanPlay.exe.bak"
if (Test-Path $exe) {{ Copy-Item -Force $exe $bak }}
try {{
    Copy-Item -Force "$src\AjwanPlay.exe" $exe
    if (Test-Path "$src\README.txt") {{ Copy-Item -Force "$src\README.txt" "$dst\README.txt" }}
    if (Test-Path "$src\LICENSE.txt") {{ Copy-Item -Force "$src\LICENSE.txt" "$dst\LICENSE.txt" }}
    if (Test-Path "$src\android-agent\build\agent.jar") {{
        New-Item -ItemType Directory -Force -Path "$dst\android-agent\build" | Out-Null
        Copy-Item -Force "$src\android-agent\build\agent.jar" "$dst\android-agent\build\agent.jar"
    }}
}} catch {{
    if (Test-Path $bak) {{ Copy-Item -Force $bak $exe }}
}}
if (Test-Path "$src\platform-tools") {{
    try {{
        Stop-Process -Name "adb" -Force -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Force -Path "$dst\platform-tools" | Out-Null
        Copy-Item -Force "$src\platform-tools\*" "$dst\platform-tools\"
    }} catch {{}}
}}
Start-Process -FilePath $exe
"#,
        stage_dir.display(),
        exe_dir.display()
    );
    fs::write(&script_path, script).map_err(|e| format!("{e}"))?;

    let mut cfg = load_update_config();
    if !manifest.asset_updated_at.is_empty() {
        cfg.last_asset_updated_at = manifest.asset_updated_at.clone();
        let _ = save_update_config(&cfg);
    }

    Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script_path)
        .spawn()
        .map_err(|e| format!("Gagal menjalankan updater: {e}"))?;

    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer_version("0.2.1", "0.2.0"));
        assert!(is_newer_version("v1.0.0", "0.9.9"));
        assert!(!is_newer_version("0.2.0", "0.2.0"));
        assert!(!is_newer_version("0.1.9", "0.2.0"));
    }

    #[test]
    fn update_url_validation_blocks_unsafe_schemes() {
        assert!(validate_http_url("https://api.github.com/repos/ajwan1401/AjwanPlay/releases/latest").is_ok());
        assert!(validate_http_url("http://192.168.1.5:8787/version.json").is_ok());
        assert!(validate_http_url("file:///C:/evil.json").is_err());
        assert!(validate_http_url("http://1.2.3.4:8787/v.json;calc").is_err());
    }

    #[test]
    fn github_release_json_parses_to_manifest() {
        let gh_json = r#"{
            "tag_name": "v0.2.1",
            "body": "Fix aim & loot\r\nBuild ID: b20261201-164500\r\nSHA256: ABCDEF123456\r\nDetails...",
            "assets": [
                {"name": "AjwanPlay-v0.2.1-win64-portable.zip", "browser_download_url": "https://github.com/ajwan1401/AjwanPlay/releases/download/v0.2.1/AjwanPlay-v0.2.1-win64-portable.zip"}
            ]
        }"#;
        let m = parse_manifest_response(gh_json).unwrap();
        assert_eq!(m.version, "0.2.1");
        assert_eq!(m.build_id, "b20261201-164500");
        assert_eq!(m.sha256, "ABCDEF123456");
        assert!(m.zip_url.ends_with(".zip"));
        assert_eq!(m.notes, "Fix aim & loot");
    }

    #[test]
    fn same_version_different_build_id_triggers_update() {
        let manifest = VersionManifest {
            version: "0.1.0".to_string(),
            build_id: "b20261201-170000".to_string(),
            zip_url: "https://example.com/app.zip".to_string(),
            sha256: String::new(),
            notes: String::new(),
            asset_updated_at: String::new(),
        };
        let cfg = UpdateConfig {
            update_url: "https://example.com/latest".to_string(),
            ..UpdateConfig::default()
        };
        assert!(has_update_for(&manifest, &cfg, "0.1.0", "b20261201-160000"));
        assert!(!has_update_for(&manifest, &cfg, "0.1.0", "b20261201-170000"));
    }
}
