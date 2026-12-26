use crate::config::{ApiKeyRecord, Config};
use crate::engine::Engine;
use crate::models::{self, PACKS, SHARED_FILES};
use chrono::{Duration, Utc};
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

#[derive(Clone)]
pub struct AppState {
    pub inner: Arc<Inner>,
}

pub struct Inner {
    pub config: Mutex<Config>,
    pub engine: Engine,
    pub tokens: Mutex<HashMap<String, SessionToken>>,
    pub admin_sessions: Mutex<HashMap<String, Instant>>,
    pub live: Mutex<HashMap<String, LiveInfo>>,
    pub download: Mutex<DownloadState>,
    pub started: Instant,
}

#[derive(Clone, Debug)]
pub struct SessionToken {
    pub language: Option<String>,
    pub expires_at: chrono::DateTime<Utc>,
    pub used: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct LiveInfo {
    pub id: String,
    pub language: String,
    pub started_at: String,
    pub kind: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct DownloadState {
    pub active: bool,
    pub file: Option<String>,
    pub got: u64,
    pub total: Option<u64>,
    pub error: Option<String>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Inner {
                config: Mutex::new(Config::load()),
                engine: Engine::new(),
                tokens: Mutex::new(HashMap::new()),
                admin_sessions: Mutex::new(HashMap::new()),
                live: Mutex::new(HashMap::new()),
                download: Mutex::new(DownloadState::default()),
                started: Instant::now(),
            }),
        }
    }

    pub fn config(&self) -> Config {
        self.inner.config.lock().clone()
    }

    pub fn save_config(&self, config: Config) -> Result<(), String> {
        config.save()?;
        *self.inner.config.lock() = config;
        Ok(())
    }

    pub fn origin_allowed(&self, origin: Option<&str>) -> bool {
        let Some(origin) = origin.filter(|o| !o.is_empty()) else {
            return true;
        };
        let cfg = self.config();
        cfg.allowed_origins.iter().any(|allowed| allowed == origin)
    }

    pub fn find_api_key(&self, secret: &str) -> Option<ApiKeyRecord> {
        let hash = crate::auth::hash_secret(secret);
        self.config()
            .api_keys
            .into_iter()
            .find(|key| key.hash == hash)
    }

    pub fn mint_token(&self, language: Option<String>) -> (String, String) {
        let cfg = self.config();
        let token = crate::auth::random_token("tst_");
        let expires = Utc::now() + Duration::seconds(cfg.token_ttl_seconds as i64);
        self.inner.tokens.lock().insert(
            token.clone(),
            SessionToken {
                language,
                expires_at: expires,
                used: false,
            },
        );
        (token, expires.to_rfc3339())
    }

    pub fn take_token(&self, token: &str) -> Result<SessionToken, String> {
        let mut tokens = self.inner.tokens.lock();
        tokens.retain(|_, t| t.expires_at > Utc::now());
        let Some(entry) = tokens.get_mut(token) else {
            return Err("invalid or expired token".into());
        };
        if entry.used {
            return Err("token already used".into());
        }
        if entry.expires_at <= Utc::now() {
            tokens.remove(token);
            return Err("invalid or expired token".into());
        }
        entry.used = true;
        Ok(entry.clone())
    }

    pub fn create_admin_session(&self) -> String {
        let id = crate::auth::random_token("adm_");
        self.inner
            .admin_sessions
            .lock()
            .insert(id.clone(), Instant::now());
        id
    }

    pub fn admin_ok(&self, cookie: Option<&str>) -> bool {
        let Some(id) = cookie else {
            return false;
        };
        let mut sessions = self.inner.admin_sessions.lock();
        sessions.retain(|_, started| started.elapsed().as_secs() < 60 * 60 * 12);
        sessions.contains_key(id)
    }

    pub fn drop_admin_session(&self, cookie: Option<&str>) {
        if let Some(id) = cookie {
            self.inner.admin_sessions.lock().remove(id);
        }
    }
}

pub fn needed_downloads(enabled: &[String]) -> Vec<String> {
    let mut files: Vec<String> = SHARED_FILES.iter().map(|s| (*s).to_string()).collect();
    for pack in models::packs_for_langs(enabled) {
        files.push(format!("{pack}.tzf.gz"));
    }
    files
}

pub fn spawn_downloads(state: AppState) {
    std::thread::spawn(move || {
        let enabled = state.config().enabled_languages;
        let files = needed_downloads(&enabled);
        {
            let mut dl = state.inner.download.lock();
            dl.active = true;
            dl.error = None;
        }
        for file in files {
            if models::models_dir_has(&models::unpacked_name(&file)) {
                continue;
            }
            {
                let mut dl = state.inner.download.lock();
                dl.file = Some(file.clone());
                dl.got = 0;
                dl.total = None;
            }
            let state2 = state.clone();
            let result = models::download_and_unpack(&file, |got, total| {
                let mut dl = state2.inner.download.lock();
                dl.got = got;
                dl.total = total;
            });
            if let Err(err) = result {
                let mut dl = state.inner.download.lock();
                dl.active = false;
                dl.error = Some(err);
                return;
            }
        }
        let _ = state.inner.engine.load_shared();
        for pack in models::packs_for_langs(&state.config().enabled_languages) {
            if let Ok(models) = state.inner.engine.checkout(&pack) {
                state.inner.engine.checkin(&pack, models);
            }
        }
        let mut dl = state.inner.download.lock();
        dl.active = false;
        dl.file = None;
        dl.got = 0;
        dl.total = None;
    });
}

pub fn models_ready(enabled: &[String]) -> bool {
    models::shared_ready()
        && models::packs_for_langs(enabled)
            .iter()
            .all(|p| models::pack_ready(p))
}

pub fn model_inventory() -> Vec<serde_json::Value> {
    let mut rows = Vec::new();
    for gz in SHARED_FILES {
        let name = models::unpacked_name(gz);
        let path = crate::paths::models_dir().join(&name);
        rows.push(serde_json::json!({
            "name": name,
            "kind": "shared",
            "ready": path.is_file(),
            "bytes": models::file_bytes(&path),
        }));
    }
    for pack in PACKS {
        let name = format!("{pack}.tzf");
        let path = crate::paths::models_dir().join(&name);
        rows.push(serde_json::json!({
            "name": name,
            "kind": "pack",
            "pack": pack,
            "ready": path.is_file(),
            "bytes": models::file_bytes(&path),
        }));
    }
    rows
}
