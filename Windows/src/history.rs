use crate::config::app_data_dir;
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub when: String,
    pub text: String,
}

pub fn load() -> Vec<HistoryEntry> {
    fs::read_to_string(history_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(entries: &[HistoryEntry]) {
    let path = history_path();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(entries) {
        let _ = fs::write(path, json);
    }
}

pub fn push(text: &str) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    let mut entries = load();
    if entries.first().map(|e| e.text.as_str()) == Some(text) {
        return;
    }
    entries.insert(
        0,
        HistoryEntry {
            when: now_label(),
            text: text.to_string(),
        },
    );
    entries.truncate(500);
    save(&entries);
}

pub fn remove(index: usize) -> Vec<HistoryEntry> {
    let mut entries = load();
    if index < entries.len() {
        entries.remove(index);
        save(&entries);
    }
    entries
}

pub fn clear() {
    save(&[]);
}

fn history_path() -> std::path::PathBuf {
    app_data_dir().join("history.json")
}

fn now_label() -> String {
    unsafe {
        let mut time = windows_sys::Win32::Foundation::SYSTEMTIME {
            wYear: 0,
            wMonth: 0,
            wDayOfWeek: 0,
            wDay: 0,
            wHour: 0,
            wMinute: 0,
            wSecond: 0,
            wMilliseconds: 0,
        };
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut time);
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute
        )
    }
}
