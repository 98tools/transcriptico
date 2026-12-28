use crate::startup::{icon_path, APP_NAME};
use crossbeam_channel::Sender;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, StandardItem};
use ksni::{MenuItem, Tray};

#[derive(Clone, Debug)]
pub enum TrayCmd {
    Dictate,
    Live,
    Settings,
    History,
    DownloadAll,
    ToggleAutoStop,
    ToggleStartup,
    ToggleFollow,
    Quit,
}

pub struct AppTray {
    tx: Sender<TrayCmd>,
    languages: String,
    auto_stop: bool,
    startup: bool,
    follow_focus: bool,
    icon: Vec<ksni::Icon>,
}

impl AppTray {
    pub fn spawn(tx: Sender<TrayCmd>) -> Option<Handle<Self>> {
        let tray = Self {
            tx,
            languages: "English".into(),
            auto_stop: true,
            startup: false,
            follow_focus: false,
            icon: load_icon(),
        };
        tray.assume_sni_available(true).spawn().ok()
    }
}

impl Tray for AppTray {
    fn id(&self) -> String {
        APP_NAME.into()
    }

    fn title(&self) -> String {
        APP_NAME.into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icon.clone()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: format!("{APP_NAME}  •  {}", crate::hotkey::DICTATE_LABEL),
            description: String::new(),
            icon_name: String::new(),
            icon_pixmap: self.icon.clone(),
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.send(TrayCmd::Dictate);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let tx = self.tx.clone();
        let languages = format!("Languages: {}", self.languages);
        vec![
            StandardItem {
                label: format!("Dictate    {}", crate::hotkey::DICTATE_LABEL),
                activate: Box::new({
                    let tx = tx.clone();
                    move |_| {
                        let _ = tx.send(TrayCmd::Dictate);
                    }
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Live transcription".into(),
                activate: Box::new({
                    let tx = tx.clone();
                    move |_| {
                        let _ = tx.send(TrayCmd::Live);
                    }
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Settings…".into(),
                activate: Box::new({
                    let tx = tx.clone();
                    move |_| {
                        let _ = tx.send(TrayCmd::Settings);
                    }
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "History…".into(),
                activate: Box::new({
                    let tx = tx.clone();
                    move |_| {
                        let _ = tx.send(TrayCmd::History);
                    }
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: languages,
                enabled: false,
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Download all language packs".into(),
                activate: Box::new({
                    let tx = tx.clone();
                    move |_| {
                        let _ = tx.send(TrayCmd::DownloadAll);
                    }
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Stop automatically after a pause".into(),
                checked: self.auto_stop,
                activate: Box::new({
                    let tx = tx.clone();
                    move |_| {
                        let _ = tx.send(TrayCmd::ToggleAutoStop);
                    }
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Start at login".into(),
                checked: self.startup,
                activate: Box::new({
                    let tx = tx.clone();
                    move |_| {
                        let _ = tx.send(TrayCmd::ToggleStartup);
                    }
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Type only new speech into each text box".into(),
                checked: self.follow_focus,
                activate: Box::new({
                    let tx = tx.clone();
                    move |_| {
                        let _ = tx.send(TrayCmd::ToggleFollow);
                    }
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit".into(),
                activate: Box::new(move |_| {
                    let _ = tx.send(TrayCmd::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

pub fn refresh(handle: &Handle<AppTray>, languages: &str, auto_stop: bool, startup: bool, follow: bool) {
    handle.update(|tray| {
        tray.languages = languages.to_string();
        tray.auto_stop = auto_stop;
        tray.startup = startup;
        tray.follow_focus = follow;
    });
}

fn load_icon() -> Vec<ksni::Icon> {
    let Some(path) = icon_path() else {
        return Vec::new();
    };
    let Ok(img) = image::open(path) else {
        return Vec::new();
    };
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    for pixel in rgba.pixels() {
        data.extend_from_slice(&[pixel[3], pixel[0], pixel[1], pixel[2]]);
    }
    vec![ksni::Icon {
        width: width as i32,
        height: height as i32,
        data,
    }]
}
