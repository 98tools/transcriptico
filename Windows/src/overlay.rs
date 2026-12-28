use crate::theme::Theme;
use crate::winutil::{
    delete_obj, font_icon, font_regular, font_semibold, hiword, loword, prep_text, solid_brush, wide,
    work_area,
};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DrawTextW, EndPaint, FillRect,
    GetDC, GetTextExtentPoint32W, InvalidateRect, ReleaseDC, RestoreDC, SaveDC, SelectObject,
    SetStretchBltMode, StretchBlt, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE,
    DT_VCENTER, HDC, PAINTSTRUCT, SRCCOPY,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_CONTROL,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, GetCursorPos, GetWindowLongPtrW, GetWindowRect,
    LoadCursorW, RegisterClassW, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, HWND_TOPMOST, IDC_ARROW,
    LWA_ALPHA, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_ERASEBKGND,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_PAINT, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const CLASS: &str = "transcripticoOverlay";
const DWMWCP_ROUND: u32 = 2;
const CF_UNICODETEXT: u32 = 13;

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
    pub follow_focus: bool,
    pub live: bool,
    pub write: bool,
    pub transcript: String,
    pub level: f32,
    pub progress: Option<f32>,
}

pub struct Overlay {
    pub hwnd: HWND,
    pub state: OverlayState,
    theme: Theme,
    hover: bool,
    tracking: bool,
    text_scroll: i32,
    stick_bottom: bool,
    sel_anchor: Option<usize>,
    sel_caret: Option<usize>,
    selecting: bool,
    copied: bool,
    copy_latch: bool,
    place: Option<(i32, i32)>,
    moving: bool,
    move_dx: i32,
    move_dy: i32,
}

impl Overlay {
    pub fn register(hinstance: windows_sys::Win32::Foundation::HINSTANCE) {
        unsafe {
            let class = wide(CLASS);
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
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
                wide(crate::winutil::APP_NAME).as_ptr(),
                WS_POPUP,
                0,
                0,
                440,
                92,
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
                follow_focus: false,
                live: false,
                write: true,
                transcript: String::new(),
                level: 0.0,
                progress: None,
            },
            theme: Theme::system(),
            hover: false,
            tracking: false,
            text_scroll: 0,
            stick_bottom: true,
            sel_anchor: None,
            sel_caret: None,
            selecting: false,
            copied: false,
            copy_latch: false,
            place: {
                let cfg = crate::config::Config::load();
                match (cfg.popup_x, cfg.popup_y) {
                    (Some(x), Some(y)) => Some((x, y)),
                    _ => None,
                }
            },
            moving: false,
            move_dx: 0,
            move_dy: 0,
        }
    }

    pub fn show(&mut self, mode: OverlayMode) {
        self.theme = Theme::system();
        self.state.mode = mode;
        if mode == OverlayMode::Listening || mode == OverlayMode::Setup {
            self.stick_bottom = true;
            self.sel_anchor = None;
            self.sel_caret = None;
            self.copied = false;
        }
        self.layout();
        unsafe {
            apply_chrome(self.hwnd, self.theme.dark);
            InvalidateRect(self.hwnd, std::ptr::null(), 1);
        }
    }

    pub fn hide(&mut self) {
        self.state.mode = OverlayMode::Hidden;
        self.hover = false;
        self.tracking = false;
        self.selecting = false;
        unsafe {
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    pub fn refresh(&mut self) {
        if self.state.mode == OverlayMode::Hidden {
            return;
        }
        self.layout();
        unsafe {
            InvalidateRect(self.hwnd, std::ptr::null(), 0);
        }
    }

    pub fn relayout(&mut self) {
        self.layout();
        self.refresh();
    }

    pub fn poll_copy_shortcut(&mut self) {
        if self.state.mode == OverlayMode::Hidden || !self.hover {
            self.copy_latch = false;
            return;
        }
        let ctrl = unsafe { GetAsyncKeyState(VK_CONTROL as i32) } < 0;
        let key_c = unsafe { GetAsyncKeyState(b'C' as i32) } < 0;
        if ctrl && key_c {
            if !self.copy_latch {
                self.copy_transcript();
                self.copy_latch = true;
                self.refresh();
            }
        } else {
            self.copy_latch = false;
        }
    }

    fn expanded(&self) -> bool {
        self.hover || self.state.lang_menu_open || self.selecting
    }

    fn layout(&mut self) {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(96) as f32 / 96.0;
        let expanded = self.expanded();
        let w = ((if expanded { 580.0 } else { 440.0 }) * dpi) as i32;
        let text_h = self.measure_text_height(w, dpi, expanded);
        let mut h = (16.0 * dpi) as i32 + text_h + (16.0 * dpi) as i32;
        if self.state.progress.is_some() {
            h += (14.0 * dpi) as i32;
        }
        if expanded {
            h += (40.0 * dpi) as i32;
            if self.state.mode == OverlayMode::Listening {
                let bar = language_bar(
                    w,
                    dpi,
                    0,
                    &self.state.languages,
                    self.state.lang_menu_open,
                    self.state.lang_menu_scroll,
                );
                h += (42.0 * dpi) as i32 + bar.extra_height;
            }
        }
        let area = work_area();
        let (mut x, mut y) = if let Some((px, py)) = self.place {
            (px, py)
        } else {
            (
                area.left + ((area.right - area.left) - w) / 2,
                area.bottom - h - (18.0 * dpi) as i32,
            )
        };
        x = x.clamp(area.left, (area.right - w).max(area.left));
        y = y.clamp(area.top, (area.bottom - h).max(area.top));
        if self.place.is_some() {
            self.place = Some((x, y));
        }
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

    fn measure_text_height(&self, w: i32, dpi: f32, expanded: bool) -> i32 {
        let pad = (16.0 * dpi) as i32;
        let max_h = ((if expanded { 132.0 } else { 72.0 }) * dpi) as i32;
        let min_h = ((if expanded { 44.0 } else { 40.0 }) * dpi) as i32;
        unsafe {
            let hdc = GetDC(self.hwnd);
            let font = font_regular((15.0 * dpi) as i32);
            let old = SelectObject(hdc, font);
            let body = display_text(&self.state);
            let lines = wrap_lines(hdc, &body, (w - pad * 2).max(1));
            let line_h = line_height(hdc, dpi);
            SelectObject(hdc, old);
            delete_obj(font);
            ReleaseDC(self.hwnd, hdc);
            let content = (lines.len().max(1) as i32) * line_h;
            content.clamp(min_h, max_h)
        }
    }

    fn copy_transcript(&mut self) {
        let text = self.state.transcript.trim();
        let body = if text.is_empty() {
            display_text(&self.state)
        } else {
            self.state.transcript.clone()
        };
        let chars: Vec<char> = body.chars().collect();
        let selected = match (self.sel_anchor, self.sel_caret) {
            (Some(a), Some(b)) if a != b => {
                let start = a.min(b).min(chars.len());
                let end = a.max(b).min(chars.len());
                chars[start..end].iter().collect::<String>()
            }
            _ => body,
        };
        if selected.trim().is_empty() {
            return;
        }
        if copy_to_clipboard(self.hwnd, &selected) {
            self.copied = true;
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
        WM_MOUSEMOVE => {
            if let Some(overlay) = overlay_mut(hwnd) {
                if !overlay.tracking {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut track);
                    overlay.tracking = true;
                }
                if !overlay.hover {
                    overlay.hover = true;
                    overlay.layout();
                }
                if overlay.moving {
                    let mut pt = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut pt);
                    overlay.place = Some((pt.x - overlay.move_dx, pt.y - overlay.move_dy));
                    overlay.layout();
                    return 0;
                }
                if overlay.selecting {
                    let x = loword(lparam as u32);
                    let y = hiword(lparam as u32);
                    update_selection(overlay, hwnd, x, y);
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(overlay) = overlay_mut(hwnd) {
                overlay.tracking = false;
                if overlay.selecting || overlay.moving || overlay.state.lang_menu_open {
                    return 0;
                }
                let mut pt = POINT { x: 0, y: 0 };
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetCursorPos(&mut pt);
                GetWindowRect(hwnd, &mut rc);
                if pt.x >= rc.left && pt.x < rc.right && pt.y >= rc.top && pt.y < rc.bottom {
                    return 0;
                }
                overlay.hover = false;
                overlay.layout();
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = loword(lparam as u32);
            let y = hiword(lparam as u32);
            if let Some(overlay) = overlay_mut(hwnd) {
                if hits_control(overlay, hwnd, x, y) {
                    return 0;
                }
                if text_rect(overlay, hwnd).contains(x, y) {
                    let index = hit_char(overlay, hwnd, x, y);
                    overlay.sel_anchor = Some(index);
                    overlay.sel_caret = Some(index);
                    overlay.selecting = true;
                    overlay.copied = false;
                    SetCapture(hwnd);
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                } else {
                    let mut pt = POINT { x: 0, y: 0 };
                    let mut rc = RECT {
                        left: 0,
                        top: 0,
                        right: 0,
                        bottom: 0,
                    };
                    GetCursorPos(&mut pt);
                    GetWindowRect(hwnd, &mut rc);
                    overlay.moving = true;
                    overlay.move_dx = pt.x - rc.left;
                    overlay.move_dy = pt.y - rc.top;
                    overlay.place = Some((rc.left, rc.top));
                    SetCapture(hwnd);
                }
            }
            0
        }
        WM_LBUTTONDBLCLK => {
            if let Some(overlay) = overlay_mut(hwnd) {
                let len = display_text(&overlay.state).chars().count();
                overlay.sel_anchor = Some(0);
                overlay.sel_caret = Some(len);
                overlay.copied = false;
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONUP => {
            let x = loword(lparam as u32);
            let y = hiword(lparam as u32);
            if let Some(overlay) = overlay_mut(hwnd) {
                if overlay.moving {
                    overlay.moving = false;
                    ReleaseCapture();
                    if let Some((px, py)) = overlay.place {
                        let target = crate::APP_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
                        windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                            target,
                            crate::WM_OVERLAY_MOVED,
                            px as usize,
                            py as isize,
                        );
                    }
                    return 0;
                }
                if overlay.selecting {
                    overlay.selecting = false;
                    ReleaseCapture();
                    if overlay.sel_anchor == overlay.sel_caret {
                        overlay.sel_anchor = None;
                        overlay.sel_caret = None;
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                    return 0;
                }
            }
            handle_click(hwnd, x, y);
            0
        }
        WM_MOUSEWHEEL => {
            let delta = hiword(wparam as u32);
            if let Some(overlay) = overlay_mut(hwnd) {
                let mut pt = POINT { x: 0, y: 0 };
                GetCursorPos(&mut pt);
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetWindowRect(hwnd, &mut rc);
                let x = pt.x - rc.left;
                let y = pt.y - rc.top;
                if overlay.state.lang_menu_open {
                    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
                    let bar = current_bar(overlay, hwnd, dpi);
                    if bar.menu_panel.map(|panel| hit(panel, x, y)).unwrap_or(false)
                        || bar.more.map(|more| hit(more, x, y)).unwrap_or(false)
                    {
                        let parent = crate::APP_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
                        if !parent.is_null() {
                            windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                                parent,
                                crate::WM_OVERLAY_SCROLL,
                                delta as usize,
                                0,
                            );
                        }
                        return 0;
                    }
                }
                scroll_text(overlay, hwnd, delta);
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
}

unsafe fn draw(hwnd: HWND, hdc: HDC, w: i32, h: i32) {
    let Some(overlay) = overlay_mut(hwnd) else {
        return;
    };
    let theme = overlay.theme;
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
    let pad = (16.0 * dpi) as i32;
    let body_font = font_regular((15.0 * dpi) as i32);
    let small_font = font_regular((12.0 * dpi) as i32);
    let icon_font = font_icon((14.0 * dpi) as i32);
    let expanded = overlay.expanded();
    let text_rc = text_area(overlay, w, h, dpi);
    let body = display_text(&overlay.state);
    let chars: Vec<char> = body.chars().collect();

    SelectObject(hdc, body_font);
    let lines = wrap_lines(hdc, &body, (text_rc.right - text_rc.left).max(1));
    let line_h = line_height(hdc, dpi);
    let content_h = lines.len().max(1) as i32 * line_h;
    let view_h = (text_rc.bottom - text_rc.top).max(1);
    let max_scroll = (content_h - view_h).max(0);
    if overlay.stick_bottom {
        overlay.text_scroll = max_scroll;
    } else {
        overlay.text_scroll = overlay.text_scroll.clamp(0, max_scroll);
    }

    let saved = SaveDC(hdc);
    IntersectClip(hdc, text_rc);
    let rtl = body.chars().any(|c| ('\u{0590}'..='\u{08FF}').contains(&c));
    let sel = selection_range(overlay, chars.len());
    for (i, line) in lines.iter().enumerate() {
        let top = text_rc.top + i as i32 * line_h - overlay.text_scroll;
        if top + line_h < text_rc.top || top > text_rc.bottom {
            continue;
        }
        if let Some((start, end)) = sel {
            let line_start = start.max(line.start);
            let line_end = end.min(line.end);
            if line_start < line_end {
                let x1 = char_x(hdc, &chars, line, line_start, text_rc, rtl);
                let x2 = char_x(hdc, &chars, line, line_end, text_rc, rtl);
                let hi = solid_brush(theme.accent);
                let mark = RECT {
                    left: x1.min(x2),
                    top,
                    right: x1.max(x2).max(x1.min(x2) + 2),
                    bottom: top + line_h,
                };
                FillRect(hdc, &mark, hi);
                delete_obj(hi);
            }
        }
        prep_text(
            hdc,
            if overlay.state.transcript.trim().is_empty() {
                theme.muted
            } else {
                theme.text
            },
        );
        let mut line_rc = RECT {
            left: text_rc.left,
            top,
            right: text_rc.right,
            bottom: top + line_h,
        };
        let shown = wide(&line.text);
        DrawTextW(
            hdc,
            shown.as_ptr(),
            -1,
            &mut line_rc,
            (if rtl {
                windows_sys::Win32::Graphics::Gdi::DT_RIGHT
            } else {
                DT_LEFT
            }) | DT_VCENTER
                | DT_SINGLELINE
                | DT_NOPREFIX,
        );
    }
    RestoreDC(hdc, saved);

    if max_scroll > 0 && expanded {
        let track = RECT {
            left: w - (8.0 * dpi) as i32,
            top: text_rc.top,
            right: w - (4.0 * dpi) as i32,
            bottom: text_rc.bottom,
        };
        let track_brush = solid_brush(theme.bg_elev);
        FillRect(hdc, &track, track_brush);
        delete_obj(track_brush);
        let thumb_h = ((view_h as f32 / content_h as f32) * view_h as f32).max(16.0 * dpi) as i32;
        let thumb_top = text_rc.top
            + ((overlay.text_scroll as f32 / max_scroll as f32) * (view_h - thumb_h) as f32) as i32;
        let thumb = RECT {
            left: track.left,
            top: thumb_top,
            right: track.right,
            bottom: thumb_top + thumb_h,
        };
        let thumb_brush = solid_brush(theme.muted);
        FillRect(hdc, &thumb, thumb_brush);
        delete_obj(thumb_brush);
    }

    if let Some(p) = overlay.state.progress {
        let bar = RECT {
            left: pad,
            top: text_rc.bottom + (6.0 * dpi) as i32,
            right: w - pad,
            bottom: text_rc.bottom + (10.0 * dpi) as i32,
        };
        let bar_bg = solid_brush(theme.bg_elev);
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

    if expanded {
        if overlay.state.mode == OverlayMode::Listening {
            let bar = current_bar(overlay, hwnd, dpi);
            draw_any_button(hdc, bar.any, overlay.state.detect_any, theme, icon_font);
            for (i, chip) in &bar.chips {
                let selected = !overlay.state.detect_any
                    && overlay
                        .state
                        .languages
                        .get(*i)
                        .map(|(code, _)| code == &overlay.state.language_code)
                        .unwrap_or(false);
                let name = overlay
                    .state
                    .languages
                    .get(*i)
                    .map(|(_, name)| name.as_str())
                    .unwrap_or("");
                draw_button(
                    hdc,
                    *chip,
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
                draw_button(
                    hdc,
                    more,
                    if overlay.state.lang_menu_open {
                        "▴"
                    } else {
                        "▾"
                    },
                    if overlay.state.lang_menu_open {
                        theme.accent
                    } else {
                        theme.bg_elev
                    },
                    if overlay.state.lang_menu_open {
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
                for (i, item) in &bar.menu_items {
                    let selected = !overlay.state.detect_any
                        && overlay
                            .state
                            .languages
                            .get(*i)
                            .map(|(code, _)| code == &overlay.state.language_code)
                            .unwrap_or(false);
                    let name = overlay
                        .state
                        .languages
                        .get(*i)
                        .map(|(_, name)| name.as_str())
                        .unwrap_or("");
                    draw_button(
                        hdc,
                        *item,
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

        let buttons = action_buttons(w, h, dpi, overlay.state.mode);
        draw_icon_button(hdc, buttons.settings, "\u{E713}", theme, icon_font);
        draw_icon_button(hdc, buttons.history, "\u{E81C}", theme, icon_font);
        draw_icon_label_button(
            hdc,
            buttons.copy,
            "\u{E8C8}",
            if overlay.copied { "Copied" } else { "Copy" },
            theme.bg_elev,
            theme.text,
            icon_font,
            small_font,
            dpi,
        );
        if overlay.state.mode == OverlayMode::Listening {
            draw_icon_label_button(
                hdc,
                buttons.write,
                "\u{E70F}",
                "Writing",
                if overlay.state.write {
                    theme.accent
                } else {
                    theme.bg_elev
                },
                if overlay.state.write {
                    theme.accent_text
                } else {
                    theme.text
                },
                icon_font,
                small_font,
                dpi,
            );
        }
        if overlay.state.mode != OverlayMode::Setup {
            draw_button(
                hdc,
                buttons.cancel,
                "Cancel",
                theme.bg_elev,
                theme.text,
                small_font,
            );
            draw_button(
                hdc,
                buttons.done,
                if overlay.state.mode == OverlayMode::Error {
                    "Close"
                } else {
                    "Done"
                },
                theme.accent,
                theme.accent_text,
                small_font,
            );
        } else {
            draw_button(
                hdc,
                buttons.done,
                "Close",
                theme.bg_elev,
                theme.text,
                small_font,
            );
        }
    }

    delete_obj(body_font);
    delete_obj(small_font);
    delete_obj(icon_font);
    let _ = font_semibold;
}

unsafe fn IntersectClip(hdc: HDC, rc: RECT) {
    windows_sys::Win32::Graphics::Gdi::IntersectClipRect(hdc, rc.left, rc.top, rc.right, rc.bottom);
}

fn display_text(state: &OverlayState) -> String {
    if !state.transcript.trim().is_empty() {
        return state.transcript.clone();
    }
    match state.mode {
        OverlayMode::Setup => {
            if state.status.trim().is_empty() {
                "Preparing models…".into()
            } else {
                state.status.clone()
            }
        }
        OverlayMode::Error => state.status.clone(),
        _ => {
            if state.live {
                "Listening to PC audio…".into()
            } else {
                "Listening…".into()
            }
        }
    }
}

struct Line {
    start: usize,
    end: usize,
    text: String,
}

unsafe fn wrap_lines(hdc: HDC, text: &str, max_w: i32) -> Vec<Line> {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return vec![Line {
            start: 0,
            end: 0,
            text: String::new(),
        }];
    }
    let mut lines = Vec::new();
    let mut start = 0usize;
    while start < chars.len() {
        if chars[start] == '\n' {
            lines.push(Line {
                start,
                end: start,
                text: String::new(),
            });
            start += 1;
            continue;
        }
        let mut end = start + 1;
        let mut last_space = None;
        while end <= chars.len() {
            if end < chars.len() && chars[end] == '\n' {
                break;
            }
            let slice: String = chars[start..end].iter().collect();
            if text_width(hdc, &slice) > max_w && end > start + 1 {
                end = last_space.map(|i| i + 1).unwrap_or(end - 1).max(start + 1);
                break;
            }
            if end < chars.len() && chars[end - 1] == ' ' {
                last_space = Some(end - 1);
            }
            if end == chars.len() {
                break;
            }
            end += 1;
        }
        let end = end.min(chars.len());
        let text: String = chars[start..end].iter().collect();
        lines.push(Line {
            start,
            end,
            text: text.trim_end().to_string(),
        });
        start = end;
        if start < chars.len() && chars[start] == '\n' {
            start += 1;
        }
    }
    lines
}

unsafe fn text_width(hdc: HDC, text: &str) -> i32 {
    let wide = wide(text);
    let mut size = SIZE { cx: 0, cy: 0 };
    GetTextExtentPoint32W(hdc, wide.as_ptr(), (wide.len() - 1) as i32, &mut size);
    size.cx
}

unsafe fn line_height(hdc: HDC, dpi: f32) -> i32 {
    let mut size = SIZE { cx: 0, cy: 0 };
    let sample = wide("Ag");
    GetTextExtentPoint32W(hdc, sample.as_ptr(), 2, &mut size);
    size.cy.max((20.0 * dpi) as i32)
}

fn selection_range(overlay: &Overlay, len: usize) -> Option<(usize, usize)> {
    match (overlay.sel_anchor, overlay.sel_caret) {
        (Some(a), Some(b)) if a != b => Some((a.min(b).min(len), a.max(b).min(len))),
        _ => None,
    }
}

unsafe fn char_x(hdc: HDC, chars: &[char], line: &Line, index: usize, area: RECT, rtl: bool) -> i32 {
    let index = index.clamp(line.start, line.end);
    let prefix: String = chars[line.start..index].iter().collect();
    let width = text_width(hdc, prefix.trim_end());
    if rtl {
        area.right - width
    } else {
        area.left + width
    }
}

fn text_area(overlay: &Overlay, w: i32, h: i32, dpi: f32) -> RECT {
    let pad = (16.0 * dpi) as i32;
        let bottom_reserve = if overlay.expanded() {
        let mut reserve = (56.0 * dpi) as i32;
        if overlay.state.mode == OverlayMode::Listening {
            reserve += (42.0 * dpi) as i32;
            if overlay.state.lang_menu_open {
                reserve += language_bar(
                    w,
                    dpi,
                    0,
                    &overlay.state.languages,
                    true,
                    overlay.state.lang_menu_scroll,
                )
                .extra_height;
            }
        }
        reserve
    } else {
        pad
    };
    let progress = if overlay.state.progress.is_some() {
        (14.0 * dpi) as i32
    } else {
        0
    };
    RECT {
        left: pad,
        top: pad,
        right: w - pad - if overlay.expanded() { (8.0 * dpi) as i32 } else { 0 },
        bottom: h - bottom_reserve - progress,
    }
}

unsafe fn text_rect(overlay: &Overlay, hwnd: HWND) -> HitRect {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let area = text_area(overlay, rc.right, rc.bottom, dpi);
    HitRect {
        left: area.left,
        top: area.top,
        right: area.right,
        bottom: area.bottom,
    }
}

struct HitRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl HitRect {
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
    }
}

unsafe fn hit_char(overlay: &Overlay, hwnd: HWND, x: i32, y: i32) -> usize {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let area = text_area(overlay, rc.right, rc.bottom, dpi);
    let hdc = GetDC(hwnd);
    let font = font_regular((15.0 * dpi) as i32);
    let old = SelectObject(hdc, font);
    let body = display_text(&overlay.state);
    let chars: Vec<char> = body.chars().collect();
    let lines = wrap_lines(hdc, &body, (area.right - area.left).max(1));
    let line_h = line_height(hdc, dpi).max(1);
    let rtl = body.chars().any(|c| ('\u{0590}'..='\u{08FF}').contains(&c));
    let row = ((y - area.top + overlay.text_scroll) / line_h).clamp(0, lines.len() as i32 - 1) as usize;
    let line = &lines[row];
    let mut best = line.start;
    let mut best_dist = i32::MAX;
    for index in line.start..=line.end {
        let cx = char_x(hdc, &chars, line, index, area, rtl);
        let dist = (cx - x).abs();
        if dist < best_dist {
            best_dist = dist;
            best = index;
        }
    }
    SelectObject(hdc, old);
    delete_obj(font);
    ReleaseDC(hwnd, hdc);
    best
}

unsafe fn update_selection(overlay: &mut Overlay, hwnd: HWND, x: i32, y: i32) {
    let index = hit_char(overlay, hwnd, x, y);
    overlay.sel_caret = Some(index);
    let area = text_rect(overlay, hwnd);
    if y < area.top + 8 {
        overlay.stick_bottom = false;
        overlay.text_scroll = (overlay.text_scroll - 12).max(0);
    } else if y > area.bottom - 8 {
        overlay.stick_bottom = false;
        overlay.text_scroll += 12;
    }
}

unsafe fn scroll_text(overlay: &mut Overlay, hwnd: HWND, delta: i32) {
    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let step = (48.0 * dpi) as i32;
    overlay.stick_bottom = false;
    if delta > 0 {
        overlay.text_scroll = (overlay.text_scroll - step).max(0);
    } else {
        overlay.text_scroll += step;
    }
    overlay.layout();
    InvalidateRect(hwnd, std::ptr::null(), 0);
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

unsafe fn draw_icon_label_button(
    hdc: HDC,
    rc: RECT,
    glyph: &str,
    label: &str,
    bg: u32,
    fg: u32,
    icon_font: windows_sys::Win32::Graphics::Gdi::HFONT,
    text_font: windows_sys::Win32::Graphics::Gdi::HFONT,
    dpi: f32,
) {
    let brush = solid_brush(bg);
    FillRect(hdc, &rc, brush);
    delete_obj(brush);
    SelectObject(hdc, icon_font);
    let icon_w = text_width(hdc, glyph).max((14.0 * dpi) as i32);
    SelectObject(hdc, text_font);
    let label_w = text_width(hdc, label);
    let gap = (8.0 * dpi) as i32;
    let total = icon_w + gap + label_w;
    let start = rc.left + ((rc.right - rc.left) - total).max(0) / 2;
    SelectObject(hdc, icon_font);
    prep_text(hdc, fg);
    let mut icon_rc = RECT {
        left: start,
        top: rc.top,
        right: start + icon_w,
        bottom: rc.bottom,
    };
    let icon = wide(glyph);
    DrawTextW(
        hdc,
        icon.as_ptr(),
        -1,
        &mut icon_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
    SelectObject(hdc, text_font);
    prep_text(hdc, fg);
    let mut text_rc = RECT {
        left: start + icon_w + gap,
        top: rc.top,
        right: rc.right,
        bottom: rc.bottom,
    };
    let text = wide(label);
    DrawTextW(
        hdc,
        text.as_ptr(),
        -1,
        &mut text_rc,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
}

unsafe fn draw_icon_button(hdc: HDC, rc: RECT, glyph: &str, theme: Theme, font: windows_sys::Win32::Graphics::Gdi::HFONT) {
    let brush = solid_brush(theme.bg_elev);
    FillRect(hdc, &rc, brush);
    delete_obj(brush);
    SelectObject(hdc, font);
    prep_text(hdc, theme.text);
    let mut text_rc = rc;
    let t = wide(glyph);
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
    top: i32,
    languages: &[(String, String)],
    menu_open: bool,
    menu_scroll: i32,
) -> LangBar {
    let pad = (16.0 * dpi) as i32;
    let bh = (26.0 * dpi) as i32;
    let gap = (6.0 * dpi) as i32;
    let any_w = (28.0 * dpi) as i32;
    let more_w = (34.0 * dpi) as i32;
    let any = RECT {
        left: pad,
        top,
        right: pad + any_w,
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

unsafe fn current_bar(overlay: &Overlay, hwnd: HWND, dpi: f32) -> LangBar {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let text = text_area(overlay, rc.right, rc.bottom, dpi);
    let top = text.bottom
        + (10.0 * dpi) as i32
        + if overlay.state.progress.is_some() {
            (14.0 * dpi) as i32
        } else {
            0
        };
    language_bar(
        rc.right,
        dpi,
        top,
        &overlay.state.languages,
        overlay.state.lang_menu_open,
        overlay.state.lang_menu_scroll,
    )
}

unsafe fn draw_any_button(
    hdc: HDC,
    rc: RECT,
    selected: bool,
    theme: Theme,
    icon_font: windows_sys::Win32::Graphics::Gdi::HFONT,
) {
    let bg = if selected { theme.accent } else { theme.bg_elev };
    let fg = if selected {
        theme.accent_text
    } else {
        theme.text
    };
    let brush = solid_brush(bg);
    FillRect(hdc, &rc, brush);
    delete_obj(brush);
    SelectObject(hdc, icon_font);
    prep_text(hdc, fg);
    let mut text_rc = rc;
    let glyph = wide("\u{E774}");
    DrawTextW(
        hdc,
        glyph.as_ptr(),
        -1,
        &mut text_rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );
}

struct ActionButtons {
    settings: RECT,
    history: RECT,
    copy: RECT,
    write: RECT,
    cancel: RECT,
    done: RECT,
}

fn action_buttons(w: i32, h: i32, dpi: f32, mode: OverlayMode) -> ActionButtons {
    let pad = (16.0 * dpi) as i32;
    let bh = (28.0 * dpi) as i32;
    let top = h - pad - bh + (2.0 * dpi) as i32;
    let settings = RECT {
        left: pad,
        top,
        right: pad + (32.0 * dpi) as i32,
        bottom: top + bh,
    };
    let history = RECT {
        left: settings.right + (8.0 * dpi) as i32,
        top,
        right: settings.right + (8.0 * dpi) as i32 + (32.0 * dpi) as i32,
        bottom: top + bh,
    };
    let copy_w = (96.0 * dpi) as i32;
    let copy = RECT {
        left: history.right + (8.0 * dpi) as i32,
        top,
        right: history.right + (8.0 * dpi) as i32 + copy_w,
        bottom: top + bh,
    };
    let write_w = (108.0 * dpi) as i32;
    let write = RECT {
        left: copy.right + (8.0 * dpi) as i32,
        top,
        right: copy.right + (8.0 * dpi) as i32 + write_w,
        bottom: top + bh,
    };
    let bw = (68.0 * dpi) as i32;
    let done = RECT {
        left: w - pad - bw,
        top,
        right: w - pad,
        bottom: top + bh,
    };
    let cancel = if mode == OverlayMode::Setup {
        done
    } else {
        RECT {
            left: done.left - (8.0 * dpi) as i32 - bw,
            top,
            right: done.left - (8.0 * dpi) as i32,
            bottom: top + bh,
        }
    };
    ActionButtons {
        settings,
        history,
        copy,
        write,
        cancel,
        done,
    }
}

unsafe fn hits_control(overlay: &Overlay, hwnd: HWND, x: i32, y: i32) -> bool {
    if !overlay.expanded() {
        return false;
    }
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let buttons = action_buttons(rc.right, rc.bottom, dpi, overlay.state.mode);
    if hit(buttons.settings, x, y)
        || hit(buttons.history, x, y)
        || hit(buttons.copy, x, y)
        || (overlay.state.mode == OverlayMode::Listening && hit(buttons.write, x, y))
        || hit(buttons.done, x, y)
        || hit(buttons.cancel, x, y)
    {
        return true;
    }
    if overlay.state.mode != OverlayMode::Listening {
        return false;
    }
    let bar = current_bar(overlay, hwnd, dpi);
    if hit(bar.any, x, y) || bar.more.map(|more| hit(more, x, y)).unwrap_or(false) {
        return true;
    }
    if bar
        .menu_panel
        .map(|panel| hit(panel, x, y))
        .unwrap_or(false)
    {
        return true;
    }
    bar.chips
        .iter()
        .chain(bar.menu_items.iter())
        .any(|(_, chip)| hit(*chip, x, y))
}

unsafe fn handle_click(hwnd: HWND, x: i32, y: i32) {
    let Some(overlay) = overlay_mut(hwnd) else {
        return;
    };
    if !overlay.expanded() {
        return;
    }
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    GetClientRect(hwnd, &mut rc);
    let dpi = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
    let buttons = action_buttons(rc.right, rc.bottom, dpi, overlay.state.mode);
    let target = crate::APP_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
    if hit(buttons.settings, x, y) {
        windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
            target,
            crate::WM_OVERLAY_SETTINGS,
            0,
            0,
        );
        return;
    }
    if hit(buttons.history, x, y) {
        windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
            target,
            crate::WM_OVERLAY_HISTORY,
            0,
            0,
        );
        return;
    }
    if hit(buttons.copy, x, y) {
        overlay.copy_transcript();
        InvalidateRect(hwnd, std::ptr::null(), 0);
        return;
    }
    if overlay.state.mode == OverlayMode::Listening && hit(buttons.write, x, y) {
        windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
            target,
            crate::WM_OVERLAY_WRITE,
            0,
            0,
        );
        return;
    }
    if overlay.state.mode != OverlayMode::Setup && hit(buttons.done, x, y) {
        windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(target, crate::WM_OVERLAY_DONE, 0, 0);
        return;
    }
    if overlay.state.mode == OverlayMode::Setup && hit(buttons.done, x, y) {
        windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
            target,
            crate::WM_OVERLAY_CANCEL,
            0,
            0,
        );
        return;
    }
    if overlay.state.mode != OverlayMode::Setup && hit(buttons.cancel, x, y) {
        windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
            target,
            crate::WM_OVERLAY_CANCEL,
            0,
            0,
        );
        return;
    }
    if overlay.state.mode == OverlayMode::Listening {
        let bar = current_bar(overlay, hwnd, dpi);
        if hit(bar.any, x, y) {
            windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(target, crate::WM_OVERLAY_ANY, 0, 0);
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

fn hit(rc: RECT, x: i32, y: i32) -> bool {
    x >= rc.left && x <= rc.right && y >= rc.top && y <= rc.bottom
}

pub fn copy_text(hwnd: HWND, text: &str) -> bool {
    copy_to_clipboard(hwnd, text)
}

fn copy_to_clipboard(hwnd: HWND, text: &str) -> bool {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return false;
        }
        EmptyClipboard();
        let wide = wide(text);
        let bytes = wide.len() * 2;
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if mem.is_null() {
            CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(mem) as *mut u16;
        if ptr.is_null() {
            CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        GlobalUnlock(mem);
        let ok = !SetClipboardData(CF_UNICODETEXT, mem).is_null();
        CloseClipboard();
        ok
    }
}

unsafe fn overlay_mut(hwnd: HWND) -> Option<&'static mut Overlay> {
    let _ = hwnd;
    let app = crate::APP_HWND.load(std::sync::atomic::Ordering::SeqCst) as HWND;
    if app.is_null() {
        return None;
    }
    let ptr = GetWindowLongPtrW(app, GWLP_USERDATA) as *mut crate::App;
    if ptr.is_null() {
        None
    } else {
        Some(&mut (*ptr).overlay)
    }
}

pub unsafe fn bind_app(app_hwnd: HWND, app: *mut crate::App) {
    SetWindowLongPtrW(app_hwnd, GWLP_USERDATA, app as isize);
}
