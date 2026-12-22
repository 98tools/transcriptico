use egui::Color32;

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub bg: Color32,
    pub bg_elev: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub danger: Color32,
    pub border: Color32,
    pub mic: Color32,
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
            bg: Color32::from_rgb(32, 32, 32),
            bg_elev: Color32::from_rgb(45, 45, 45),
            text: Color32::from_rgb(243, 243, 243),
            muted: Color32::from_rgb(180, 180, 180),
            accent: Color32::from_rgb(96, 205, 255),
            accent_text: Color32::from_rgb(0, 40, 60),
            danger: Color32::from_rgb(255, 153, 164),
            border: Color32::from_rgb(70, 70, 70),
            mic: Color32::from_rgb(255, 90, 95),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg: Color32::from_rgb(249, 249, 249),
            bg_elev: Color32::from_rgb(255, 255, 255),
            text: Color32::from_rgb(26, 26, 26),
            muted: Color32::from_rgb(90, 90, 90),
            accent: Color32::from_rgb(0, 95, 184),
            accent_text: Color32::from_rgb(255, 255, 255),
            danger: Color32::from_rgb(196, 43, 28),
            border: Color32::from_rgb(220, 220, 220),
            mic: Color32::from_rgb(196, 43, 28),
        }
    }
}

fn apps_use_light_theme() -> bool {
    if let Ok(scheme) = std::env::var("TRANSCRIPTICO_THEME") {
        return scheme.eq_ignore_ascii_case("light");
    }
    if let Some(value) = gsettings("color-scheme") {
        if value.contains("prefer-dark") {
            return false;
        }
        if value.contains("prefer-light") {
            return true;
        }
    }
    if let Some(theme) = gsettings("gtk-theme") {
        let lower = theme.to_ascii_lowercase();
        if lower.contains("dark") {
            return false;
        }
    }
    if let Ok(gtk) = std::env::var("GTK_THEME") {
        if gtk.to_ascii_lowercase().contains("dark") {
            return false;
        }
    }
    true
}

fn gsettings(key: &str) -> Option<String> {
    let output = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", key])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}
