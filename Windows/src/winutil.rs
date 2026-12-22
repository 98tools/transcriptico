use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, CreateSolidBrush, DeleteObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, FF_DONTCARE, FW_NORMAL, FW_SEMIBOLD,
    HBRUSH, HFONT, OUT_DEFAULT_PRECIS, TRANSPARENT,
};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, LoadImageW, SendMessageW, SystemParametersInfoW, HICON, ICON_BIG, ICON_SMALL,
    IMAGE_ICON, LR_DEFAULTCOLOR, SM_CXICON, SM_CXSCREEN, SM_CXSMICON, SM_CYICON, SM_CYSCREEN,
    SM_CYSMICON, SPI_GETWORKAREA, WM_SETICON,
};

pub const APP_NAME: &str = "transcriptico";
const APP_ICON_ID: usize = 1;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

pub fn screen_size() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }
}

pub fn work_area() -> RECT {
    unsafe {
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: GetSystemMetrics(SM_CXSCREEN),
            bottom: GetSystemMetrics(SM_CYSCREEN),
        };
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rc as *mut RECT as *mut _, 0);
        rc
    }
}

pub fn make_font(px: i32, weight: i32) -> HFONT {
    let face = wide("Segoe UI");
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_DONTCARE) as u32,
            face.as_ptr(),
        )
    }
}

pub fn font_regular(px: i32) -> HFONT {
    make_font(px, FW_NORMAL as i32)
}
pub fn font_semibold(px: i32) -> HFONT {
    make_font(px, FW_SEMIBOLD as i32)
}

pub fn font_icon(px: i32) -> HFONT {
    let face = wide("Segoe Fluent Icons");
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_DONTCARE) as u32,
            face.as_ptr(),
        )
    }
}

pub fn solid_brush(color: u32) -> HBRUSH {
    unsafe { CreateSolidBrush(color) }
}

pub unsafe fn delete_obj(obj: *mut core::ffi::c_void) {
    if !obj.is_null() {
        DeleteObject(obj);
    }
}

pub unsafe fn prep_text(hdc: windows_sys::Win32::Graphics::Gdi::HDC, color: u32) {
    SetBkMode(hdc, TRANSPARENT as i32);
    SetTextColor(hdc, color);
}

pub fn loword(v: u32) -> i32 {
    (v & 0xFFFF) as i16 as i32
}
pub fn hiword(v: u32) -> i32 {
    ((v >> 16) & 0xFFFF) as i16 as i32
}

pub type WindowProc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

pub unsafe fn app_icon(small: bool) -> HICON {
    let (cx, cy) = if small {
        (SM_CXSMICON, SM_CYSMICON)
    } else {
        (SM_CXICON, SM_CYICON)
    };
    LoadImageW(
        GetModuleHandleW(std::ptr::null()),
        APP_ICON_ID as *const u16,
        IMAGE_ICON,
        GetSystemMetrics(cx),
        GetSystemMetrics(cy),
        LR_DEFAULTCOLOR,
    ) as HICON
}

pub unsafe fn apply_window_icons(hwnd: HWND) {
    let big = app_icon(false);
    let small = app_icon(true);
    if !big.is_null() {
        SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, big as isize);
    }
    if !small.is_null() {
        SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, small as isize);
    }
}
