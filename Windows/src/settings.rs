use crate::config::{AudioSource, Config};
use crate::models::{self, LANGUAGES};
use crate::theme::Theme;
use crate::winutil::{
    app_icon, apply_window_icons, delete_obj, font_icon, font_regular, font_semibold, hiword,
    loword, prep_text, solid_brush, wide, work_area, APP_NAME,
};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DrawTextW, EndPaint, FillRect,
    IntersectClipRect, InvalidateRect, RestoreDC, SaveDC, SelectObject, SetStretchBltMode, StretchBlt,
    DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, HDC, PAINTSTRUCT, SRCCOPY,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW, IsWindow,
    LoadCursorW, PostMessageW, RegisterClassW, SetForegroundWindow, SetWindowLongPtrW, ShowWindow,
    CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, IDC_ARROW, SW_SHOW, WM_CHAR, WM_CLOSE, WM_ERASEBKGND,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WNDCLASSW,
    WS_OVERLAPPEDWINDOW,
};

const CLASS: &str = "transcripticoSettings";
const DWMWCP_ROUND: u32 = 2;

pub const WM_SETTINGS_SAVE: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 6;
pub const WM_SETTINGS_DOWNLOAD: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 7;
pub const WM_SETTINGS_HISTORY: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 16;

struct SettingsState {
    langs: Vec<bool>,
    order: Vec<usize>,
    /// Languages that were already selected when Settings opened. They stay
    /// above the divider until Settings is opened again.
    pinned: usize,
    auto_stop: bool,
    start_with_windows: bool,
    follow_focus: bool,
    refocus_target: bool,
    save_history: bool,
    dictate_source: AudioSource,
    listen_source: AudioSource,
    silence_seconds: f32,
    scroll: i32,
    status: String,
    dragging_slider: bool,
    dragging_scroll: bool,
    scroll_grab: i32,
}

pub struct SettingsWindow;

impl SettingsWindow {
    pub fn register() {
        unsafe {
            let hinstance = GetModuleHandleW(std::ptr::null());
            let class = wide(CLASS);
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(settings_proc),
                hInstance: hinstance,
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                hIcon: app_icon(false),
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
        }
    }

    pub fn open(existing: HWND, config: &Config) -> HWND {
        unsafe {
            if !existing.is_null() && IsWindow(existing) != 0 {
                ShowWindow(existing, SW_SHOW);
                SetForegroundWindow(existing);
                fill_from_config(existing, config);
                return existing;
            }
            let hinstance = GetModuleHandleW(std::ptr::null());
            let area = work_area();
            let hwnd = CreateWindowExW(
                0,
                wide(CLASS).as_ptr(),
                wide(&format!("{APP_NAME} Settings")).as_ptr(),
                WS_OVERLAPPEDWINDOW,
                area.left + 40,
                area.top + 40,
                560,
                640,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinstance,
                std::ptr::null(),
            );
            let state = Box::new(state_from_config(config));
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);
            let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
            let margin = (16.0 * dpi) as i32;
            let scaled_w = ((560.0 * dpi) as i32).min(area.right - area.left - margin);
            let scaled_h = ((950.0 * dpi) as i32).min(area.bottom - area.top - margin);
            windows_sys::Win32::UI::WindowsAndMessaging::SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                area.left + ((area.right - area.left) - scaled_w) / 2,
                area.top + ((area.bottom - area.top) - scaled_h) / 2,
                scaled_w,
                scaled_h,
                windows_sys::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
            );
            apply_chrome(hwnd, Theme::system().dark);
            apply_window_icons(hwnd);
            fill_from_config(hwnd, config);
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            hwnd
        }
    }

    pub fn is_open(hwnd: HWND) -> bool {
        !hwnd.is_null() && unsafe { IsWindow(hwnd) != 0 }
    }

    pub fn refresh_status(hwnd: HWND) {
        if Self::is_open(hwnd) {
            unsafe {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
    }

    pub fn set_status(hwnd: HWND, text: &str) {
        if !Self::is_open(hwnd) {
            return;
        }
        unsafe {
            if let Some(state) = state_mut(hwnd) {
                state.status = text.to_string();
            }
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
    }

    pub fn read_config(hwnd: HWND, base: &Config) -> Config {
        let mut cfg = base.clone();
        unsafe {
            if let Some(state) = state_mut(hwnd) {
                cfg.preferred_languages = LANGUAGES
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| state.langs.get(*i).copied().unwrap_or(false))
                    .map(|(_, (code, _, _))| (*code).to_string())
                    .collect();
                cfg.auto_stop = state.auto_stop;
                cfg.start_with_windows = state.start_with_windows;
                cfg.follow_focus = state.follow_focus;
                cfg.refocus_target = state.refocus_target;
                cfg.save_history = state.save_history;
                cfg.dictate_source = state.dictate_source;
                cfg.listen_source = state.listen_source;
                cfg.silence_seconds = state.silence_seconds;
                cfg.normalize();
            }
        }
        cfg
    }

    pub fn checked_packs(hwnd: HWND) -> Vec<String> {
        unsafe {
            let mut packs = Vec::new();
            if let Some(state) = state_mut(hwnd) {
                for (i, (code, _, _)) in LANGUAGES.iter().enumerate() {
                    if !state.langs.get(i).copied().unwrap_or(false) {
                        continue;
                    }
                    if let Some(pack) = models::pack_for_lang(code) {
                        if !packs.iter().any(|p| p == pack) {
                            packs.push(pack.to_string());
                        }
                    }
                }
            }
            packs
        }
    }
}

fn state_from_config(config: &Config) -> SettingsState {
    let langs: Vec<bool> = LANGUAGES
        .iter()
        .map(|(code, _, pack)| {
            config.preferred_languages.iter().any(|c| c == code)
                || (config.preferred_languages.is_empty() && models::pack_ready(pack))
        })
        .collect();
    let order = language_order(&langs);
    let pinned = langs.iter().filter(|checked| **checked).count();
    SettingsState {
        langs,
        order,
        pinned,
        auto_stop: config.auto_stop,
        start_with_windows: config.start_with_windows,
        follow_focus: config.follow_focus,
        refocus_target: config.refocus_target,
        save_history: config.save_history,
        dictate_source: config.dictate_source,
        listen_source: config.listen_source,
        silence_seconds: config.silence_seconds,
        scroll: 0,
        status: "Save to keep these languages, silence timeout, and history.".into(),
        dragging_slider: false,
        dragging_scroll: false,
        scroll_grab: 0,
    }
}

fn language_order(langs: &[bool]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..LANGUAGES.len()).collect();
    order.sort_by_key(|&index| (!langs.get(index).copied().unwrap_or(false), index));
    order
}

unsafe fn fill_from_config(hwnd: HWND, config: &Config) {
    if let Some(state) = state_mut(hwnd) {
        *state = state_from_config(config);
        state.scroll = 0;
    }
    apply_chrome(hwnd, Theme::system().dark);
    InvalidateRect(hwnd, std::ptr::null(), 1);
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
    download: RECT,
    auto_stop: RECT,
    slider: RECT,
    startup: RECT,
    follow: RECT,
    refocus: RECT,
    history: RECT,
    dictate_label: RECT,
    dictate_mic: RECT,
    dictate_pc: RECT,
    listen_label: RECT,
    listen_mic: RECT,
    listen_pc: RECT,
    open_history: RECT,
    save: RECT,
    close: RECT,
    row_h: i32,
}

fn layout(w: i32, h: i32, dpi: f32) -> Layout {
    let pad = (20.0 * dpi) as i32;
    let row_h = (30.0 * dpi) as i32;
    let list_top = (78.0 * dpi) as i32;
    let reserved_below = (580.0 * dpi) as i32;
    let rows = ((h - list_top - reserved_below) / row_h).clamp(4, 8);
    let list_bottom = list_top + row_h * rows;
    Layout {
        list: RECT {
            left: pad,
            top: list_top,
            right: w - pad,
            bottom: list_bottom,
        },
        download: RECT {
            left: pad,
            top: list_bottom + (12.0 * dpi) as i32,
            right: pad + (210.0 * dpi) as i32,
            bottom: list_bottom + (44.0 * dpi) as i32,
        },
        auto_stop: RECT {
            left: pad,
            top: list_bottom + (64.0 * dpi) as i32,
            right: w - pad,
            bottom: list_bottom + (92.0 * dpi) as i32,
        },
        slider: RECT {
            left: pad,
            top: list_bottom + (104.0 * dpi) as i32,
            right: w - pad - (64.0 * dpi) as i32,
            bottom: list_bottom + (128.0 * dpi) as i32,
        },
        startup: RECT {
            left: pad,
            top: list_bottom + (148.0 * dpi) as i32,
            right: w - pad,
            bottom: list_bottom + (176.0 * dpi) as i32,
        },
        follow: RECT {
            left: pad,
            top: list_bottom + (184.0 * dpi) as i32,
            right: w - pad,
            bottom: list_bottom + (212.0 * dpi) as i32,
        },
        refocus: RECT {
            left: pad,
            top: list_bottom + (220.0 * dpi) as i32,
            right: w - pad,
            bottom: list_bottom + (248.0 * dpi) as i32,
        },
        history: RECT {
            left: pad,
            top: list_bottom + (256.0 * dpi) as i32,
            right: w - pad,
            bottom: list_bottom + (284.0 * dpi) as i32,
        },
        dictate_label: RECT {
            left: pad,
            top: list_bottom + (292.0 * dpi) as i32,
            right: w - pad,
            bottom: list_bottom + (312.0 * dpi) as i32,
        },
        dictate_mic: RECT {
            left: pad,
            top: list_bottom + (316.0 * dpi) as i32,
            right: (w / 2) - (6.0 * dpi) as i32,
            bottom: list_bottom + (360.0 * dpi) as i32,
        },
        dictate_pc: RECT {
            left: (w / 2) + (6.0 * dpi) as i32,
            top: list_bottom + (316.0 * dpi) as i32,
            right: w - pad,
            bottom: list_bottom + (360.0 * dpi) as i32,
        },
        listen_label: RECT {
            left: pad,
            top: list_bottom + (368.0 * dpi) as i32,
            right: w - pad,
            bottom: list_bottom + (388.0 * dpi) as i32,
        },
        listen_mic: RECT {
            left: pad,
            top: list_bottom + (392.0 * dpi) as i32,
            right: (w / 2) - (6.0 * dpi) as i32,
            bottom: list_bottom + (436.0 * dpi) as i32,
        },
        listen_pc: RECT {
            left: (w / 2) + (6.0 * dpi) as i32,
            top: list_bottom + (392.0 * dpi) as i32,
            right: w - pad,
            bottom: list_bottom + (436.0 * dpi) as i32,
        },
        open_history: RECT {
            left: pad,
            top: list_bottom + (448.0 * dpi) as i32,
            right: pad + (150.0 * dpi) as i32,
            bottom: list_bottom + (480.0 * dpi) as i32,
        },
        save: RECT {
            left: w - pad - (188.0 * dpi) as i32,
            top: h - pad - (34.0 * dpi) as i32,
            right: w - pad - (98.0 * dpi) as i32,
            bottom: h - pad,
        },
        close: RECT {
            left: w - pad - (90.0 * dpi) as i32,
            top: h - pad - (34.0 * dpi) as i32,
            right: w - pad,
            bottom: h - pad,
        },
        row_h,
    }
}

unsafe extern "system" fn settings_proc(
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
        WM_LBUTTONDOWN => {
            let x = loword(lparam as u32);
            let y = hiword(lparam as u32);
            if begin_scroll_drag(hwnd, x, y) {
                SetCapture(hwnd);
            } else if slider_hit(hwnd, x, y) {
                if let Some(state) = state_mut(hwnd) {
                    state.dragging_slider = true;
                }
                SetCapture(hwnd);
                set_slider_from_x(hwnd, x);
            }
            0
        }
        WM_MOUSEMOVE => {
            let dragging_scroll = state_mut(hwnd)
                .map(|s| s.dragging_scroll)
                .unwrap_or(false);
            let dragging_slider = state_mut(hwnd)
                .map(|s| s.dragging_slider)
                .unwrap_or(false);
            if dragging_scroll {
                drag_scroll_to(hwnd, hiword(lparam as u32));
            } else if dragging_slider {
                set_slider_from_x(hwnd, loword(lparam as u32));
            }
            0
        }
        WM_LBUTTONUP => {
            let x = loword(lparam as u32);
            let y = hiword(lparam as u32);
            if let Some(state) = state_mut(hwnd) {
                if state.dragging_slider || state.dragging_scroll {
                    state.dragging_slider = false;
                    state.dragging_scroll = false;
                    ReleaseCapture();
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
            }
            handle_click(hwnd, x, y);
            0
        }
        WM_MOUSEWHEEL => {
            let delta = hiword(wparam as u32);
            let max_scroll = max_lang_scroll(hwnd);
            let step = if delta > 0 {
                -wheel_step(hwnd)
            } else {
                wheel_step(hwnd)
            };
            if let Some(state) = state_mut(hwnd) {
                state.scroll = (state.scroll + step).clamp(0, max_scroll);
            }
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_CHAR => {
            if let Some(state) = state_mut(hwnd) {
                let ch = wparam as u32;
                if (b'0' as u32..=b'9' as u32).contains(&ch) {
                    let digit = (ch - b'0' as u32) as f32;
                    let next = if state.silence_seconds >= 10.0 {
                        digit
                    } else {
                        state.silence_seconds * 10.0 + digit
                    };
                    state.silence_seconds = next.clamp(1.0, 60.0);
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                } else if ch == 8 {
                    state.silence_seconds = (state.silence_seconds / 10.0).floor().max(1.0);
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        windows_sys::Win32::UI::WindowsAndMessaging::WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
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
    let w = rc.right;
    let h = rc.bottom;
    let mem = CreateCompatibleDC(hdc);
    let bmp = CreateCompatibleBitmap(hdc, w, h);
    let old = SelectObject(mem, bmp);
    draw(hwnd, mem, w, h);
    let _ = SetStretchBltMode(hdc, 3);
    StretchBlt(hdc, 0, 0, w, h, mem, 0, 0, w, h, SRCCOPY);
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
    let icon_font = font_icon((16.0 * dpi) as i32);
    let state = state_mut(hwnd);

    SelectObject(hdc, title_font);
    prep_text(hdc, theme.text);
    let mut title = RECT {
        left: (20.0 * dpi) as i32,
        top: (16.0 * dpi) as i32,
        right: w - (20.0 * dpi) as i32,
        bottom: (46.0 * dpi) as i32,
    };
    let title_w = wide("Settings");
    DrawTextW(
        hdc,
        title_w.as_ptr(),
        -1,
        &mut title,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );

    SelectObject(hdc, small_font);
    prep_text(hdc, theme.muted);
    let mut hint = RECT {
        left: (20.0 * dpi) as i32,
        top: (46.0 * dpi) as i32,
        right: w - (20.0 * dpi) as i32,
        bottom: (70.0 * dpi) as i32,
    };
    let hint_w = wide("Choose the languages you speak. Detection stays inside this list.");
    DrawTextW(
        hdc,
        hint_w.as_ptr(),
        -1,
        &mut hint,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );

    let panel = solid_brush(theme.bg_elev);
    FillRect(hdc, &lay.list, panel);
    delete_obj(panel);

    if let Some(state) = state {
        if state.order.len() != LANGUAGES.len() {
            state.order = language_order(&state.langs);
            state.pinned = state.langs.iter().filter(|checked| **checked).count();
        }
        let view_h = (lay.list.bottom - lay.list.top).max(1);
        let sep = divider_height(dpi);
        let content_h = list_content_height(state.order.len(), state.pinned, lay.row_h, sep);
        let max_scroll = (content_h - view_h).max(0);
        state.scroll = state.scroll.clamp(0, max_scroll);
        let text_right = lay.list.right - (18.0 * dpi) as i32;
        let saved = SaveDC(hdc);
        IntersectClipRect(
            hdc,
            lay.list.left,
            lay.list.top,
            lay.list.right,
            lay.list.bottom,
        );
        for order_index in 0..state.order.len() {
            let index = state.order[order_index];
            let top = lay.list.top + language_top(order_index, state.pinned, lay.row_h, sep) - state.scroll;
            if top + lay.row_h < lay.list.top || top > lay.list.bottom {
                continue;
            }
            let (code, name, pack) = LANGUAGES[index];
            let checked = state.langs.get(index).copied().unwrap_or(false);
            draw_check(
                hdc,
                RECT {
                    left: lay.list.left + (10.0 * dpi) as i32,
                    top: top + (7.0 * dpi) as i32,
                    right: lay.list.left + (26.0 * dpi) as i32,
                    bottom: top + (23.0 * dpi) as i32,
                },
                checked,
                true,
                theme,
            );
            SelectObject(hdc, body_font);
            prep_text(hdc, theme.text);
            let mut name_rc = RECT {
                left: lay.list.left + (36.0 * dpi) as i32,
                top,
                right: text_right - (150.0 * dpi) as i32,
                bottom: top + lay.row_h,
            };
            let name_w = wide(&format!("{name}  ·  {code}"));
            DrawTextW(
                hdc,
                name_w.as_ptr(),
                -1,
                &mut name_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(hdc, small_font);
            prep_text(
                hdc,
                if models::pack_ready(pack) {
                    theme.muted
                } else {
                    theme.danger
                },
            );
            let mut status_rc = RECT {
                left: text_right - (140.0 * dpi) as i32,
                top,
                right: text_right - (8.0 * dpi) as i32,
                bottom: top + lay.row_h,
            };
            let status = wide(if models::pack_ready(pack) {
                "Ready"
            } else {
                "Download"
            });
            DrawTextW(
                hdc,
                status.as_ptr(),
                -1,
                &mut status_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }
        if shows_divider(state.order.len(), state.pinned) {
            let divider_top = lay.list.top + state.pinned as i32 * lay.row_h - state.scroll;
            let line = RECT {
                left: lay.list.left + (12.0 * dpi) as i32,
                top: divider_top + sep / 2,
                right: text_right - (8.0 * dpi) as i32,
                bottom: divider_top + sep / 2 + (1.0 * dpi).max(1.0) as i32,
            };
            let brush = solid_brush(theme.muted);
            FillRect(hdc, &line, brush);
            delete_obj(brush);
        }
        RestoreDC(hdc, saved);
        draw_lang_scrollbar(hdc, lay.list, state.scroll, view_h, content_h, theme, dpi);

        draw_pill(hdc, lay.download, "Download checked", theme.bg_elev, theme.text, body_font);
        draw_option(
            hdc,
            lay.auto_stop,
            state.auto_stop,
            true,
            "Stop automatically after silence",
            theme,
            body_font,
            dpi,
        );
        draw_slider(hdc, lay.slider, state.silence_seconds, theme, dpi);
        SelectObject(hdc, body_font);
        prep_text(hdc, theme.text);
        let mut secs = RECT {
            left: lay.slider.right + (8.0 * dpi) as i32,
            top: lay.slider.top,
            right: w - (20.0 * dpi) as i32,
            bottom: lay.slider.bottom,
        };
        let secs_w = wide(&format!("{:.0}s", state.silence_seconds));
        DrawTextW(
            hdc,
            secs_w.as_ptr(),
            -1,
            &mut secs,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        draw_option(
            hdc,
            lay.startup,
            state.start_with_windows,
            true,
            "Start with Windows",
            theme,
            body_font,
            dpi,
        );
        draw_option(
            hdc,
            lay.follow,
            state.follow_focus,
            true,
            "Type only new speech into each text box I click",
            theme,
            body_font,
            dpi,
        );
        draw_option(
            hdc,
            lay.refocus,
            state.refocus_target && !state.follow_focus,
            !state.follow_focus,
            "Return to the original text box when typing",
            theme,
            body_font,
            dpi,
        );
        draw_option(
            hdc,
            lay.history,
            state.save_history,
            true,
            "Save dictation history",
            theme,
            body_font,
            dpi,
        );
        SelectObject(hdc, small_font);
        prep_text(hdc, theme.muted);
        let mut dictate_label = lay.dictate_label;
        let dictate_label_w = wide("Writing  ·  speak and write");
        DrawTextW(
            hdc,
            dictate_label_w.as_ptr(),
            -1,
            &mut dictate_label,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        draw_source_toggle(
            hdc,
            lay.dictate_mic,
            state.dictate_source.mic_on(),
            "\u{E720}",
            "Microphone",
            theme,
            icon_font,
            body_font,
            dpi,
        );
        draw_source_toggle(
            hdc,
            lay.dictate_pc,
            state.dictate_source.desktop_on(),
            "\u{E7F5}",
            "PC audio",
            theme,
            icon_font,
            body_font,
            dpi,
        );
        SelectObject(hdc, small_font);
        prep_text(hdc, theme.muted);
        let mut listen_label = lay.listen_label;
        let listen_label_w = wide("Listening  ·  listen and display");
        DrawTextW(
            hdc,
            listen_label_w.as_ptr(),
            -1,
            &mut listen_label,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        draw_source_toggle(
            hdc,
            lay.listen_mic,
            state.listen_source.mic_on(),
            "\u{E720}",
            "Microphone",
            theme,
            icon_font,
            body_font,
            dpi,
        );
        draw_source_toggle(
            hdc,
            lay.listen_pc,
            state.listen_source.desktop_on(),
            "\u{E7F5}",
            "PC audio",
            theme,
            icon_font,
            body_font,
            dpi,
        );
        draw_pill(
            hdc,
            lay.open_history,
            "Open history",
            theme.bg_elev,
            theme.text,
            body_font,
        );

        SelectObject(hdc, small_font);
        prep_text(hdc, theme.muted);
        let mut status_rc = RECT {
            left: (20.0 * dpi) as i32,
            top: lay.save.top - (28.0 * dpi) as i32,
            right: w - (20.0 * dpi) as i32,
            bottom: lay.save.top - (6.0 * dpi) as i32,
        };
        let status_w = wide(&state.status);
        DrawTextW(
            hdc,
            status_w.as_ptr(),
            -1,
            &mut status_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        draw_pill(hdc, lay.save, "Save", theme.accent, theme.accent_text, body_font);
        draw_pill(hdc, lay.close, "Close", theme.bg_elev, theme.text, body_font);
    }

    delete_obj(title_font);
    delete_obj(body_font);
    delete_obj(small_font);
    delete_obj(icon_font);
}

unsafe fn draw_check(hdc: HDC, rc: RECT, checked: bool, enabled: bool, theme: Theme) {
    let border = solid_brush(if checked && enabled {
        theme.accent
    } else if enabled {
        theme.text
    } else {
        theme.muted
    });
    FillRect(hdc, &rc, border);
    delete_obj(border);
    let inset = 2;
    let inner = RECT {
        left: rc.left + inset,
        top: rc.top + inset,
        right: rc.right - inset,
        bottom: rc.bottom - inset,
    };
    let fill = solid_brush(if checked && enabled {
        theme.accent
    } else {
        theme.bg_elev
    });
    FillRect(hdc, &inner, fill);
    delete_obj(fill);
    if checked && enabled {
        SelectObject(hdc, font_regular(12));
        prep_text(hdc, theme.accent_text);
        let mut mark = rc;
        let t = wide("✓");
        DrawTextW(
            hdc,
            t.as_ptr(),
            -1,
            &mut mark,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    }
}

fn divider_height(dpi: f32) -> i32 {
    (14.0 * dpi) as i32
}

fn shows_divider(total: usize, pinned: usize) -> bool {
    pinned > 0 && pinned < total
}

fn list_content_height(total: usize, pinned: usize, row_h: i32, sep: i32) -> i32 {
    let mut height = total as i32 * row_h;
    if shows_divider(total, pinned) {
        height += sep;
    }
    height
}

fn language_top(order_index: usize, pinned: usize, row_h: i32, sep: i32) -> i32 {
    let mut top = order_index as i32 * row_h;
    if pinned > 0 && order_index >= pinned {
        top += sep;
    }
    top
}

fn language_at(
    order: &[usize],
    pinned: usize,
    scroll: i32,
    row_h: i32,
    sep: i32,
    list_top: i32,
    y: i32,
) -> Option<usize> {
    let local = y - list_top + scroll;
    for (order_index, &index) in order.iter().enumerate() {
        let top = language_top(order_index, pinned, row_h, sep);
        if local >= top && local < top + row_h {
            return Some(index);
        }
    }
    None
}

unsafe fn draw_lang_scrollbar(
    hdc: HDC,
    list: RECT,
    scroll: i32,
    view_h: i32,
    content_h: i32,
    theme: Theme,
    dpi: f32,
) {
    let (track, thumb) = scrollbar_rects(list, scroll, view_h, content_h, dpi);
    let track_brush = solid_brush(theme.bg);
    FillRect(hdc, &track, track_brush);
    delete_obj(track_brush);
    let thumb_brush = solid_brush(theme.muted);
    FillRect(hdc, &thumb, thumb_brush);
    delete_obj(thumb_brush);
}

fn scrollbar_rects(list: RECT, scroll: i32, visible: i32, total: i32, dpi: f32) -> (RECT, RECT) {
    // `visible` and `total` are heights in pixels.
    let width = (10.0 * dpi) as i32;
    let track = RECT {
        left: list.right - width - (4.0 * dpi) as i32,
        top: list.top + (4.0 * dpi) as i32,
        right: list.right - (4.0 * dpi) as i32,
        bottom: list.bottom - (4.0 * dpi) as i32,
    };
    let track_h = (track.bottom - track.top).max(1);
    let max_scroll = (total - visible).max(0);
    let thumb_h = if total <= visible {
        track_h
    } else {
        ((track_h * visible) / total.max(1)).max((24.0 * dpi) as i32).min(track_h)
    };
    let travel = (track_h - thumb_h).max(0);
    let top = if max_scroll == 0 {
        track.top
    } else {
        track.top + travel * scroll.clamp(0, max_scroll) / max_scroll
    };
    let thumb = RECT {
        left: track.left,
        top,
        right: track.right,
        bottom: top + thumb_h,
    };
    (track, thumb)
}

unsafe fn draw_option(
    hdc: HDC,
    rc: RECT,
    checked: bool,
    enabled: bool,
    label: &str,
    theme: Theme,
    font: windows_sys::Win32::Graphics::Gdi::HFONT,
    dpi: f32,
) {
    draw_check(
        hdc,
        RECT {
            left: rc.left,
            top: rc.top + (6.0 * dpi) as i32,
            right: rc.left + (18.0 * dpi) as i32,
            bottom: rc.top + (24.0 * dpi) as i32,
        },
        checked,
        enabled,
        theme,
    );
    SelectObject(hdc, font);
    prep_text(hdc, if enabled { theme.text } else { theme.muted });
    let mut text = RECT {
        left: rc.left + (28.0 * dpi) as i32,
        top: rc.top,
        right: rc.right,
        bottom: rc.bottom,
    };
    let t = wide(label);
    DrawTextW(
        hdc,
        t.as_ptr(),
        -1,
        &mut text,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
}

unsafe fn draw_slider(hdc: HDC, rc: RECT, seconds: f32, theme: Theme, dpi: f32) {
    let mid = (rc.top + rc.bottom) / 2;
    let track = RECT {
        left: rc.left,
        top: mid - (2.0 * dpi) as i32,
        right: rc.right,
        bottom: mid + (2.0 * dpi) as i32,
    };
    let track_brush = solid_brush(theme.bg_elev);
    FillRect(hdc, &track, track_brush);
    delete_obj(track_brush);
    let t = ((seconds - 1.0) / 59.0).clamp(0.0, 1.0);
    let x = rc.left + ((rc.right - rc.left) as f32 * t) as i32;
    let fill = RECT {
        left: rc.left,
        top: track.top,
        right: x,
        bottom: track.bottom,
    };
    let fill_brush = solid_brush(theme.accent);
    FillRect(hdc, &fill, fill_brush);
    delete_obj(fill_brush);
    let knob = RECT {
        left: x - (7.0 * dpi) as i32,
        top: mid - (7.0 * dpi) as i32,
        right: x + (7.0 * dpi) as i32,
        bottom: mid + (7.0 * dpi) as i32,
    };
    let knob_brush = solid_brush(theme.accent);
    FillRect(hdc, &knob, knob_brush);
    delete_obj(knob_brush);
}

unsafe fn draw_source_toggle(
    hdc: HDC,
    rc: RECT,
    on: bool,
    icon: &str,
    label: &str,
    theme: Theme,
    icon_font: windows_sys::Win32::Graphics::Gdi::HFONT,
    body_font: windows_sys::Win32::Graphics::Gdi::HFONT,
    dpi: f32,
) {
    let bg = if on { theme.accent } else { theme.bg_elev };
    let fg = if on { theme.accent_text } else { theme.text };
    let brush = solid_brush(bg);
    FillRect(hdc, &rc, brush);
    delete_obj(brush);
    SelectObject(hdc, icon_font);
    prep_text(hdc, fg);
    let mut icon_rc = RECT {
        left: rc.left + (12.0 * dpi) as i32,
        top: rc.top,
        right: rc.left + (36.0 * dpi) as i32,
        bottom: rc.bottom,
    };
    let glyph = wide(icon);
    DrawTextW(
        hdc,
        glyph.as_ptr(),
        -1,
        &mut icon_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    SelectObject(hdc, body_font);
    prep_text(hdc, fg);
    let mut text = RECT {
        left: rc.left + (40.0 * dpi) as i32,
        top: rc.top,
        right: rc.right - (10.0 * dpi) as i32,
        bottom: rc.bottom,
    };
    let t = wide(label);
    DrawTextW(
        hdc,
        t.as_ptr(),
        -1,
        &mut text,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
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
    let view_h = (lay.list.bottom - lay.list.top).max(1);
    let sep = divider_height(dpi);
    let content_h = list_content_height(state.order.len(), state.pinned, lay.row_h, sep);
    let (track, _) = scrollbar_rects(lay.list, state.scroll, view_h, content_h, dpi);
    if hit(track, x, y) {
        return;
    }
    if hit(lay.list, x, y) {
        if let Some(index) = language_at(
            &state.order,
            state.pinned,
            state.scroll,
            lay.row_h,
            sep,
            lay.list.top,
            y,
        ) {
            if let Some(flag) = state.langs.get_mut(index) {
                *flag = !*flag;
            }
        }
    } else if hit(lay.download, x, y) {
        PostMessageW(parent, WM_SETTINGS_DOWNLOAD, hwnd as usize, 0);
    } else if hit(lay.auto_stop, x, y) {
        state.auto_stop = !state.auto_stop;
    } else if hit(lay.startup, x, y) {
        state.start_with_windows = !state.start_with_windows;
    } else if hit(lay.follow, x, y) {
        state.follow_focus = !state.follow_focus;
    } else if hit(lay.refocus, x, y) && !state.follow_focus {
        state.refocus_target = !state.refocus_target;
    } else if hit(lay.history, x, y) {
        state.save_history = !state.save_history;
    } else if hit(lay.dictate_mic, x, y) {
        state.dictate_source = state.dictate_source.with_mic(!state.dictate_source.mic_on());
    } else if hit(lay.dictate_pc, x, y) {
        state.dictate_source = state
            .dictate_source
            .with_desktop(!state.dictate_source.desktop_on());
    } else if hit(lay.listen_mic, x, y) {
        state.listen_source = state.listen_source.with_mic(!state.listen_source.mic_on());
    } else if hit(lay.listen_pc, x, y) {
        state.listen_source = state
            .listen_source
            .with_desktop(!state.listen_source.desktop_on());
    } else if hit(lay.open_history, x, y) {
        PostMessageW(parent, WM_SETTINGS_HISTORY, hwnd as usize, 0);
    } else if hit(lay.save, x, y) {
        PostMessageW(parent, WM_SETTINGS_SAVE, hwnd as usize, 0);
    } else if hit(lay.close, x, y) {
        DestroyWindow(hwnd);
        return;
    }
    InvalidateRect(hwnd, std::ptr::null(), 0);
}

unsafe fn slider_hit(hwnd: HWND, x: i32, y: i32) -> bool {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    hit(layout(rc.right, rc.bottom, dpi).slider, x, y)
}

unsafe fn set_slider_from_x(hwnd: HWND, x: i32) {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let slider = layout(rc.right, rc.bottom, dpi).slider;
    let width = (slider.right - slider.left).max(1) as f32;
    let t = ((x - slider.left) as f32 / width).clamp(0.0, 1.0);
    if let Some(state) = state_mut(hwnd) {
        state.silence_seconds = (1.0 + t * 59.0).round();
    }
    InvalidateRect(hwnd, std::ptr::null(), 0);
}

unsafe fn max_lang_scroll(hwnd: HWND) -> i32 {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let lay = layout(rc.right, rc.bottom, dpi);
    let view_h = (lay.list.bottom - lay.list.top).max(1);
    let sep = divider_height(dpi);
    let Some(state) = state_mut(hwnd) else {
        return 0;
    };
    let content_h = list_content_height(state.order.len(), state.pinned, lay.row_h, sep);
    (content_h - view_h).max(0)
}

unsafe fn wheel_step(hwnd: HWND) -> i32 {
    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    layout(1, 1, dpi).row_h.max(1)
}

unsafe fn begin_scroll_drag(hwnd: HWND, x: i32, y: i32) -> bool {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let lay = layout(rc.right, rc.bottom, dpi);
    let view_h = (lay.list.bottom - lay.list.top).max(1);
    let sep = divider_height(dpi);
    let Some(state) = state_mut(hwnd) else {
        return false;
    };
    let content_h = list_content_height(state.order.len(), state.pinned, lay.row_h, sep);
    let (track, thumb) = scrollbar_rects(lay.list, state.scroll, view_h, content_h, dpi);
    if !hit(track, x, y) {
        return false;
    }
    if hit(thumb, x, y) {
        state.dragging_scroll = true;
        state.scroll_grab = y - thumb.top;
    } else {
        let max_scroll = (content_h - view_h).max(0);
        let step = if y < thumb.top { -view_h } else { view_h };
        state.scroll = (state.scroll + step).clamp(0, max_scroll);
        InvalidateRect(hwnd, std::ptr::null(), 0);
    }
    true
}

unsafe fn drag_scroll_to(hwnd: HWND, y: i32) {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let lay = layout(rc.right, rc.bottom, dpi);
    let view_h = (lay.list.bottom - lay.list.top).max(1);
    let sep = divider_height(dpi);
    let Some(state) = state_mut(hwnd) else {
        return;
    };
    let content_h = list_content_height(state.order.len(), state.pinned, lay.row_h, sep);
    let (track, thumb) = scrollbar_rects(lay.list, state.scroll, view_h, content_h, dpi);
    let travel = (track.bottom - track.top - (thumb.bottom - thumb.top)).max(1);
    let max_scroll = (content_h - view_h).max(0);
    let top = (y - state.scroll_grab - track.top).clamp(0, travel);
    state.scroll = (top * max_scroll + travel / 2) / travel;
    InvalidateRect(hwnd, std::ptr::null(), 0);
}

fn hit(rc: RECT, x: i32, y: i32) -> bool {
    x >= rc.left && x <= rc.right && y >= rc.top && y <= rc.bottom
}

unsafe fn state_mut(hwnd: HWND) -> Option<&'static mut SettingsState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}
