use crate::paths::{config_path, data_dir};
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ApiKeyRecord {
    pub id: String,
    pub name: String,
    pub prefix: String,
    pub hash: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub admin_password_hash: Option<String>,
    #[serde(default)]
    pub api_keys: Vec<ApiKeyRecord>,
    #[serde(default = "default_origins")]
    pub allowed_origins: Vec<String>,
    #[serde(default = "default_languages")]
    pub enabled_languages: Vec<String>,
    #[serde(default = "default_ttl")]
    pub token_ttl_seconds: u64,
}

fn default_origins() -> Vec<String> {
    vec![
        "http://localhost:9853".into(),
        "http://127.0.0.1:9853".into(),
        "http://localhost:9851".into(),
        "http://127.0.0.1:9851".into(),
        "http://localhost:5173".into(),
        "http://127.0.0.1:5173".into(),
        "https://98tools.com".into(),
        "https://dev2.99.web.tr".into(),
        "https://dev2-transcriptico.99.web.tr".into(),
    ]
}

fn default_languages() -> Vec<String> {
    vec!["en".into()]
}

fn default_ttl() -> u64 {
    120
}

impl Default for Config {
    fn default() -> Self {
        Self {
            admin_password_hash: None,
            api_keys: Vec::new(),
            allowed_origins: default_origins(),
            enabled_languages: default_languages(),
            token_ttl_seconds: default_ttl(),
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let path = config_path();
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        fs::create_dir_all(data_dir()).map_err(|e| e.to_string())?;
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(config_path(), text).map_err(|e| e.to_string())
    }

    pub fn setup_needed(&self) -> bool {
        self.admin_password_hash.is_none()
    }
}
