use crate::theme::Theme;
use crate::winutil::{
    delete_obj, font_regular, font_semibold, hiword, loword, prep_text, rgb, screen_size, solid_brush,
    wide,
};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DrawTextW, Ellipse, EndPaint,
    FillRect, InvalidateRect, SelectObject, SetStretchBltMode, StretchBlt, BITMAPINFO, BI_RGB,
    DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK,
    HDC, PAINTSTRUCT, SRCCOPY,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, GetWindowLongPtrW, LoadCursorW, RegisterClassW,
    SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow, CS_HREDRAW, CS_VREDRAW,
    GWLP_USERDATA, HWND_TOPMOST, IDC_ARROW, LWA_ALPHA, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SW_HIDE, WM_ERASEBKGND, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEWHEEL, WM_PAINT, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows_sys::Win32::Graphics::Gdi::{
    CreatePen, GetStockObject, LineTo, MoveToEx, NULL_BRUSH, PS_SOLID,
};

const CLASS: &str = "TinyDictationOverlay";
const DWMWCP_ROUND: u32 = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OverlayMode {
    Hidden,
    Setup,
    Listening,
    Error,
}

pub struct OverlayState {
    pub mode: OverlayMode,
    pub status: String,
    pub language: String,
    pub language_code: String,
    pub languages: Vec<(String, String)>,
    pub detect_any: bool,
    pub lang_menu_open: bool,
    pub lang_menu_scroll: i32,
    pub transcript: String,
    pub level: f32,
    pub progress: Option<f32>,
}

pub struct Overlay {
    pub hwnd: HWND,
    pub state: OverlayState,
    theme: Theme,
}

impl Overlay {
    pub fn register(hinstance: windows_sys::Win32::Foundation::HINSTANCE) {
        unsafe {
            let class = wide(CLASS);
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(overlay_proc),
                hInstance: hinstance,
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
        }
    }

    pub fn create(hinstance: windows_sys::Win32::Foundation::HINSTANCE) -> Self {
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
                wide(CLASS).as_ptr(),
                wide("Tiny Dictation").as_ptr(),
                WS_POPUP,
                0,
                0,
                480,
                176,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinstance,
                std::ptr::null(),
            )
        };
        unsafe {
            SetLayeredWindowAttributes(hwnd, 0, 245, LWA_ALPHA);
            apply_chrome(hwnd, Theme::system().dark);
        }
        Self {
            hwnd,
            state: OverlayState {
                mode: OverlayMode::Hidden,
                status: "Ready".into(),
                language: "Auto".into(),
                language_code: String::new(),
                languages: Vec::new(),
                detect_any: false,
                lang_menu_open: false,
                lang_menu_scroll: 0,
                transcript: String::new(),
                level: 0.0,
                progress: None,
            },
            theme: Theme::system(),
        }
    }

    pub fn show(&mut self, mode: OverlayMode) {
        self.theme = Theme::system();
        self.state.mode = mode;
        self.layout();
        unsafe {
            apply_chrome(self.hwnd, self.theme.dark);
            InvalidateRect(self.hwnd, std::ptr::null(), 1);
        }
    }

    pub fn hide(&mut self) {
        self.state.mode = OverlayMode::Hidden;
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    pub fn refresh(&self) {
        unsafe {
            InvalidateRect(self.hwnd, std::ptr::null(), 0);
        }
    }

    pub fn relayout(&self) {
        self.layout();
    }

    fn layout(&self) {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96) as f32;
        let scale = dpi / 96.0;
        let w = (520.0 * scale) as i32;
        let h = if self.state.mode == OverlayMode::Listening {
            let extra = language_bar(
                w,
                scale,
                &self.state.languages,
                self.state.lang_menu_open,
                self.state.lang_menu_scroll,
            )
            .extra_height;
            ((228.0 * scale) as i32) + extra
        } else {
            (188.0 * scale) as i32
        };
        let (sw, sh) = screen_size();
        let x = (sw - w) / 2;
        let y = sh - h - (72.0 * scale) as i32;
        unsafe {
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                x,
                y,
                w,
                h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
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

unsafe extern "system" fn overlay_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_LBUTTONUP => {
            let x = loword(lparam as u32);
            let y = hiword(lparam as u32);
            handle_click(hwnd, x, y);
            0
        }
        WM_MOUSEWHEEL => {
            let delta = hiword(wparam as u32);
            let parent = crate::APP_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
            if !parent.is_null() {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    parent,
                    crate::WM_OVERLAY_SCROLL,
                    delta as usize,
                    0,
                );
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
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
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
    let _ = BITMAPINFO {
        bmiHeader: std::mem::zeroed(),
        bmiColors: [std::mem::zeroed(); 1],
    };
    let _ = Ellipse;
    let _ = BI_RGB;
    let _ = rgb(0, 0, 0);
}

unsafe fn draw(hwnd: HWND, hdc: HDC, w: i32, h: i32) {
    let overlay = overlay_from_main(hwnd);
    let theme = overlay.as_ref().map(|o| o.theme).unwrap_or_else(Theme::system);
    let state = overlay.as_ref().map(|o| &o.state);
    let brush = solid_brush(theme.bg);
    let rc = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    FillRect(hdc, &rc, brush);
    delete_obj(brush);

    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let pad = (18.0 * dpi) as i32;
    let title_font = font_semibold((16.0 * dpi) as i32);
    let body_font = font_regular((15.0 * dpi) as i32);
    let small_font = font_regular((12.0 * dpi) as i32);

    let status = state
        .map(|s| s.status.as_str())
        .unwrap_or("Tiny Dictation");
    let language = state.map(|s| s.language.as_str()).unwrap_or("Auto");
    let language_code = state.map(|s| s.language_code.as_str()).unwrap_or("");
    let languages = state.map(|s| s.languages.as_slice()).unwrap_or(&[]);
    let detect_any = state.map(|s| s.detect_any).unwrap_or(false);
    let lang_menu_open = state.map(|s| s.lang_menu_open).unwrap_or(false);
    let lang_menu_scroll = state.map(|s| s.lang_menu_scroll).unwrap_or(0);
    let transcript = state.map(|s| s.transcript.as_str()).unwrap_or("");
    let level = state.map(|s| s.level).unwrap_or(0.0);
    let mode = state.map(|s| s.mode).unwrap_or(OverlayMode::Listening);
    let progress = state.and_then(|s| s.progress);

    // Mic / status orb
    let orb = (18.0 * dpi) as i32;
    let pulse = ((level * 18.0).min(10.0) * dpi) as i32;
    let mic_brush = solid_brush(if mode == OverlayMode::Error {
        theme.danger
    } else {
        theme.mic
    });
    let old_br = SelectObject(hdc, mic_brush);
    Ellipse(
        hdc,
        pad - pulse / 2,
        pad - pulse / 2,
        pad + orb + pulse / 2,
        pad + orb + pulse / 2,
    );
    SelectObject(hdc, old_br);
    delete_obj(mic_brush);

    SelectObject(hdc, title_font);
    prep_text(hdc, theme.text);
    let mut title_rc = RECT {
        left: pad + orb + (12.0 * dpi) as i32,
        top: pad - (4.0 * dpi) as i32,
        right: w - pad - (110.0 * dpi) as i32,
        bottom: pad + (24.0 * dpi) as i32,
    };
    let title = wide(status);
    DrawTextW(
        hdc,
        title.as_ptr(),
        -1,
        &mut title_rc,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
    );

    // Language chip
    let chip = wide(language);
    SelectObject(hdc, small_font);
    prep_text(hdc, theme.accent);
    let mut chip_rc = RECT {
        left: w - pad - (110.0 * dpi) as i32,
        top: pad - (2.0 * dpi) as i32,
        right: w - pad,
        bottom: pad + (22.0 * dpi) as i32,
    };
    DrawTextW(
        hdc,
        chip.as_ptr(),
        -1,
        &mut chip_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );

    let chips_top = pad + (32.0 * dpi) as i32;
    let bar = language_bar(w, dpi, languages, lang_menu_open, lang_menu_scroll);
    if mode == OverlayMode::Listening {
        SelectObject(hdc, small_font);
        prep_text(hdc, theme.muted);
        let mut label_rc = RECT {
            left: pad,
            top: chips_top,
            right: pad + (78.0 * dpi) as i32,
            bottom: chips_top + (26.0 * dpi) as i32,
        };
        let label = wide("Language");
        DrawTextW(
            hdc,
            label.as_ptr(),
            -1,
            &mut label_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        draw_any_button(hdc, bar.any, detect_any, theme);
        for (i, rc) in &bar.chips {
            let selected = !detect_any
                && languages
                    .get(*i)
                    .map(|(code, _)| code == language_code)
                    .unwrap_or(false);
            let name = languages
                .get(*i)
                .map(|(_, name)| name.as_str())
                .unwrap_or("");
            draw_button(
                hdc,
                *rc,
                name,
                if selected { theme.accent } else { theme.bg_elev },
                if selected {
                    theme.accent_text
                } else {
                    theme.text
                },
                small_font,
            );
        }
        if let Some(more) = bar.more {
            let hidden_selected = !detect_any
                && languages.iter().enumerate().any(|(i, (code, _))| {
                    code == language_code && !bar.chips.iter().any(|(visible, _)| *visible == i)
                });
            draw_button(
                hdc,
                more,
                if lang_menu_open { "▴" } else { "▾" },
                if hidden_selected || lang_menu_open {
                    theme.accent
                } else {
                    theme.bg_elev
                },
                if hidden_selected || lang_menu_open {
                    theme.accent_text
                } else {
                    theme.text
                },
                small_font,
            );
        }
        if let Some(panel) = bar.menu_panel {
            let panel_brush = solid_brush(theme.bg_elev);
            FillRect(hdc, &panel, panel_brush);
            delete_obj(panel_brush);
            for (i, rc) in &bar.menu_items {
                let selected = !detect_any
                    && languages
                        .get(*i)
                        .map(|(code, _)| code == language_code)
                        .unwrap_or(false);
                let name = languages
                    .get(*i)
                    .map(|(_, name)| name.as_str())
                    .unwrap_or("");
                draw_button(
                    hdc,
                    *rc,
                    name,
                    if selected { theme.accent } else { theme.bg },
                    if selected {
                        theme.accent_text
                    } else {
                        theme.text
                    },
                    small_font,
                );
            }
        }
    }

    SelectObject(hdc, body_font);
    prep_text(hdc, theme.text);
    let body = if transcript.is_empty() {
        match mode {
            OverlayMode::Setup => "Downloading TinyASR models for on-device dictation…",
            OverlayMode::Error => status,
            _ => "Speak now. Use the globe for any language, or pick one.",
        }
    } else {
        transcript
    };
    let body_top = if mode == OverlayMode::Listening {
        chips_top + (34.0 * dpi) as i32 + bar.extra_height
    } else {
        pad + (36.0 * dpi) as i32
    };
    let mut body_rc = RECT {
        left: pad,
        top: body_top,
        right: w - pad,
        bottom: h - (52.0 * dpi) as i32,
    };
    let body_w = wide(body);
    DrawTextW(
        hdc,
        body_w.as_ptr(),
        -1,
        &mut body_rc,
        DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX,
    );

    if let Some(p) = progress {
        let bar_bg = solid_brush(theme.bg_elev);
        let bar = RECT {
            left: pad,
            top: h - (46.0 * dpi) as i32,
            right: w - pad,
            bottom: h - (38.0 * dpi) as i32,
        };
        FillRect(hdc, &bar, bar_bg);
        delete_obj(bar_bg);
        let fill_w = ((bar.right - bar.left) as f32 * p.clamp(0.0, 1.0)) as i32;
        let bar_fg = solid_brush(theme.accent);
        let fill = RECT {
            left: bar.left,
            top: bar.top,
            right: bar.left + fill_w,
            bottom: bar.bottom,
        };
        FillRect(hdc, &fill, bar_fg);
        delete_obj(bar_fg);
    }

    SelectObject(hdc, small_font);
    prep_text(hdc, theme.muted);
    let hint = match mode {
        OverlayMode::Setup => "First launch downloads models from Hugging Face",
        OverlayMode::Error => "Click Close, or press Esc",
        _ => "Globe detects any language     Esc  Cancel",
    };
    let mut hint_rc = RECT {
        left: pad,
        top: h - (32.0 * dpi) as i32,
        right: w - pad - (150.0 * dpi) as i32,
        bottom: h - (10.0 * dpi) as i32,
    };
    let hint_w = wide(hint);
    DrawTextW(
        hdc,
        hint_w.as_ptr(),
        -1,
        &mut hint_rc,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );

    draw_button(
        hdc,
        button_rect(w, h, dpi, true),
        if mode == OverlayMode::Error { "Close" } else { "Done" },
        theme.accent,
        theme.accent_text,
        small_font,
    );
    draw_button(
        hdc,
        button_rect(w, h, dpi, false),
        "Cancel",
        theme.bg_elev,
        theme.text,
        small_font,
    );

    delete_obj(title_font);
    delete_obj(body_font);
    delete_obj(small_font);
}

unsafe fn draw_button(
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
    let mut text_rc = rc;
    let t = wide(label);
    DrawTextW(
        hdc,
        t.as_ptr(),
        -1,
        &mut text_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
}

pub struct LangBar {
    pub any: RECT,
    pub chips: Vec<(usize, RECT)>,
    pub more: Option<RECT>,
    pub menu_panel: Option<RECT>,
    pub menu_items: Vec<(usize, RECT)>,
    pub extra_height: i32,
}

pub fn language_bar(
    w: i32,
    dpi: f32,
    languages: &[(String, String)],
    menu_open: bool,
    menu_scroll: i32,
) -> LangBar {
    let pad = (18.0 * dpi) as i32;
    let top = pad + (32.0 * dpi) as i32;
    let bh = (26.0 * dpi) as i32;
    let gap = (6.0 * dpi) as i32;
    let any_w = (32.0 * dpi) as i32;
    let more_w = (34.0 * dpi) as i32;
    let label_right = pad + (78.0 * dpi) as i32;
    let any = RECT {
        left: label_right,
        top,
        right: label_right + any_w,
        bottom: top + bh,
    };
    let chips_left = any.right + gap;
    let row_right = w - pad;
    let min_bw = (62.0 * dpi) as i32;

    let fit = |left: i32, right: i32, count: usize| -> usize {
        let avail = (right - left).max(0);
        let mut n = count;
        while n > 0 {
            let need = n as i32 * min_bw + (n as i32 - 1) * gap;
            if need <= avail {
                return n;
            }
            n -= 1;
        }
        0
    };

    let all_fit = fit(chips_left, row_right, languages.len()) == languages.len();
    let visible = if all_fit {
        languages.len()
    } else {
        fit(chips_left, row_right - more_w - gap, languages.len())
    };
    let more = if all_fit {
        None
    } else {
        Some(RECT {
            left: row_right - more_w,
            top,
            right: row_right,
            bottom: top + bh,
        })
    };
    let chips_right = more.map(|rc| rc.left - gap).unwrap_or(row_right);
    let mut chips = Vec::new();
    if visible > 0 {
        let avail = (chips_right - chips_left).max(1);
        let bw = ((avail - gap * (visible as i32 - 1)) / visible as i32)
            .clamp(min_bw, (110.0 * dpi) as i32);
        let mut left = chips_left;
        for i in 0..visible {
            let right = (left + bw).min(chips_right);
            chips.push((
                i,
                RECT {
                    left,
                    top,
                    right,
                    bottom: top + bh,
                },
            ));
            left = right + gap;
        }
    }

    let mut menu_panel = None;
    let mut menu_items = Vec::new();
    let mut extra_height = 0;
    if menu_open && visible < languages.len() {
        let cols = 3i32;
        let hidden = languages.len() - visible;
        let rows_total = ((hidden as i32) + cols - 1) / cols;
        let visible_rows = rows_total.min(5);
        let max_scroll = (rows_total - visible_rows).max(0);
        let scroll = menu_scroll.clamp(0, max_scroll);
        let panel_top = top + bh + gap;
        let row_h = bh + gap;
        extra_height = gap + visible_rows * row_h + (4.0 * dpi) as i32;
        let panel = RECT {
            left: pad,
            top: panel_top,
            right: w - pad,
            bottom: panel_top + visible_rows * row_h,
        };
        let inner_gap = gap;
        let cell_w = ((panel.right - panel.left - inner_gap * (cols - 1)) / cols).max(1);
        for row in 0..visible_rows {
            for col in 0..cols {
                let hidden_i = ((scroll + row) * cols + col) as usize;
                if hidden_i >= hidden {
                    break;
                }
                let left = panel.left + col * (cell_w + inner_gap);
                menu_items.push((
                    visible + hidden_i,
                    RECT {
                        left,
                        top: panel.top + row * row_h,
                        right: left + cell_w,
                        bottom: panel.top + row * row_h + bh,
                    },
                ));
            }
        }
        menu_panel = Some(panel);
    }

    LangBar {
        any,
        chips,
        more,
        menu_panel,
        menu_items,
        extra_height,
    }
}

unsafe fn draw_any_button(hdc: HDC, rc: RECT, selected: bool, theme: Theme) {
    let bg = if selected { theme.accent } else { theme.bg_elev };
    let fg = if selected {
        theme.accent_text
    } else {
        theme.accent
    };
    let brush = solid_brush(bg);
    FillRect(hdc, &rc, brush);
    delete_obj(brush);
    draw_globe(hdc, rc, fg);
}

unsafe fn draw_globe(hdc: HDC, rc: RECT, color: u32) {
    let cx = (rc.left + rc.right) / 2;
    let cy = (rc.top + rc.bottom) / 2;
    let r = ((rc.bottom - rc.top) / 2 - 5).max(6);
    let pen = CreatePen(PS_SOLID, 1, color);
    let old_pen = SelectObject(hdc, pen);
    let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
    Ellipse(hdc, cx - r, cy - r, cx + r + 1, cy + r + 1);
    Ellipse(hdc, cx - r / 2, cy - r, cx + r / 2 + 1, cy + r + 1);
    MoveToEx(hdc, cx - r + 1, cy, std::ptr::null_mut());
    LineTo(hdc, cx + r, cy);
    MoveToEx(hdc, cx - r + 2, cy - r / 2, std::ptr::null_mut());
    LineTo(hdc, cx + r - 1, cy - r / 2);
    MoveToEx(hdc, cx - r + 2, cy + r / 2, std::ptr::null_mut());
    LineTo(hdc, cx + r - 1, cy + r / 2);
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    delete_obj(pen);
}

pub fn button_rect(w: i32, h: i32, dpi: f32, done: bool) -> RECT {
    let pad = (18.0 * dpi) as i32;
    let bw = (68.0 * dpi) as i32;
    let bh = (26.0 * dpi) as i32;
    let top = h - pad - bh + (4.0 * dpi) as i32;
    if done {
        RECT {
            left: w - pad - bw,
            top,
            right: w - pad,
            bottom: top + bh,
        }
    } else {
        RECT {
            left: w - pad - bw * 2 - (8.0 * dpi) as i32,
            top,
            right: w - pad - bw - (8.0 * dpi) as i32,
            bottom: top + bh,
        }
    }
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
    let done = button_rect(rc.right, rc.bottom, dpi, true);
    let cancel = button_rect(rc.right, rc.bottom, dpi, false);
    let parent = windows_sys::Win32::UI::WindowsAndMessaging::GetWindow(hwnd, 4); // GW_OWNER
    let target = if parent.is_null() {
        crate::APP_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND
    } else {
        parent
    };
    if hit(done, x, y) {
        windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(target, crate::WM_OVERLAY_DONE, 0, 0);
        return;
    }
    if hit(cancel, x, y) {
        windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
            target,
            crate::WM_OVERLAY_CANCEL,
            0,
            0,
        );
        return;
    }
    if let Some(overlay) = overlay_from_main(hwnd) {
        if overlay.state.mode == OverlayMode::Listening {
            let bar = language_bar(
                rc.right,
                dpi,
                &overlay.state.languages,
                overlay.state.lang_menu_open,
                overlay.state.lang_menu_scroll,
            );
            if hit(bar.any, x, y) {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    target,
                    crate::WM_OVERLAY_ANY,
                    0,
                    0,
                );
                return;
            }
            if let Some(more) = bar.more {
                if hit(more, x, y) {
                    windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                        target,
                        crate::WM_OVERLAY_MENU,
                        0,
                        0,
                    );
                    return;
                }
            }
            for (i, chip) in bar.chips.iter().chain(bar.menu_items.iter()) {
                if hit(*chip, x, y) {
                    windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                        target,
                        crate::WM_OVERLAY_LANG,
                        *i,
                        0,
                    );
                    return;
                }
            }
            if overlay.state.lang_menu_open {
                windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                    target,
                    crate::WM_OVERLAY_MENU,
                    0,
                    0,
                );
            }
        }
    }
}

fn hit(rc: RECT, x: i32, y: i32) -> bool {
    x >= rc.left && x <= rc.right && y >= rc.top && y <= rc.bottom
}

unsafe fn overlay_from_main(hwnd: HWND) -> Option<&'static Overlay> {
    let _ = hwnd;
    let app = crate::APP_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
    if app.is_null() {
        return None;
    }
    let ptr = GetWindowLongPtrW(app, GWLP_USERDATA) as *mut crate::App;
    if ptr.is_null() {
        None
    } else {
        Some(&(*ptr).overlay)
    }
}

pub unsafe fn bind_app(app_hwnd: HWND, app: *mut crate::App) {
    SetWindowLongPtrW(app_hwnd, GWLP_USERDATA, app as isize);
}
