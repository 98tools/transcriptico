use crate::history::{self, HistoryEntry};
use crate::theme::Theme;
use crate::winutil::{
    app_icon, apply_window_icons, delete_obj, font_regular, font_semibold, hiword, loword,
    prep_text, screen_size, solid_brush, wide, APP_NAME,
};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DrawTextW, EndPaint, FillRect,
    InvalidateRect, SelectObject, SetStretchBltMode, StretchBlt, DT_CENTER, DT_END_ELLIPSIS,
    DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, HDC, PAINTSTRUCT, SRCCOPY,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW, IsWindow,
    LoadCursorW, PostMessageW, RegisterClassW, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, IDC_ARROW, SWP_NOZORDER,
    SW_SHOW, WM_CLOSE, WM_ERASEBKGND, WM_LBUTTONUP, WM_MOUSEWHEEL, WM_NCDESTROY, WM_PAINT,
    WNDCLASSW, WS_OVERLAPPEDWINDOW,
};

const CLASS: &str = "transcripticoHistory";
const DWMWCP_ROUND: u32 = 2;

pub const WM_HISTORY_COPY: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 13;
pub const WM_HISTORY_INSERT: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 14;

struct HistoryState {
    entries: Vec<HistoryEntry>,
    selected: usize,
    scroll: i32,
    status: String,
}

pub struct HistoryWindow;

impl HistoryWindow {
    pub fn register() {
        unsafe {
            let hinstance = GetModuleHandleW(std::ptr::null());
            let class = wide(CLASS);
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(history_proc),
                hInstance: hinstance,
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                hIcon: app_icon(false),
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
        }
    }

    pub fn open(existing: HWND) -> HWND {
        unsafe {
            if !existing.is_null() && IsWindow(existing) != 0 {
                if let Some(state) = state_mut(existing) {
                    state.entries = history::load();
                    if state.selected >= state.entries.len() {
                        state.selected = 0;
                    }
                    state.status = status_for(&state.entries);
                }
                ShowWindow(existing, SW_SHOW);
                SetForegroundWindow(existing);
                InvalidateRect(existing, std::ptr::null(), 1);
                return existing;
            }
            let hinstance = GetModuleHandleW(std::ptr::null());
            let (sw, sh) = screen_size();
            let hwnd = CreateWindowExW(
                0,
                wide(CLASS).as_ptr(),
                wide(&format!("{APP_NAME} History")).as_ptr(),
                WS_OVERLAPPEDWINDOW,
                (sw - 640) / 2,
                (sh - 560) / 2,
                640,
                560,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinstance,
                std::ptr::null(),
            );
            let entries = history::load();
            let status = status_for(&entries);
            let state = Box::new(HistoryState {
                entries,
                selected: 0,
                scroll: 0,
                status,
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
            let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
            let w = (640.0 * dpi) as i32;
            let h = (560.0 * dpi) as i32;
            SetWindowPos(hwnd, std::ptr::null_mut(), (sw - w) / 2, (sh - h) / 2, w, h, SWP_NOZORDER);
            apply_chrome(hwnd, Theme::system().dark);
            apply_window_icons(hwnd);
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            hwnd
        }
    }

    pub fn is_open(hwnd: HWND) -> bool {
        !hwnd.is_null() && unsafe { IsWindow(hwnd) != 0 }
    }

    pub fn reload(hwnd: HWND) {
        if !Self::is_open(hwnd) {
            return;
        }
        unsafe {
            if let Some(state) = state_mut(hwnd) {
                state.entries = history::load();
                if state.selected >= state.entries.len() {
                    state.selected = 0;
                }
                state.status = status_for(&state.entries);
            }
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
    }

    pub fn selected_text(hwnd: HWND) -> Option<String> {
        unsafe {
            let state = state_mut(hwnd)?;
            state.entries.get(state.selected).map(|e| e.text.clone())
        }
    }

    pub fn set_status(hwnd: HWND, text: &str) {
        unsafe {
            if let Some(state) = state_mut(hwnd) {
                state.status = text.to_string();
            }
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
    }
}

fn status_for(entries: &[HistoryEntry]) -> String {
    if entries.is_empty() {
        "No saved dictation yet.".into()
    } else {
        format!("{} saved dictation{}.", entries.len(), if entries.len() == 1 { "" } else { "s" })
    }
}

unsafe fn apply_chrome(hwnd: HWND, dark: bool) {
    let dark_flag: i32 = if dark { 1 } else { 0 };
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
        &dark_flag as *const i32 as *const _,
        4,
    );
    let corner = DWMWCP_ROUND;
    DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE as u32,
        &corner as *const u32 as *const _,
        4,
    );
}

struct Layout {
    list: RECT,
    detail: RECT,
    copy: RECT,
    insert: RECT,
    delete: RECT,
    clear: RECT,
    close: RECT,
    row_h: i32,
}

fn layout(w: i32, h: i32, dpi: f32) -> Layout {
    let pad = (20.0 * dpi) as i32;
    let row_h = (52.0 * dpi) as i32;
    let list = RECT {
        left: pad,
        top: (72.0 * dpi) as i32,
        right: pad + (230.0 * dpi) as i32,
        bottom: h - (78.0 * dpi) as i32,
    };
    let detail = RECT {
        left: list.right + (12.0 * dpi) as i32,
        top: list.top,
        right: w - pad,
        bottom: list.bottom,
    };
    let bh = (32.0 * dpi) as i32;
    let top = h - pad - bh;
    let mut left = pad;
    let mut button = |width: f32| {
        let rc = RECT {
            left,
            top,
            right: left + (width * dpi) as i32,
            bottom: top + bh,
        };
        left = rc.right + (8.0 * dpi) as i32;
        rc
    };
    Layout {
        list,
        detail,
        copy: button(72.0),
        insert: button(78.0),
        delete: button(78.0),
        clear: button(78.0),
        close: RECT {
            left: w - pad - (78.0 * dpi) as i32,
            top,
            right: w - pad,
            bottom: top + bh,
        },
        row_h,
    }
}

unsafe extern "system" fn history_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_LBUTTONUP => {
            handle_click(hwnd, loword(lparam as u32), hiword(lparam as u32));
            0
        }
        WM_MOUSEWHEEL => {
            let delta = hiword(wparam as u32);
            if let Some(state) = state_mut(hwnd) {
                let step = if delta > 0 { -1 } else { 1 };
                let max_scroll = (state.entries.len() as i32 - 1).max(0);
                state.scroll = (state.scroll + step).clamp(0, max_scroll);
            }
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HistoryState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT {
        hdc: std::ptr::null_mut(),
        fErase: 0,
        rcPaint: RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        },
        fRestore: 0,
        fIncUpdate: 0,
        rgbReserved: [0; 32],
    };
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let mem = CreateCompatibleDC(hdc);
    let bmp = CreateCompatibleBitmap(hdc, rc.right, rc.bottom);
    let old = SelectObject(mem, bmp);
    draw(hwnd, mem, rc.right, rc.bottom);
    let _ = SetStretchBltMode(hdc, 3);
    StretchBlt(hdc, 0, 0, rc.right, rc.bottom, mem, 0, 0, rc.right, rc.bottom, SRCCOPY);
    SelectObject(mem, old);
    delete_obj(bmp);
    DeleteDC(mem);
    EndPaint(hwnd, &ps);
}

unsafe fn draw(hwnd: HWND, hdc: HDC, w: i32, h: i32) {
    let theme = Theme::system();
    let bg = solid_brush(theme.bg);
    let full = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    FillRect(hdc, &full, bg);
    delete_obj(bg);
    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let lay = layout(w, h, dpi);
    let title_font = font_semibold((22.0 * dpi) as i32);
    let body_font = font_regular((14.0 * dpi) as i32);
    let small_font = font_regular((12.0 * dpi) as i32);

    SelectObject(hdc, title_font);
    prep_text(hdc, theme.text);
    let mut title = RECT {
        left: (20.0 * dpi) as i32,
        top: (16.0 * dpi) as i32,
        right: w - (20.0 * dpi) as i32,
        bottom: (46.0 * dpi) as i32,
    };
    let title_w = wide("History");
    DrawTextW(
        hdc,
        title_w.as_ptr(),
        -1,
        &mut title,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );

    let panel = solid_brush(theme.bg_elev);
    FillRect(hdc, &lay.list, panel);
    FillRect(hdc, &lay.detail, panel);
    delete_obj(panel);

    if let Some(state) = state_mut(hwnd) {
        SelectObject(hdc, small_font);
        prep_text(hdc, theme.muted);
        let mut hint = RECT {
            left: (20.0 * dpi) as i32,
            top: (46.0 * dpi) as i32,
            right: w - (20.0 * dpi) as i32,
            bottom: (68.0 * dpi) as i32,
        };
        let hint_w = wide(&state.status);
        DrawTextW(
            hdc,
            hint_w.as_ptr(),
            -1,
            &mut hint,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        let visible = ((lay.list.bottom - lay.list.top) / lay.row_h).max(1);
        let max_scroll = (state.entries.len() as i32 - visible).max(0);
        state.scroll = state.scroll.clamp(0, max_scroll);
        for row in 0..visible {
            let index = (state.scroll + row) as usize;
            let Some(entry) = state.entries.get(index) else {
                break;
            };
            let top = lay.list.top + row * lay.row_h;
            if index == state.selected {
                let sel = solid_brush(theme.accent);
                let rc = RECT {
                    left: lay.list.left,
                    top,
                    right: lay.list.right,
                    bottom: top + lay.row_h,
                };
                FillRect(hdc, &rc, sel);
                delete_obj(sel);
            }
            let fg = if index == state.selected {
                if theme.dark {
                    crate::winutil::rgb(8, 24, 36)
                } else {
                    theme.accent_text
                }
            } else {
                theme.text
            };
            let time_fg = if index == state.selected {
                fg
            } else {
                theme.muted
            };
            SelectObject(hdc, small_font);
            prep_text(hdc, time_fg);
            let mut when = RECT {
                left: lay.list.left + (10.0 * dpi) as i32,
                top: top + (4.0 * dpi) as i32,
                right: lay.list.right - (8.0 * dpi) as i32,
                bottom: top + (22.0 * dpi) as i32,
            };
            let when_w = wide(&entry.when);
            DrawTextW(
                hdc,
                when_w.as_ptr(),
                -1,
                &mut when,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(hdc, body_font);
            prep_text(hdc, fg);
            let mut preview = RECT {
                left: lay.list.left + (10.0 * dpi) as i32,
                top: top + (22.0 * dpi) as i32,
                right: lay.list.right - (8.0 * dpi) as i32,
                bottom: top + lay.row_h - (4.0 * dpi) as i32,
            };
            let preview_w = wide(entry.text.trim());
            DrawTextW(
                hdc,
                preview_w.as_ptr(),
                -1,
                &mut preview,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
        }

        if let Some(entry) = state.entries.get(state.selected) {
            SelectObject(hdc, body_font);
            prep_text(hdc, theme.text);
            let mut detail = RECT {
                left: lay.detail.left + (12.0 * dpi) as i32,
                top: lay.detail.top + (12.0 * dpi) as i32,
                right: lay.detail.right - (12.0 * dpi) as i32,
                bottom: lay.detail.bottom - (12.0 * dpi) as i32,
            };
            let text = wide(&entry.text);
            DrawTextW(
                hdc,
                text.as_ptr(),
                -1,
                &mut detail,
                DT_LEFT | DT_WORDBREAK | DT_NOPREFIX,
            );
        }

        draw_pill(hdc, lay.copy, "Copy", theme.bg_elev, theme.text, body_font);
        draw_pill(hdc, lay.insert, "Insert", theme.accent, theme.accent_text, body_font);
        draw_pill(hdc, lay.delete, "Delete", theme.bg_elev, theme.text, body_font);
        draw_pill(hdc, lay.clear, "Clear", theme.bg_elev, theme.text, body_font);
        draw_pill(hdc, lay.close, "Close", theme.bg_elev, theme.text, body_font);
    }

    delete_obj(title_font);
    delete_obj(body_font);
    delete_obj(small_font);
}

unsafe fn draw_pill(
    hdc: HDC,
    rc: RECT,
    label: &str,
    bg: u32,
    fg: u32,
    font: windows_sys::Win32::Graphics::Gdi::HFONT,
) {
    let brush = solid_brush(bg);
    FillRect(hdc, &rc, brush);
    delete_obj(brush);
    SelectObject(hdc, font);
    prep_text(hdc, fg);
    let mut text = rc;
    let t = wide(label);
    DrawTextW(
        hdc,
        t.as_ptr(),
        -1,
        &mut text,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
}

unsafe fn handle_click(hwnd: HWND, x: i32, y: i32) {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let lay = layout(rc.right, rc.bottom, dpi);
    let parent = crate::APP_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
    let Some(state) = state_mut(hwnd) else {
        return;
    };
    if hit(lay.list, x, y) {
        let row = (y - lay.list.top) / lay.row_h;
        let index = (state.scroll + row) as usize;
        if index < state.entries.len() {
            state.selected = index;
        }
    } else if hit(lay.copy, x, y) {
        PostMessageW(parent, WM_HISTORY_COPY, hwnd as usize, 0);
    } else if hit(lay.insert, x, y) {
        PostMessageW(parent, WM_HISTORY_INSERT, hwnd as usize, 0);
    } else if hit(lay.delete, x, y) {
        let index = state.selected;
        state.entries = history::remove(index);
        if state.selected >= state.entries.len() {
            state.selected = state.entries.len().saturating_sub(1);
        }
        state.status = status_for(&state.entries);
    } else if hit(lay.clear, x, y) {
        history::clear();
        state.entries.clear();
        state.selected = 0;
        state.scroll = 0;
        state.status = status_for(&state.entries);
    } else if hit(lay.close, x, y) {
        DestroyWindow(hwnd);
        return;
    }
    InvalidateRect(hwnd, std::ptr::null(), 0);
}

fn hit(rc: RECT, x: i32, y: i32) -> bool {
    x >= rc.left && x <= rc.right && y >= rc.top && y <= rc.bottom
}

unsafe fn state_mut(hwnd: HWND) -> Option<&'static mut HistoryState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut HistoryState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}
