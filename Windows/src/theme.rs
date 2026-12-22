use crate::winutil::rgb;
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::Registry::{
    RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD,
};

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub bg: u32,
    pub bg_elev: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
    pub accent_text: u32,
    pub danger: u32,
    pub border: u32,
    pub mic: u32,
}

impl Theme {
    pub fn system() -> Self {
        if apps_use_light_theme() {
            Self::light()
        } else {
            Self::dark()
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            bg: rgb(32, 32, 32),
            bg_elev: rgb(45, 45, 45),
            text: rgb(243, 243, 243),
            muted: rgb(180, 180, 180),
            accent: rgb(96, 205, 255),
            accent_text: rgb(0, 40, 60),
            danger: rgb(255, 153, 164),
            border: rgb(70, 70, 70),
            mic: rgb(255, 90, 95),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg: rgb(249, 249, 249),
            bg_elev: rgb(255, 255, 255),
            text: rgb(26, 26, 26),
            muted: rgb(90, 90, 90),
            accent: rgb(0, 95, 184),
            accent_text: rgb(255, 255, 255),
            danger: rgb(196, 43, 28),
            border: rgb(220, 220, 220),
            mic: rgb(196, 43, 28),
        }
    }
}

fn apps_use_light_theme() -> bool {
    let sub = crate::winutil::wide(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
    );
    let name = crate::winutil::wide("AppsUseLightTheme");
    let mut data: u32 = 1;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut data as *mut u32 as *mut _,
            &mut size,
        )
    };
    status == 0 && data != 0
}

#[allow(dead_code)]
fn _handle(_: HANDLE) {}
