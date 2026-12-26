use std::env;
use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    if let Ok(dir) = env::var("TRANSCRIPTICO_SERVER_DATA") {
        return PathBuf::from(dir);
    }
    let home = env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".local/share/transcriptico-server")
}

pub fn models_dir() -> PathBuf {
    data_dir().join("models")
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn bind_addr() -> String {
    env::var("TRANSCRIPTICO_SERVER_BIND").unwrap_or_else(|_| "0.0.0.0:9853".into())
}
