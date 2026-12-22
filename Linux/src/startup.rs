use crate::config::home_dir;
use std::fs;
use std::path::PathBuf;

pub const APP_ID: &str = "org.transcriptico.App";
pub const APP_NAME: &str = "transcriptico";

pub fn desktop_file_path() -> PathBuf {
    home_dir()
        .join(".local/share/applications")
        .join(format!("{APP_ID}.desktop"))
}

pub fn autostart_path() -> PathBuf {
    home_dir()
        .join(".config/autostart")
        .join("transcriptico.desktop")
}

pub fn install_desktop_file() {
    let path = desktop_file_path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
        let _ = fs::remove_file(dir.join("com.98tools.transcriptico.desktop"));
    }
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| APP_NAME.into());
    let icon = icon_path()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| APP_NAME.into());
    let body = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=transcriptico\n\
         Comment=On-device speech-to-text\n\
         Exec={exe}\n\
         Icon={icon}\n\
         Terminal=false\n\
         Categories=Utility;Accessibility;\n\
         StartupNotify=false\n\
         StartupWMClass={APP_ID}\n\
         X-GNOME-UsesNotifications=false\n"
    );
    let _ = fs::write(path, body);
}

pub fn apply_startup(enable: bool) {
    let path = autostart_path();
    if enable {
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| APP_NAME.into());
        let body = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=transcriptico\n\
             Comment=On-device speech-to-text\n\
             Exec={exe}\n\
             Terminal=false\n\
             X-GNOME-Autostart-enabled=true\n"
        );
        let _ = fs::write(path, body);
    } else {
        let _ = fs::remove_file(path);
    }
}

pub fn icon_path() -> Option<PathBuf> {
    let candidates = [
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("transcriptico-icon-256.png"))),
        Some(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/transcriptico-icon-256.png"),
        ),
        Some(home_dir().join(".local/share/icons/transcriptico.png")),
    ];
    candidates.into_iter().flatten().find(|p| p.is_file())
}

pub fn install_icon() {
    if let Some(src) = icon_path() {
        let dest_dir = home_dir().join(".local/share/icons");
        let _ = fs::create_dir_all(&dest_dir);
        let dest = dest_dir.join("transcriptico.png");
        let _ = fs::copy(src, dest);
    }
}
