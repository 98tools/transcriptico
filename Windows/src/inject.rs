use std::thread;
use std::time::Duration;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
    VIRTUAL_KEY, VK_BACK, VK_RETURN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, IsWindow, SetForegroundWindow,
    GUITHREADINFO,
};

pub fn remember_target() -> HWND {
    unsafe { GetForegroundWindow() }
}

pub fn foreground_is_ours() -> bool {
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(foreground, &mut pid);
        pid == GetCurrentProcessId()
    }
}

pub fn focused_target() -> Option<(HWND, HWND)> {
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.is_null() || IsWindow(foreground) == 0 {
            return None;
        }
        let mut pid = 0u32;
        let thread = GetWindowThreadProcessId(foreground, &mut pid);
        if pid == GetCurrentProcessId() {
            return None;
        }
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..std::mem::zeroed()
        };
        let focus = if thread != 0 && GetGUIThreadInfo(thread, &mut info) != 0 && !info.hwndFocus.is_null()
        {
            info.hwndFocus
        } else {
            foreground
        };
        Some((foreground, focus))
    }
}

pub fn restore_target(hwnd: HWND) {
    unsafe {
        if !hwnd.is_null() && IsWindow(hwnd) != 0 {
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

pub fn delete_inserted(text: &str) {
    let n = text.chars().filter(|c| *c != '\r').count();
    for _ in 0..n {
        send_vk(VK_BACK);
    }
}

pub fn type_text(text: &str) {
    if text.is_empty() {
        return;
    }
    for ch in text.chars() {
        if ch == '\r' {
            continue;
        }
        if ch == '\n' {
            send_vk(VK_RETURN);
            continue;
        }
        let mut buf = [0u16; 2];
        for unit in ch.encode_utf16(&mut buf) {
            send_unicode(*unit);
        }
    }
}

fn send_unicode(unit: u16) {
    let down = key_input(0, unit, KEYEVENTF_UNICODE);
    let up = key_input(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP);
    send(&[down, up]);
}

fn send_vk(vk: VIRTUAL_KEY) {
    let down = key_input(vk, 0, 0);
    let up = key_input(vk, 0, KEYEVENTF_KEYUP);
    send(&[down, up]);
}

fn key_input(vk: VIRTUAL_KEY, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(inputs: &[INPUT]) {
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
    thread::sleep(Duration::from_millis(1));
}
