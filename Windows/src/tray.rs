use crate::winutil::{app_icon, wide, APP_NAME};
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, SetForegroundWindow, TrackPopupMenu,
    HMENU, MF_CHECKED, MF_SEPARATOR, MF_STRING, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON,
    WM_APP,
};

pub const WM_TRAY: u32 = WM_APP + 3;
pub const ID_DICTATE: u16 = 1001;
pub const ID_DOWNLOAD_ALL: u16 = 1002;
pub const ID_AUTOSTOP: u16 = 1003;
pub const ID_STARTUP: u16 = 1004;
pub const ID_QUIT: u16 = 1005;
pub const ID_SETTINGS: u16 = 1006;
pub const ID_FOLLOW: u16 = 1007;
pub const ID_HISTORY: u16 = 1008;
pub const ID_LIVE: u16 = 1009;

pub struct Tray {
    hwnd: HWND,
    added: bool,
}

impl Tray {
    pub fn new(hwnd: HWND) -> Self {
        Self { hwnd, added: false }
    }

    pub fn add(&mut self) {
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = 1;
            nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.uCallbackMessage = WM_TRAY;
            nid.hIcon = app_icon(true);
            let tip = wide(&format!("{APP_NAME}  •  Ctrl+Shift+Space"));
            let n = tip.len().min(nid.szTip.len());
            nid.szTip[..n].copy_from_slice(&tip[..n]);
            Shell_NotifyIconW(NIM_ADD, &nid);
            self.added = true;
        }
    }

    pub fn remove(&mut self) {
        if !self.added {
            return;
        }
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.hwnd;
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        self.added = false;
    }

    pub fn popup(&self, languages: &str, auto_stop: bool, startup: bool, follow_focus: bool) {
        unsafe {
            let menu = CreatePopupMenu();
            append(menu, ID_DICTATE, "Dictate    Ctrl+Shift+Space", false);
            append(menu, ID_LIVE, "Live transcription", false);
            append(menu, ID_SETTINGS, "Settings…", false);
            append(menu, ID_HISTORY, "History…", false);
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            let label = format!("Languages: {languages}");
            append_disabled(menu, &label);
            append(menu, ID_DOWNLOAD_ALL, "Download all language packs", false);
            append(menu, ID_AUTOSTOP, "Stop automatically after a pause", auto_stop);
            append(menu, ID_STARTUP, "Start with Windows", startup);
            append(
                menu,
                ID_FOLLOW,
                "Type only new speech into each text box",
                follow_focus,
            );
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            append(menu, ID_QUIT, "Quit", false);

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.hwnd);
            TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_LEFTALIGN,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                std::ptr::null(),
            );
            DestroyMenu(menu);
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.remove();
    }
}

unsafe fn append(menu: HMENU, id: u16, label: &str, checked: bool) {
    let text = wide(label);
    let flags = MF_STRING | if checked { MF_CHECKED } else { 0 };
    AppendMenuW(menu, flags, id as usize, text.as_ptr());
}

unsafe fn append_disabled(menu: HMENU, label: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MF_DISABLED, MF_GRAYED};
    let text = wide(label);
    AppendMenuW(menu, MF_STRING | MF_DISABLED | MF_GRAYED, 0, text.as_ptr());
}
