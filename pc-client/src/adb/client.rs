use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const VIDEO_PORT: u16 = 27183;
pub const CONTROL_PORT: u16 = 27184;
pub const AUDIO_PORT: u16 = 27185;

#[derive(Debug, Clone)]
pub struct AdbDevice {
    pub serial: String,
    pub state: String,
}

pub struct AdbClient {
    adb_path: String,
}

impl AdbClient {
    pub fn discover() -> Self {
        let mut adb_path = "adb".to_string();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let bundled = dir.join("platform-tools").join("adb.exe");
                if bundled.exists() {
                    return Self {
                        adb_path: bundled.to_string_lossy().to_string(),
                    };
                }
            }
        }
        if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
            let candidate = Path::new(&local_app)
                .join("Android")
                .join("Sdk")
                .join("platform-tools")
                .join("adb.exe");
            if candidate.exists() {
                adb_path = candidate.to_string_lossy().to_string();
            }
        }
        Self { adb_path }
    }

    fn adb_cmd(&self) -> Command {
        let mut cmd = Command::new(&self.adb_path);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }

    pub fn list_devices(&self) -> Result<Vec<AdbDevice>, String> {
        let out = self
            .adb_cmd()
            .arg("devices")
            .output()
            .map_err(|e| format!("Failed to run adb: {e}"))?;
        let text = String::from_utf8_lossy(&out.stdout);
        let mut devices = Vec::new();
        for line in text.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                devices.push(AdbDevice {
                    serial: parts[0].to_string(),
                    state: parts[1].to_string(),
                });
            }
        }
        Ok(devices)
    }

    pub fn pair_wireless(&self, addr: &str, code: &str) -> Result<String, String> {
        validate_host_port(addr)?;
        validate_pair_code(code)?;
        let out = self
            .adb_cmd()
            .args(["pair", addr, code])
            .output()
            .map_err(|e| format!("adb pair failed: {e}"))?;
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }

    pub fn connect_wireless(&self, addr: &str) -> Result<String, String> {
        validate_host_port(addr)?;
        let out = self
            .adb_cmd()
            .args(["connect", addr])
            .output()
            .map_err(|e| format!("adb connect failed: {e}"))?;
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }

    pub fn push_and_launch_agent(
        &self,
        serial: &str,
        agent_jar: &Path,
        width: u32,
        height: u32,
        fps: u32,
        bitrate: u32,
    ) -> Result<Child, String> {
        validate_serial(serial)?;
        if !agent_jar.exists() {
            return Err(format!("agent.jar not found at {}", agent_jar.display()));
        }

        self.run_adb(&["-s", serial, "push", &agent_jar.to_string_lossy(), "/data/local/tmp/agent.jar"])?;
        let _ = self
            .adb_cmd()
            .args(["-s", serial, "shell", "pkill -9 -u shell -f com.pcremoteandro.Agent; sleep 0.3"])
            .output();
        self.run_adb(&["-s", serial, "forward", &format!("tcp:{VIDEO_PORT}"), "localabstract:pcremoteandro_video"])?;
        self.run_adb(&["-s", serial, "forward", &format!("tcp:{CONTROL_PORT}"), "localabstract:pcremoteandro_control"])?;
        self.run_adb(&["-s", serial, "forward", &format!("tcp:{AUDIO_PORT}"), "localabstract:pcremoteandro_audio"])?;

        let cmd = format!(
            "CLASSPATH=/data/local/tmp/agent.jar app_process / --nice-name=pcremoteandro com.pcremoteandro.Agent {width} {height} {fps} {bitrate}"
        );
        self.adb_cmd()
            .args(["-s", serial, "shell", &cmd])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed to spawn agent: {e}"))
    }

    fn run_adb(&self, args: &[&str]) -> Result<(), String> {
        let out = self
            .adb_cmd()
            .args(args)
            .output()
            .map_err(|e| format!("adb {:?} failed: {e}", args))?;
        if !out.status.success() {
            return Err(format!(
                "adb {:?} exited with {}: {}",
                args,
                out.status,
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        Ok(())
    }
}

pub fn validate_host_port(addr: &str) -> Result<(), String> {
    if addr.is_empty() || addr.starts_with('-') || addr.len() > 64 {
        return Err("Invalid IP:Port format".to_string());
    }
    let (host, port_str) = addr
        .rsplit_once(':')
        .ok_or_else(|| "Address must be IP:Port".to_string())?;
    if host.is_empty() || !host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') {
        return Err("Invalid host characters".to_string());
    }
    let port: u16 = port_str.parse().map_err(|_| "Invalid port number".to_string())?;
    if port == 0 {
        return Err("Port must be > 0".to_string());
    }
    Ok(())
}

pub fn validate_pair_code(code: &str) -> Result<(), String> {
    if code.len() < 4 || code.len() > 12 || !code.chars().all(|c| c.is_ascii_digit()) {
        return Err("Pairing code must be 4-12 digits".to_string());
    }
    Ok(())
}

pub fn validate_serial(serial: &str) -> Result<(), String> {
    if serial.is_empty()
        || serial.starts_with('-')
        || serial.len() > 64
        || !serial
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '_' | '-'))
    {
        return Err("Invalid ADB serial".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adb_input_validation_blocks_flag_injection() {
        assert!(validate_host_port("192.168.1.10:5555").is_ok());
        assert!(validate_host_port("--help:5555").is_err());
        assert!(validate_host_port("192.168.1.10").is_err());
        assert!(validate_pair_code("123456").is_ok());
        assert!(validate_pair_code("-exec").is_err());
        assert!(validate_serial("OZYDG6CYKBSKFI49").is_ok());
        assert!(validate_serial("-s").is_err());
    }
}
