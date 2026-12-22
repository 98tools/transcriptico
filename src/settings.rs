use crate::config::Config;
use crate::models::{self, LANGUAGES};
use crate::winutil::{screen_size, wide};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{CreateFontW, DEFAULT_CHARSET, FW_NORMAL};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, ICC_BAR_CLASSES, ICC_LISTVIEW_CLASSES, INITCOMMONCONTROLSEX,
    LVCF_TEXT, LVCF_WIDTH, LVCOLUMNW, LVIF_TEXT, LVITEMW, LVM_GETITEMSTATE, LVM_INSERTCOLUMNW,
    LVM_INSERTITEMW, LVM_SETITEMSTATE, LVM_SETITEMTEXTW, LVS_EX_CHECKBOXES, LVS_EX_FULLROWSELECT,
    LVS_REPORT, LVM_SETEXTENDEDLISTVIEWSTYLE, LVIS_STATEIMAGEMASK, TBS_AUTOTICKS, TBM_GETPOS,
    TBM_SETPOS, TBM_SETRANGE, TRACKBAR_CLASSW, WC_LISTVIEWW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetDlgItem, GetWindowTextW, LoadCursorW,
    RegisterClassW, SendMessageW, SetForegroundWindow, SetWindowTextW, ShowWindow, BM_GETCHECK,
    BM_SETCHECK, BS_AUTOCHECKBOX, BST_CHECKED, CS_HREDRAW, CS_VREDRAW, ES_AUTOHSCROLL, ES_NUMBER,
    HMENU, IDC_ARROW, SW_SHOW, WM_CLOSE, WM_COMMAND, WM_HSCROLL, WS_BORDER, WS_CHILD,
    WS_EX_CLIENTEDGE, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE, WNDCLASSW,
};

const CLASS: &str = "TinyDictationSettings";
const IDC_LIST: i32 = 2001;
const IDC_DOWNLOAD: i32 = 2002;
const IDC_SAVE: i32 = 2003;
const IDC_CLOSE: i32 = 2004;
const IDC_AUTOSTOP: i32 = 2005;
const IDC_STARTUP: i32 = 2006;
const IDC_SLIDER: i32 = 2007;
const IDC_SECONDS: i32 = 2008;
const IDC_STATUS: i32 = 2009;
const IDC_HINT: i32 = 2010;

pub const WM_SETTINGS_SAVE: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 6;
pub const WM_SETTINGS_DOWNLOAD: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 7;

pub struct SettingsWindow {
    pub hwnd: HWND,
}

impl SettingsWindow {
    pub fn register() {
        unsafe {
            let icc = INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_LISTVIEW_CLASSES | ICC_BAR_CLASSES,
            };
            InitCommonControlsEx(&icc);
            let hinstance = GetModuleHandleW(std::ptr::null());
            let class = wide(CLASS);
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(settings_proc),
                hInstance: hinstance,
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                hbrBackground: (windows_sys::Win32::Graphics::Gdi::COLOR_WINDOW + 1) as _,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
        }
    }

    pub fn open(existing: HWND, config: &Config) -> HWND {
        unsafe {
            if !existing.is_null()
                && windows_sys::Win32::UI::WindowsAndMessaging::IsWindow(existing) != 0
            {
                ShowWindow(existing, SW_SHOW);
                SetForegroundWindow(existing);
                fill_from_config(existing, config);
                return existing;
            }
            let hinstance = GetModuleHandleW(std::ptr::null());
            let (sw, sh) = screen_size();
            let w = 680;
            let h = 640;
            let hwnd = CreateWindowExW(
                0,
                wide(CLASS).as_ptr(),
                wide("Tiny Dictation Settings").as_ptr(),
                WS_OVERLAPPEDWINDOW,
                (sw - w) / 2,
                (sh - h) / 2,
                w,
                h,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinstance,
                std::ptr::null(),
            );
            build_controls(hwnd);
            fill_from_config(hwnd, config);
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            hwnd
        }
    }

    pub fn refresh_status(hwnd: HWND) {
        if hwnd.is_null() {
            return;
        }
        unsafe { refresh_list_status(hwnd) }
    }

    pub fn set_status(hwnd: HWND, text: &str) {
        if hwnd.is_null() {
            return;
        }
        unsafe {
            SetWindowTextW(GetDlgItem(hwnd, IDC_STATUS), wide(text).as_ptr());
        }
    }

    pub fn read_config(hwnd: HWND, base: &Config) -> Config {
        let mut cfg = base.clone();
        unsafe {
            cfg.preferred_languages = checked_languages(hwnd);
            cfg.auto_stop = is_checked(hwnd, IDC_AUTOSTOP);
            cfg.start_with_windows = is_checked(hwnd, IDC_STARTUP);
            cfg.silence_seconds = read_seconds(hwnd);
            cfg.normalize();
        }
        cfg
    }

    pub fn checked_packs(hwnd: HWND) -> Vec<String> {
        unsafe {
            let mut packs = Vec::new();
            for code in checked_languages(hwnd) {
                if let Some(pack) = models::pack_for_lang(&code) {
                    if !packs.iter().any(|p| p == pack) {
                        packs.push(pack.to_string());
                    }
                }
            }
            packs
        }
    }
}

unsafe fn build_controls(hwnd: HWND) {
    let hinstance = GetModuleHandleW(std::ptr::null());
    let font = CreateFontW(
        -16,
        0,
        0,
        0,
        FW_NORMAL as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        0,
        0,
        wide("Segoe UI").as_ptr(),
    );

    create_child(
        hwnd,
        "STATIC",
        "Check the languages you speak. Detection will only choose among those.",
        16,
        14,
        630,
        22,
        IDC_HINT,
        0,
        font,
    );
    let list = CreateWindowExW(
        WS_EX_CLIENTEDGE,
        WC_LISTVIEWW,
        wide("").as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | LVS_REPORT,
        16,
        42,
        632,
        360,
        hwnd,
        IDC_LIST as HMENU,
        hinstance,
        std::ptr::null(),
    );
    SendMessageW(
        list,
        LVM_SETEXTENDEDLISTVIEWSTYLE,
        0,
        (LVS_EX_CHECKBOXES | LVS_EX_FULLROWSELECT) as isize,
    );
    insert_column(list, 0, "Language", 220);
    insert_column(list, 1, "Code", 80);
    insert_column(list, 2, "Model pack", 160);
    insert_column(list, 3, "Status", 140);
    SendMessageW(list, 0x0030, font as usize, 1); // WM_SETFONT

    create_child(
        hwnd,
        "BUTTON",
        "Download checked languages",
        16,
        412,
        230,
        30,
        IDC_DOWNLOAD,
        WS_TABSTOP,
        font,
    );
    create_child(
        hwnd,
        "BUTTON",
        "Stop automatically after silence",
        16,
        456,
        280,
        24,
        IDC_AUTOSTOP,
        BS_AUTOCHECKBOX as u32 | WS_TABSTOP,
        font,
    );
    create_child(
        hwnd,
        "STATIC",
        "Wait this many seconds after I stop talking:",
        16,
        488,
        320,
        22,
        0,
        0,
        font,
    );
    let slider = CreateWindowExW(
        0,
        TRACKBAR_CLASSW,
        wide("").as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | TBS_AUTOTICKS,
        16,
        512,
        420,
        32,
        hwnd,
        IDC_SLIDER as HMENU,
        hinstance,
        std::ptr::null(),
    );
    SendMessageW(slider, TBM_SETRANGE, 1, 1 | (60 << 16));
    create_child(
        hwnd,
        "EDIT",
        "3",
        450,
        512,
        50,
        26,
        IDC_SECONDS,
        (ES_NUMBER | ES_AUTOHSCROLL) as u32 | WS_TABSTOP | WS_BORDER,
        font,
    );
    create_child(hwnd, "STATIC", "sec", 506, 516, 40, 22, 0, 0, font);
    create_child(
        hwnd,
        "BUTTON",
        "Start with Windows",
        16,
        552,
        200,
        24,
        IDC_STARTUP,
        BS_AUTOCHECKBOX as u32 | WS_TABSTOP,
        font,
    );
    create_child(
        hwnd,
        "STATIC",
        "",
        16,
        580,
        420,
        22,
        IDC_STATUS,
        0,
        font,
    );
    create_child(
        hwnd,
        "BUTTON",
        "Save",
        456,
        548,
        90,
        32,
        IDC_SAVE,
        WS_TABSTOP,
        font,
    );
    create_child(
        hwnd,
        "BUTTON",
        "Close",
        556,
        548,
        90,
        32,
        IDC_CLOSE,
        WS_TABSTOP,
        font,
    );
}

unsafe fn create_child(
    parent: HWND,
    class: &str,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: i32,
    extra_style: u32,
    font: windows_sys::Win32::Graphics::Gdi::HFONT,
) -> HWND {
    let hwnd = CreateWindowExW(
        0,
        wide(class).as_ptr(),
        wide(text).as_ptr(),
        WS_CHILD | WS_VISIBLE | extra_style,
        x,
        y,
        w,
        h,
        parent,
        id as HMENU,
        GetModuleHandleW(std::ptr::null()),
        std::ptr::null(),
    );
    SendMessageW(hwnd, 0x0030, font as usize, 1);
    hwnd
}

unsafe fn insert_column(list: HWND, index: i32, title: &str, width: i32) {
    let mut text = wide(title);
    let mut col = LVCOLUMNW {
        mask: LVCF_TEXT | LVCF_WIDTH,
        cx: width,
        pszText: text.as_mut_ptr(),
        ..Default::default()
    };
    SendMessageW(
        list,
        LVM_INSERTCOLUMNW,
        index as usize,
        &mut col as *mut _ as isize,
    );
}

unsafe fn fill_from_config(hwnd: HWND, config: &Config) {
    let list = GetDlgItem(hwnd, IDC_LIST);
    SendMessageW(list, 0x1009, 0, 0); // LVM_DELETEALLITEMS
    for (i, (code, name, pack)) in LANGUAGES.iter().enumerate() {
        let mut name_w = wide(name);
        let mut item = LVITEMW {
            mask: LVIF_TEXT,
            iItem: i as i32,
            pszText: name_w.as_mut_ptr(),
            ..Default::default()
        };
        SendMessageW(list, LVM_INSERTITEMW, 0, &mut item as *mut _ as isize);
        set_subitem(list, i as i32, 1, code);
        set_subitem(list, i as i32, 2, pack);
        let status = if models::pack_ready(pack) {
            "Downloaded"
        } else {
            "Not downloaded"
        };
        set_subitem(list, i as i32, 3, status);
        let checked = config.preferred_languages.iter().any(|c| c == code)
            || (config.preferred_languages.is_empty() && models::pack_ready(pack));
        set_check(list, i as i32, checked);
    }
    set_checked(hwnd, IDC_AUTOSTOP, config.auto_stop);
    set_checked(hwnd, IDC_STARTUP, config.start_with_windows);
    let secs = config.silence_seconds.round() as i32;
    SendMessageW(GetDlgItem(hwnd, IDC_SLIDER), TBM_SETPOS, 1, secs as isize);
    SetWindowTextW(
        GetDlgItem(hwnd, IDC_SECONDS),
        wide(&secs.to_string()).as_ptr(),
    );
    SetWindowTextW(
        GetDlgItem(hwnd, IDC_STATUS),
        wide("Save to keep these languages and the silence timeout.").as_ptr(),
    );
}

unsafe fn refresh_list_status(hwnd: HWND) {
    let list = GetDlgItem(hwnd, IDC_LIST);
    for (i, (_, _, pack)) in LANGUAGES.iter().enumerate() {
        let status = if models::pack_ready(pack) {
            "Downloaded"
        } else {
            "Not downloaded"
        };
        set_subitem(list, i as i32, 3, status);
    }
}

unsafe fn set_subitem(list: HWND, item: i32, sub: i32, text: &str) {
    let mut wide_text = wide(text);
    let mut lv = LVITEMW {
        iSubItem: sub,
        pszText: wide_text.as_mut_ptr(),
        ..Default::default()
    };
    SendMessageW(
        list,
        LVM_SETITEMTEXTW,
        item as usize,
        &mut lv as *mut _ as isize,
    );
}

unsafe fn set_check(list: HWND, item: i32, checked: bool) {
    let mut lv = LVITEMW {
        stateMask: LVIS_STATEIMAGEMASK,
        state: (if checked { 2 } else { 1 }) << 12,
        ..Default::default()
    };
    SendMessageW(
        list,
        LVM_SETITEMSTATE,
        item as usize,
        &mut lv as *mut _ as isize,
    );
}

unsafe fn is_item_checked(list: HWND, item: i32) -> bool {
    let state = SendMessageW(
        list,
        LVM_GETITEMSTATE,
        item as usize,
        LVIS_STATEIMAGEMASK as isize,
    );
    ((state >> 12) - 1) != 0
}

unsafe fn checked_languages(hwnd: HWND) -> Vec<String> {
    let list = GetDlgItem(hwnd, IDC_LIST);
    let mut out = Vec::new();
    for (i, (code, _, _)) in LANGUAGES.iter().enumerate() {
        if is_item_checked(list, i as i32) {
            out.push((*code).to_string());
        }
    }
    out
}

unsafe fn is_checked(hwnd: HWND, id: i32) -> bool {
    SendMessageW(GetDlgItem(hwnd, id), BM_GETCHECK, 0, 0) as u32 == BST_CHECKED
}

unsafe fn set_checked(hwnd: HWND, id: i32, checked: bool) {
    SendMessageW(
        GetDlgItem(hwnd, id),
        BM_SETCHECK,
        if checked { BST_CHECKED as usize } else { 0 },
        0,
    );
}

unsafe fn read_seconds(hwnd: HWND) -> f32 {
    let mut buf = [0u16; 16];
    GetWindowTextW(GetDlgItem(hwnd, IDC_SECONDS), buf.as_mut_ptr(), 16);
    let text = String::from_utf16_lossy(&buf)
        .trim_end_matches('\0')
        .trim()
        .to_string();
    text.parse::<f32>().unwrap_or(3.0).clamp(1.0, 60.0)
}

unsafe fn sync_seconds_from_slider(hwnd: HWND) {
    let pos = SendMessageW(GetDlgItem(hwnd, IDC_SLIDER), TBM_GETPOS, 0, 0) as i32;
    SetWindowTextW(
        GetDlgItem(hwnd, IDC_SECONDS),
        wide(&pos.to_string()).as_ptr(),
    );
}

unsafe extern "system" fn settings_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_HSCROLL => {
            sync_seconds_from_slider(hwnd);
            0
        }
        WM_COMMAND => {
            let id = (wparam as u32 & 0xFFFF) as i32;
            let parent = crate::APP_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
            match id {
                IDC_SAVE => {
                    windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                        parent,
                        WM_SETTINGS_SAVE,
                        hwnd as usize,
                        0,
                    );
                }
                IDC_DOWNLOAD => {
                    windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                        parent,
                        WM_SETTINGS_DOWNLOAD,
                        hwnd as usize,
                        0,
                    );
                }
                IDC_CLOSE => {
                    DestroyWindow(hwnd);
                }
                IDC_SECONDS => {
                    let secs = read_seconds(hwnd).round() as i32;
                    SendMessageW(GetDlgItem(hwnd, IDC_SLIDER), TBM_SETPOS, 1, secs as isize);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
