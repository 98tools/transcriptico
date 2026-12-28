use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

fn default_silence() -> f32 {
    3.0
}
fn default_dictate_source() -> AudioSource {
    AudioSource::Microphone
}
fn default_listen_source() -> AudioSource {
    AudioSource::Desktop
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    /// Kept so older config files still load. Prefer `preferred_languages`.
    #[serde(default = "default_language")]
    pub language: String,
    /// Languages the detector may choose from. Empty means every downloaded language.
    /// One language pins dictation to that language. Several restrict auto-detect.
    #[serde(default)]
    pub preferred_languages: Vec<String>,
    #[serde(default = "default_true")]
    pub auto_stop: bool,
    /// Seconds of silence after speech before dictation finishes.
    #[serde(default = "default_silence")]
    pub silence_seconds: f32,
    /// Start-at-login. The JSON key stays `start_with_windows` so settings match Windows.
    #[serde(default)]
    pub start_with_windows: bool,
    /// When true, each newly focused text box receives only the speech after that click.
    #[serde(default)]
    pub follow_focus: bool,
    /// Bring the original text box back before typing. Off unless chosen.
    /// Ignored while `follow_focus` is on.
    #[serde(default)]
    pub refocus_target: bool,
    /// Keep each finished or cancelled dictation so it can be copied or inserted later.
    #[serde(default)]
    pub save_history: bool,
    /// Inputs used while Writing is on. Default: microphone.
    #[serde(default = "default_dictate_source")]
    pub dictate_source: AudioSource,
    /// Inputs used while Writing is off. Default: PC audio.
    #[serde(default = "default_listen_source")]
    pub listen_source: AudioSource,
    /// Writing types recognized text. Off listens and displays only.
    /// The last popup choice is the default for the next shortcut open.
    #[serde(default = "default_true")]
    pub write: bool,
    /// Last dragged popup position. Missing means the default bottom-center place.
    #[serde(default)]
    pub popup_x: Option<i32>,
    #[serde(default)]
    pub popup_y: Option<i32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioSource {
    Microphone,
    Desktop,
    #[default]
    Both,
}

impl AudioSource {
    pub fn mic_on(self) -> bool {
        matches!(self, AudioSource::Microphone | AudioSource::Both)
    }

    pub fn desktop_on(self) -> bool {
        matches!(self, AudioSource::Desktop | AudioSource::Both)
    }

    pub fn with_mic(self, on: bool) -> Self {
        match (on, self.desktop_on()) {
            (true, true) => AudioSource::Both,
            (true, false) => AudioSource::Microphone,
            (false, true) => AudioSource::Desktop,
            (false, false) => self,
        }
    }

    pub fn with_desktop(self, on: bool) -> Self {
        match (self.mic_on(), on) {
            (true, true) => AudioSource::Both,
            (true, false) => AudioSource::Microphone,
            (false, true) => AudioSource::Desktop,
            (false, false) => self,
        }
    }
}

fn default_language() -> String {
    "auto".into()
}
fn default_true() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: "auto".into(),
            preferred_languages: vec!["en".into()],
            auto_stop: true,
            silence_seconds: 3.0,
            start_with_windows: false,
            follow_focus: false,
            refocus_target: false,
            save_history: false,
            dictate_source: AudioSource::Microphone,
            listen_source: AudioSource::Desktop,
            write: true,
            popup_x: None,
            popup_y: None,
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let path = config_path();
        let mut cfg: Self = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        cfg.normalize();
        cfg
    }

    pub fn save(&self) {
        let path = config_path();
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn normalize(&mut self) {
        self.silence_seconds = self.silence_seconds.clamp(1.0, 60.0);
        self.preferred_languages = self
            .preferred_languages
            .iter()
            .map(|c| crate::models::normalize_lang(c))
            .filter(|c| crate::models::pack_for_lang(c).is_some())
            .collect();
        self.preferred_languages.sort();
        self.preferred_languages.dedup();
        if self.preferred_languages.is_empty() && self.language != "auto" {
            let lang = crate::models::normalize_lang(&self.language);
            if crate::models::pack_for_lang(&lang).is_some() {
                self.preferred_languages.push(lang);
            }
        }
        self.language = if self.preferred_languages.len() == 1 {
            self.preferred_languages[0].clone()
        } else {
            "auto".into()
        };
    }

    pub fn preferred_label(&self) -> String {
        if self.preferred_languages.is_empty() {
            "Auto · all downloaded".into()
        } else if self.preferred_languages.len() == 1 {
            crate::models::language_name(&self.preferred_languages[0])
        } else {
            self.preferred_languages
                .iter()
                .map(|c| c.to_uppercase())
                .collect::<Vec<_>>()
                .join(" · ")
        }
    }
}

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn app_data_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".local/share"));
    base.join("transcriptico")
}

pub fn models_dir() -> PathBuf {
    app_data_dir().join("models")
}

fn config_path() -> PathBuf {
    app_data_dir().join("config.json")
}

pub fn runtime_dir() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}
