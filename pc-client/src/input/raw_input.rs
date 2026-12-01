use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RIDEV_INPUTSINK, RID_INPUT, RIM_TYPEMOUSE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{ClipCursor, GetClientRect, ShowCursor};

pub fn register_raw_mouse(hwnd: HWND) -> Result<(), String> {
    let rid = RAWINPUTDEVICE {
        usUsagePage: 0x01, // Generic Desktop
        usUsage: 0x02,     // Mouse
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: hwnd,
    };
    unsafe {
        RegisterRawInputDevices(&[rid], std::mem::size_of::<RAWINPUTDEVICE>() as u32)
            .map_err(|e| format!("RegisterRawInputDevices failed: {e}"))
    }
}

pub fn read_raw_mouse_delta(lparam: isize) -> Option<(i32, i32)> {
    let hraw = HRAWINPUT(lparam as *mut core::ffi::c_void);
    let mut size: u32 = 0;
    let header_size = std::mem::size_of::<RAWINPUTHEADER>() as u32;
    unsafe {
        GetRawInputData(hraw, RID_INPUT, None, &mut size, header_size);
        if size == 0 || size as usize > std::mem::size_of::<RAWINPUT>() * 2 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let res = GetRawInputData(
            hraw,
            RID_INPUT,
            Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
            &mut size,
            header_size,
        );
        if res == u32::MAX {
            return None;
        }
        let raw = &*(buf.as_ptr() as *const RAWINPUT);
        if raw.header.dwType == RIM_TYPEMOUSE.0 {
            let dx = raw.data.mouse.lLastX;
            let dy = raw.data.mouse.lLastY;
            if dx != 0 || dy != 0 {
                return Some((dx, dy));
            }
        }
    }
    None
}

pub fn set_cursor_locked(hwnd: HWND, locked: bool) {
    unsafe {
        if locked {
            let mut rc = RECT::default();
            if GetClientRect(hwnd, &mut rc).is_ok() {
                let mut tl = windows::Win32::Foundation::POINT { x: rc.left, y: rc.top };
                let mut br = windows::Win32::Foundation::POINT { x: rc.right, y: rc.bottom };
                let _ = windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut tl);
                let _ = windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut br);
                let screen_rc = RECT {
                    left: tl.x,
                    top: tl.y,
                    right: br.x,
                    bottom: br.y,
                };
                let _ = ClipCursor(Some(&screen_rc));
            }
            while ShowCursor(false) >= 0 {}
        } else {
            let _ = ClipCursor(None);
            while ShowCursor(true) < 0 {}
        }
    }
}

pub fn vk_to_name(vk: u16) -> Option<String> {
    let v = VIRTUAL_KEY(vk);
    let s = match v {
        VK_LCONTROL | VK_CONTROL => "LCTRL",
        VK_RCONTROL => "RCTRL",
        VK_LSHIFT | VK_SHIFT => "LSHIFT",
        VK_RSHIFT => "RSHIFT",
        VK_LMENU | VK_MENU => "LALT",
        VK_RMENU => "RALT",
        VK_SPACE => "SPACE",
        VK_TAB => "TAB",
        VK_RETURN => "ENTER",
        VK_ESCAPE => "ESC",
        VK_OEM_3 => "TILDE",
        VK_OEM_PLUS => "EQUALS",
        VK_F1 => "F1",
        VK_F2 => "F2",
        VK_F11 => "F11",
        VK_F12 => "F12",
        _ => {
            if (b'A' as u16..=b'Z' as u16).contains(&vk) || (b'0' as u16..=b'9' as u16).contains(&vk) {
                return Some(((vk as u8) as char).to_string());
            }
            return None;
        }
    };
    Some(s.to_string())
}
