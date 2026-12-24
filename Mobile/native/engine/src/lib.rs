mod engine;
mod models;
mod wav;
#[cfg(target_os = "android")]
mod android_jni;

use crossbeam_channel::{unbounded, Receiver, Sender};
use engine::{EngineCmd, EngineEvt};
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::sync::{Mutex, OnceLock};

static STARTED: OnceLock<()> = OnceLock::new();
static CMD_TX: Mutex<Option<Sender<EngineCmd>>> = Mutex::new(None);
static EVT_RX: Mutex<Option<Receiver<EngineEvt>>> = Mutex::new(None);
static LAST_EVENT: Mutex<Option<CString>> = Mutex::new(None);
static LAST_FILE: Mutex<Option<CString>> = Mutex::new(None);

fn ensure_runtime() {
    STARTED.get_or_init(|| {
        pin_fast_cores();
        let (cmd_tx, cmd_rx) = unbounded();
        let (evt_tx, evt_rx) = unbounded();
        engine::spawn(cmd_rx, evt_tx);
        *CMD_TX.lock().unwrap() = Some(cmd_tx);
        *EVT_RX.lock().unwrap() = Some(evt_rx);
    });
}

fn send_cmd(cmd: EngineCmd) {
    ensure_runtime();
    if let Some(tx) = CMD_TX.lock().unwrap().as_ref() {
        let _ = tx.send(cmd);
    }
}

fn evt_json(evt: EngineEvt) -> String {
    let value = match evt {
        EngineEvt::Status(text) => serde_json::json!({"type":"status","text":text}),
        EngineEvt::Download { label, got, total } => {
            serde_json::json!({"type":"download","label":label,"got":got,"total":total})
        }
        EngineEvt::Ready => serde_json::json!({"type":"ready"}),
        EngineEvt::Level(value) => serde_json::json!({"type":"level","value":value}),
        EngineEvt::Partial(text) => serde_json::json!({"type":"partial","text":text}),
        EngineEvt::Commit(text) => serde_json::json!({"type":"commit","text":text}),
        EngineEvt::Language { code, name } => {
            serde_json::json!({"type":"language","code":code,"name":name})
        }
        EngineEvt::ReplaceAll { text } => serde_json::json!({"type":"replaceAll","text":text}),
        EngineEvt::Finished { text } => serde_json::json!({"type":"finished","text":text}),
        EngineEvt::Cancelled => serde_json::json!({"type":"cancelled"}),
        EngineEvt::Error(text) => serde_json::json!({"type":"error","text":text}),
    };
    value.to_string()
}

fn cstr<'a>(ptr: *const c_char) -> &'a str {
    if ptr.is_null() {
        return "";
    }
    unsafe { CStr::from_ptr(ptr) }.to_str().unwrap_or("")
}

#[no_mangle]
pub extern "C" fn transcriptico_set_models_dir(path: *const c_char) {
    models::set_models_dir(std::path::PathBuf::from(cstr(path)));
}

#[no_mangle]
pub extern "C" fn transcriptico_set_preferred(json: *const c_char) {
    let langs: Vec<String> = serde_json::from_str(cstr(json)).unwrap_or_default();
    models::set_preferred(langs);
}

#[no_mangle]
pub extern "C" fn transcriptico_prepare() {
    send_cmd(EngineCmd::Prepare);
}

#[no_mangle]
pub extern "C" fn transcriptico_start(
    preferred_json: *const c_char,
    auto_stop: i32,
    silence_seconds: f32,
    follow_focus: i32,
) {
    let preferred: Vec<String> = serde_json::from_str(cstr(preferred_json)).unwrap_or_default();
    send_cmd(EngineCmd::Start {
        preferred,
        auto_stop: auto_stop != 0,
        silence_seconds,
        follow_focus: follow_focus != 0,
    });
}

#[no_mangle]
pub extern "C" fn transcriptico_audio(pcm: *const f32, len: usize) {
    if pcm.is_null() || len == 0 {
        return;
    }
    let chunk = unsafe { std::slice::from_raw_parts(pcm, len) }.to_vec();
    send_cmd(EngineCmd::Audio(chunk));
}

#[no_mangle]
pub extern "C" fn transcriptico_stop() {
    send_cmd(EngineCmd::Stop);
}

#[no_mangle]
pub extern "C" fn transcriptico_cancel() {
    send_cmd(EngineCmd::Cancel);
}

#[no_mangle]
pub extern "C" fn transcriptico_set_language(code: *const c_char) {
    send_cmd(EngineCmd::SetLanguage(cstr(code).to_string()));
}

#[no_mangle]
pub extern "C" fn transcriptico_detect_any() {
    send_cmd(EngineCmd::DetectAny);
}

#[no_mangle]
pub extern "C" fn transcriptico_new_focus() {
    send_cmd(EngineCmd::NewFocus);
}

/// Blocks until the engine emits an event. Returns a JSON object owned by the caller until the next wait.
#[no_mangle]
pub extern "C" fn transcriptico_wait_event() -> *const c_char {
    ensure_runtime();
    let evt = EVT_RX.lock().unwrap().as_ref().and_then(|rx| rx.recv().ok());
    let Some(evt) = evt else {
        return std::ptr::null();
    };
    let json = CString::new(evt_json(evt)).unwrap_or_else(|_| CString::new("{}").unwrap());
    let mut slot = LAST_EVENT.lock().unwrap();
    *slot = Some(json);
    slot.as_ref().unwrap().as_ptr()
}

#[no_mangle]
pub extern "C" fn transcriptico_transcribe_file(path: *const c_char, language: *const c_char) -> *const c_char {
    let result = engine::transcribe_file(std::path::Path::new(cstr(path)), cstr(language))
        .unwrap_or_else(|e| format!("error: {e}"));
    let json = CString::new(result).unwrap_or_else(|_| CString::new("error").unwrap());
    let mut slot = LAST_FILE.lock().unwrap();
    *slot = Some(json);
    slot.as_ref().unwrap().as_ptr()
}

fn pin_fast_cores() {
    #[cfg(target_os = "android")]
    unsafe {
        let mut caps = [0i32; 64];
        let mut n = 0usize;
        let mut max = 0i32;
        while n < caps.len() {
            let path = format!("/sys/devices/system/cpu/cpu{n}/cpu_capacity");
            let Ok(text) = std::fs::read_to_string(&path) else {
                break;
            };
            caps[n] = text.trim().parse().unwrap_or(0);
            if caps[n] > max {
                max = caps[n];
            }
            n += 1;
        }
        if max <= 0 || n == 0 {
            return;
        }
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        libc::CPU_ZERO(&mut set);
        for i in 0..n {
            if caps[i] * 10 >= max * 9 {
                libc::CPU_SET(i, &mut set);
            }
        }
        libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set);
    }
}
