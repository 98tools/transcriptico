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
    SW_HIDE, WM_ERASEBKGND, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_PAINT, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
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

    fn layout(&self) {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96) as f32;
        let scale = dpi / 96.0;
        let w = (520.0 * scale) as i32;
        let h = if self.state.mode == OverlayMode::Listening {
            (228.0 * scale) as i32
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
    if mode == OverlayMode::Listening && !languages.is_empty() {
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
        for (i, rc) in language_chip_rects(w, dpi, languages.len()) {
            let selected = languages
                .get(i)
                .map(|(code, _)| code == language_code)
                .unwrap_or(false);
            let name = languages
                .get(i)
                .map(|(_, name)| name.as_str())
                .unwrap_or("");
            draw_button(
                hdc,
                rc,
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
    }

    SelectObject(hdc, body_font);
    prep_text(hdc, theme.text);
    let body = if transcript.is_empty() {
        match mode {
            OverlayMode::Setup => "Downloading TinyASR models for on-device dictation…",
            OverlayMode::Error => status,
            _ => "Speak now. Click a language if detection is wrong.",
        }
    } else {
        transcript
    };
    let body_top = if mode == OverlayMode::Listening {
        chips_top + (34.0 * dpi) as i32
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
        _ => "Click a language to correct it     Esc  Cancel",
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

pub fn language_chip_rects(w: i32, dpi: f32, count: usize) -> Vec<(usize, RECT)> {
    let pad = (18.0 * dpi) as i32;
    let top = pad + (32.0 * dpi) as i32;
    let bh = (26.0 * dpi) as i32;
    let gap = (6.0 * dpi) as i32;
    let mut left = pad + (78.0 * dpi) as i32;
    let mut out = Vec::new();
    let n = count.min(6);
    if n == 0 {
        return out;
    }
    let avail = (w - pad - left).max(1);
    let bw = ((avail - gap * (n as i32 - 1)) / n as i32).clamp((54.0 * dpi) as i32, (110.0 * dpi) as i32);
    for i in 0..n {
        let right = (left + bw).min(w - pad);
        out.push((
            i,
            RECT {
                left,
                top,
                right,
                bottom: top + bh,
            },
        ));
        left = right + gap;
        if left >= w - pad {
            break;
        }
    }
    out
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
            for (i, rc) in language_chip_rects(rc.right, dpi, overlay.state.languages.len()) {
                if hit(rc, x, y) {
                    windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                        target,
                        crate::WM_OVERLAY_LANG,
                        i,
                        0,
                    );
                    return;
                }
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
