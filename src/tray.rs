use crate::models::LANGUAGES;
use crate::winutil::wide;
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, LoadIconW, SetForegroundWindow,
    TrackPopupMenu, HMENU, IDI_APPLICATION, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, WM_APP,
};

pub const WM_TRAY: u32 = WM_APP + 3;
pub const ID_DICTATE: u16 = 1001;
pub const ID_LANG_AUTO: u16 = 1100;
pub const ID_LANG_BASE: u16 = 1200;
pub const ID_DOWNLOAD_ALL: u16 = 1002;
pub const ID_AUTOSTOP: u16 = 1003;
pub const ID_STARTUP: u16 = 1004;
pub const ID_QUIT: u16 = 1005;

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
            nid.hIcon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
            let tip = wide("Tiny Dictation  •  Ctrl+Shift+Space");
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

    pub fn popup(&self, language: &str, auto_stop: bool, startup: bool) {
        unsafe {
            let menu = CreatePopupMenu();
            append(menu, ID_DICTATE, "Dictate    Ctrl+Shift+Space", false);
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

            let lang_menu = CreatePopupMenu();
            append(
                lang_menu,
                ID_LANG_AUTO,
                "Auto-detect (tinylid)",
                language == "auto",
            );
            AppendMenuW(lang_menu, MF_SEPARATOR, 0, std::ptr::null());
            for (i, (code, name, _)) in LANGUAGES.iter().enumerate() {
                if i >= 40 {
                    break;
                }
                append(
                    lang_menu,
                    ID_LANG_BASE + i as u16,
                    name,
                    language == *code,
                );
            }
            let lang_label = wide("Language");
            AppendMenuW(menu, MF_POPUP, lang_menu as usize, lang_label.as_ptr());

            append(menu, ID_DOWNLOAD_ALL, "Download all language packs", false);
            append(menu, ID_AUTOSTOP, "Stop automatically after a pause", auto_stop);
            append(menu, ID_STARTUP, "Start with Windows", startup);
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
