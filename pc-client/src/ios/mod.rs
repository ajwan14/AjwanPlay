use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IosDevice {
    pub udid: String,
    pub connection_type: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DevicePlatform {
    Android,
    IosMirror,
}

impl Default for DevicePlatform {
    fn default() -> Self {
        Self::Android
    }
}

/// Queries Apple Mobile Device Service (`usbmuxd` on `127.0.0.1:27015`)
/// to detect iPhone/iPad connected via USB on Windows without external tools.
pub fn list_usb_devices() -> (bool, Vec<IosDevice>) {
    let addr: SocketAddr = "127.0.0.1:27015".parse().expect("valid localhost");
    let mut stream = match TcpStream::connect_timeout(&addr, Duration::from_millis(120)) {
        Ok(s) => s,
        Err(_) => return (false, Vec::new()),
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));

    let plist = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
        "<plist version=\"1.0\">\n",
        "<dict>\n",
        "\t<key>MessageType</key>\n",
        "\t<string>ListDevices</string>\n",
        "\t<key>ProgName</key>\n",
        "\t<string>AjwanPlay</string>\n",
        "</dict>\n",
        "</plist>\n"
    );

    let payload = plist.as_bytes();
    let total_len = (16 + payload.len()) as u32;
    let mut packet = Vec::with_capacity(total_len as usize);
    packet.extend_from_slice(&total_len.to_le_bytes());
    packet.extend_from_slice(&1u32.to_le_bytes()); // version = 1 (plist)
    packet.extend_from_slice(&8u32.to_le_bytes()); // message = 8 (plist)
    packet.extend_from_slice(&1u32.to_le_bytes()); // tag = 1
    packet.extend_from_slice(payload);

    if stream.write_all(&packet).is_err() {
        return (true, Vec::new());
    }

    let mut hdr = [0u8; 16];
    if stream.read_exact(&mut hdr).is_err() {
        return (true, Vec::new());
    }
    let resp_len = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]) as usize;
    if resp_len <= 16 || resp_len > 256 * 1024 {
        return (true, Vec::new());
    }
    let mut body = vec![0u8; resp_len - 16];
    if stream.read_exact(&mut body).is_err() {
        return (true, Vec::new());
    }
    let xml = String::from_utf8_lossy(&body);
    (true, parse_usbmuxd_devices_plist(&xml))
}

pub fn parse_usbmuxd_devices_plist(xml: &str) -> Vec<IosDevice> {
    let mut devices = Vec::new();
    let mut current_udid: Option<String> = None;
    let mut current_conn: Option<String> = None;

    let lines: Vec<&str> = xml.lines().map(str::trim).collect();
    for i in 0..lines.len() {
        if lines[i] == "<key>SerialNumber</key>" {
            if let Some(val) = lines.get(i + 1).and_then(|s| extract_xml_string(s)) {
                current_udid = Some(val);
            }
        } else if lines[i] == "<key>ConnectionType</key>" {
            if let Some(val) = lines.get(i + 1).and_then(|s| extract_xml_string(s)) {
                current_conn = Some(val);
            }
        } else if lines[i] == "</dict>" {
            if let Some(udid) = current_udid.take() {
                devices.push(IosDevice {
                    udid,
                    connection_type: current_conn.take().unwrap_or_else(|| "USB".to_string()),
                });
            }
        }
    }
    devices
}

fn extract_xml_string(line: &str) -> Option<String> {
    let start = line.strip_prefix("<string>")?;
    let end = start.strip_suffix("</string>")?;
    Some(end.trim().to_string())
}

/// Best-effort local LAN IP lookup so iPhone users know which Wi-Fi subnet PC is on.
pub fn local_lan_ip() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                return addr.ip().to_string();
            }
        }
    }
    "127.0.0.1".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_usbmuxd_plist_devices() {
        let sample = r#"
<plist version="1.0">
<dict>
    <key>DeviceList</key>
    <array>
        <dict>
            <key>DeviceID</key>
            <integer>1</integer>
            <key>Properties</key>
            <dict>
                <key>ConnectionType</key>
                <string>USB</string>
                <key>SerialNumber</key>
                <string>00008110-001234567890001E</string>
            </dict>
        </dict>
    </array>
</dict>
</plist>"#;
        let devs = parse_usbmuxd_devices_plist(sample);
        assert_eq!(devs.len(), 1);
        assert_eq!(devs[0].udid, "00008110-001234567890001E");
        assert_eq!(devs[0].connection_type, "USB");
    }
}
