#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod config;
mod engine;
mod history;
mod history_ui;
mod inject;
mod models;
mod overlay;
mod settings;
mod theme;
mod tray;
mod wav;
mod winutil;

use crate::audio::start_capture;
use crate::config::Config;
use crate::engine::{spawn as spawn_engine, EngineCmd, EngineEvt};
use crate::history_ui::{HistoryWindow, WM_HISTORY_COPY, WM_HISTORY_INSERT};
use crate::overlay::{bind_app, Overlay, OverlayMode};
use crate::settings::{SettingsWindow, WM_SETTINGS_DOWNLOAD, WM_SETTINGS_HISTORY, WM_SETTINGS_SAVE};
use crate::tray::{
    Tray, ID_AUTOSTOP, ID_DICTATE, ID_DOWNLOAD_ALL, ID_FOLLOW, ID_HISTORY, ID_QUIT, ID_SETTINGS,
    ID_STARTUP, WM_TRAY,
};
use crate::winutil::{app_icon, apply_window_icons, wide, APP_NAME};
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, VK_ESCAPE, VK_SPACE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, KillTimer, LoadCursorW,
    PostQuitMessage, RegisterClassW, SetTimer, ShowWindow, TranslateMessage, CS_HREDRAW, CS_VREDRAW,
    CW_USEDEFAULT, IDC_ARROW, MSG, WM_APP, WM_COMMAND, WM_DESTROY, WM_HOTKEY, WM_RBUTTONUP,
    WM_TIMER, WNDCLASSW, WS_OVERLAPPED,
};

pub const WM_ENGINE: u32 = WM_APP + 2;
pub const WM_OVERLAY_DONE: u32 = WM_APP + 4;
pub const WM_OVERLAY_CANCEL: u32 = WM_APP + 5;
pub const WM_OVERLAY_LANG: u32 = WM_APP + 8;
pub const WM_OVERLAY_ANY: u32 = WM_APP + 9;
pub const WM_OVERLAY_MENU: u32 = WM_APP + 10;
pub const WM_OVERLAY_SCROLL: u32 = WM_APP + 11;
pub const WM_OVERLAY_SETTINGS: u32 = WM_APP + 12;
pub const WM_OVERLAY_HISTORY: u32 = WM_APP + 15;
pub const WM_OVERLAY_WRITE: u32 = WM_APP + 17;
pub const WM_OVERLAY_MOVED: u32 = WM_APP + 18;
pub static APP_HWND: AtomicIsize = AtomicIsize::new(0);

const HOTKEY_DICTATE: i32 = 1;
const HOTKEY_ESC: i32 = 2;
const TIMER_PUMP: usize = 1;
const CLASS: &str = "transcripticoHidden";

pub struct App {
    pub overlay: Overlay,
    tray: Tray,
    config: Config,
    cmd_tx: Sender<EngineCmd>,
    evt_rx: Receiver<EngineEvt>,
    audio_tx: Sender<Vec<f32>>,
    audio_rx: Receiver<Vec<f32>>,
    capture_running: Arc<AtomicBool>,
    _capture: Option<audio::Capture>,
    target: HWND,
    focus_key: Option<(HWND, HWND)>,
    follow_focus: bool,
    refocus_target: bool,
    dictating: bool,
    live: bool,
    ready: bool,
    last_commit_len: usize,
    pending_insert: String,
    session_text: String,
    settings_hwnd: HWND,
    history_hwnd: HWND,
    history_target: HWND,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--transcribe") {
        attach_console();
        let path = args
            .iter()
            .position(|a| a == "--transcribe")
            .and_then(|i| args.get(i + 1))
            .cloned();
        let lang = args
            .iter()
            .position(|a| a == "--lang")
            .and_then(|i| args.get(i + 1))
            .cloned()
            .unwrap_or_else(|| "auto".into());
        match path {
            Some(p) => match engine::transcribe_file(std::path::Path::new(&p), &lang) {
                Ok(text) => {
                    let log = std::env::temp_dir().join("transcriptico-last.txt");
                    let _ = std::fs::write(&log, &text);
                    println!("{text}");
                }
                Err(e) => {
                    let log = std::env::temp_dir().join("transcriptico-last.txt");
                    let _ = std::fs::write(&log, format!("error: {e}"));
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            },
            None => {
                eprintln!("usage: transcriptico --transcribe file.wav [--lang auto|en|...]");
                std::process::exit(2);
            }
        }
        return;
    }
    if args.iter().any(|a| a == "--download-models") {
        attach_console();
        download_cli(args.iter().any(|a| a == "--all"));
        return;
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mutex = CreateMutexW(
            std::ptr::null(),
            1,
            wide("Local\\transcripticoSingleton").as_ptr(),
        );
        if mutex.is_null() {
            return;
        }
        if windows_sys::Win32::Foundation::GetLastError()
            == windows_sys::Win32::Foundation::ERROR_ALREADY_EXISTS
        {
            return;
        }
    }

    run_gui();
}

fn run_gui() {
    let (cmd_tx, cmd_rx) = unbounded();
    let (evt_tx, evt_rx) = unbounded();
    let (audio_tx, audio_rx) = unbounded();
    spawn_engine(cmd_rx, evt_tx.clone());
    pump_audio(audio_rx.clone(), cmd_tx.clone());

    unsafe {
        let hinstance = GetModuleHandleW(std::ptr::null());
        Overlay::register(hinstance);
        SettingsWindow::register();
        HistoryWindow::register();
        register_hidden(hinstance);

        let hwnd = CreateWindowExW(
            0,
            wide(CLASS).as_ptr(),
            wide(APP_NAME).as_ptr(),
            WS_OVERLAPPED,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        );
        APP_HWND.store(hwnd as isize, Ordering::SeqCst);
        apply_window_icons(hwnd);

        let overlay = Overlay::create(hinstance);
        bind_app(hwnd, std::ptr::null_mut());

        let mut tray = Tray::new(hwnd);
        tray.add();

        let config = Config::load();
        apply_startup(config.start_with_windows);

        let app = Box::new(App {
            overlay,
            tray,
            config,
            cmd_tx: cmd_tx.clone(),
            evt_rx,
            audio_tx,
            audio_rx,
            capture_running: Arc::new(AtomicBool::new(false)),
            _capture: None,
            target: std::ptr::null_mut(),
            focus_key: None,
            follow_focus: false,
            refocus_target: false,
            dictating: false,
            live: false,
            ready: false,
            last_commit_len: 0,
            pending_insert: String::new(),
            session_text: String::new(),
            settings_hwnd: std::ptr::null_mut(),
            history_hwnd: std::ptr::null_mut(),
            history_target: std::ptr::null_mut(),
        });
        let app_ptr = Box::into_raw(app);
        bind_app(hwnd, app_ptr);
        // Keep overlay hwnd reachable; overlay is inside App.
        let _ = &mut (*app_ptr).overlay;

        RegisterHotKey(
            hwnd,
            HOTKEY_DICTATE,
            MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
            VK_SPACE as u32,
        );
        SetTimer(hwnd, TIMER_PUMP, 30, None);

        if needs_setup(&(*app_ptr).config) {
            (*app_ptr).overlay.state.status = "Preparing models…".into();
            (*app_ptr).overlay.show(OverlayMode::Setup);
        }
        let _ = cmd_tx.send(EngineCmd::Prepare);

        let mut msg = MSG {
            hwnd: std::ptr::null_mut(),
            message: 0,
            wParam: 0,
            lParam: 0,
            time: 0,
            pt: windows_sys::Win32::Foundation::POINT { x: 0, y: 0 },
        };
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        UnregisterHotKey(hwnd, HOTKEY_DICTATE);
        UnregisterHotKey(hwnd, HOTKEY_ESC);
        KillTimer(hwnd, TIMER_PUMP);
        (*app_ptr).tray.remove();
        let _ = cmd_tx.send(EngineCmd::Shutdown);
        drop(Box::from_raw(app_ptr));
        let _ = evt_tx;
        let _ = ShowWindow;
    }
}

fn pump_audio(audio_rx: Receiver<Vec<f32>>, cmd_tx: Sender<EngineCmd>) {
    std::thread::spawn(move || {
        while let Ok(chunk) = audio_rx.recv() {
            if cmd_tx.send(EngineCmd::Audio(chunk)).is_err() {
                break;
            }
        }
    });
}

unsafe fn register_hidden(hinstance: windows_sys::Win32::Foundation::HINSTANCE) {
    let class = wide(CLASS);
    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance,
        hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
        hIcon: app_icon(false),
        lpszClassName: class.as_ptr(),
        ..std::mem::zeroed()
    };
    RegisterClassW(&wc);
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
        hwnd,
        windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
    ) as *mut App;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let app = &mut *ptr;
    match msg {
        WM_HOTKEY => {
            match wparam as i32 {
                HOTKEY_DICTATE => toggle_dictate(app),
                HOTKEY_ESC => cancel_dictate(app),
                _ => {}
            }
            0
        }
        WM_TIMER => {
            follow_focused_box(app);
            pump_events(app);
            app.overlay.poll_copy_shortcut();
            0
        }
        WM_OVERLAY_DONE => {
            finish_dictate(app);
            0
        }
        WM_OVERLAY_CANCEL => {
            cancel_dictate(app);
            0
        }
        WM_OVERLAY_LANG => {
            change_language(app, wparam);
            0
        }
        WM_OVERLAY_ANY => {
            detect_any_language(app);
            0
        }
        WM_OVERLAY_MENU => {
            toggle_language_menu(app);
            0
        }
        WM_OVERLAY_SCROLL => {
            scroll_language_menu(app, wparam as i32);
            0
        }
        WM_OVERLAY_SETTINGS => {
            app.settings_hwnd = SettingsWindow::open(app.settings_hwnd, &app.config);
            0
        }
        WM_OVERLAY_HISTORY => {
            open_history(app);
            0
        }
        WM_OVERLAY_WRITE => {
            toggle_write(app);
            0
        }
        WM_OVERLAY_MOVED => {
            app.config.popup_x = Some(wparam as i32);
            app.config.popup_y = Some(lparam as i32);
            app.config.save();
            0
        }
        WM_HISTORY_COPY => {
            copy_history(app, wparam as HWND);
            0
        }
        WM_HISTORY_INSERT => {
            insert_history(app, wparam as HWND);
            0
        }
        WM_TRAY => {
            if lparam as u32 == WM_RBUTTONUP || lparam as u32 == 0x007B {
                app.tray.popup(
                    &app.config.preferred_label(),
                    app.config.auto_stop,
                    app.config.start_with_windows,
                    app.config.follow_focus,
                );
            } else if lparam as u32 == 0x0202 || lparam as u32 == 0x0203 {
                toggle_dictate(app);
            }
            0
        }
        WM_COMMAND => {
            handle_command(app, (wparam as u32 & 0xFFFF) as u16);
            0
        }
        WM_SETTINGS_SAVE => {
            save_settings(app, wparam as HWND);
            0
        }
        WM_SETTINGS_DOWNLOAD => {
            download_checked(app, wparam as HWND);
            0
        }
        WM_SETTINGS_HISTORY => {
            open_history(app);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn handle_command(app: &mut App, id: u16) {
    match id {
        ID_DICTATE => toggle_dictate(app),
        ID_SETTINGS => {
            app.settings_hwnd = SettingsWindow::open(app.settings_hwnd, &app.config);
        }
        ID_HISTORY => open_history(app),
        ID_DOWNLOAD_ALL => {
            app.overlay.state.status = "Downloading all language packs…".into();
            app.overlay.show(OverlayMode::Setup);
            let _ = app.cmd_tx.send(EngineCmd::DownloadAll);
        }
        ID_AUTOSTOP => {
            app.config.auto_stop = !app.config.auto_stop;
            app.config.save();
        }
        ID_STARTUP => {
            app.config.start_with_windows = !app.config.start_with_windows;
            app.config.save();
            apply_startup(app.config.start_with_windows);
        }
        ID_FOLLOW => {
            app.config.follow_focus = !app.config.follow_focus;
            app.config.save();
        }
        ID_QUIT => unsafe {
            PostQuitMessage(0);
        },
        _ => {}
    }
}

fn toggle_dictate(app: &mut App) {
    if app.dictating {
        finish_dictate(app);
    } else {
        start_session(app);
    }
}

fn session_source(app: &App) -> crate::config::AudioSource {
    if app.config.write {
        app.config.dictate_source
    } else {
        app.config.listen_source
    }
}

fn listening_status(app: &App) -> String {
    if !app.config.write
        && app.config.listen_source.desktop_on()
        && !app.config.listen_source.mic_on()
    {
        "Listening to PC audio…".into()
    } else {
        "Listening…".into()
    }
}

fn apply_writing_runtime(app: &mut App) {
    let write = app.config.write;
    app.live = !write;
    app.overlay.state.live = !write;
    app.overlay.state.write = write;
    if write {
        if app.target.is_null() {
            app.target = inject::remember_target();
            app.focus_key = inject::focused_target();
        }
        app.follow_focus = app.config.follow_focus;
        app.refocus_target = app.config.refocus_target && !app.follow_focus;
    } else {
        app.follow_focus = false;
        app.refocus_target = false;
    }
    app.overlay.state.follow_focus = app.follow_focus;
    app.overlay.state.status = listening_status(app);
    let _ = app.cmd_tx.send(EngineCmd::SetAutoStop(write && app.config.auto_stop));
    let _ = app.cmd_tx.send(EngineCmd::SetFollowFocus(app.follow_focus));
}

fn restart_capture(app: &mut App) -> Result<(), String> {
    app.capture_running.store(false, Ordering::SeqCst);
    app._capture = None;
    app.capture_running.store(true, Ordering::SeqCst);
    match start_capture(
        session_source(app),
        app.audio_tx.clone(),
        app.capture_running.clone(),
    ) {
        Ok(cap) => {
            app._capture = Some(cap);
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn stop_session_error(app: &mut App, error: String) {
    app.capture_running.store(false, Ordering::SeqCst);
    app._capture = None;
    app.dictating = false;
    app.live = false;
    app.overlay.state.live = false;
    unsafe {
        UnregisterHotKey(APP_HWND.load(Ordering::SeqCst) as HWND, HOTKEY_ESC);
    }
    app.overlay.state.status = error;
    app.overlay.show(OverlayMode::Error);
}

fn toggle_write(app: &mut App) {
    if !app.dictating {
        return;
    }
    app.config.write = !app.config.write;
    app.config.save();
    apply_writing_runtime(app);
    if app.config.write {
        // Later writing starts from new speech. Do not dump the earlier captions.
        app.pending_insert.clear();
        app.last_commit_len = 0;
    }
    app.overlay.refresh();
    if let Err(e) = restart_capture(app) {
        stop_session_error(app, e);
    }
}

fn start_session(app: &mut App) {
    if !app.ready {
        app.overlay.state.status = "Still preparing models…".into();
        app.overlay.show(OverlayMode::Setup);
        let _ = app.cmd_tx.send(EngineCmd::Prepare);
        return;
    }
    let write = app.config.write;
    app.live = !write;
    app.overlay.state.live = !write;
    app.overlay.state.write = write;
    if write {
        app.target = inject::remember_target();
        app.follow_focus = app.config.follow_focus;
        app.refocus_target = app.config.refocus_target && !app.follow_focus;
        app.focus_key = inject::focused_target();
    } else {
        app.target = std::ptr::null_mut();
        app.follow_focus = false;
        app.refocus_target = false;
        app.focus_key = None;
    }
    app.dictating = true;
    app.last_commit_len = 0;
    app.pending_insert.clear();
    app.session_text.clear();
    app.overlay.state.status = listening_status(app);
    app.overlay.state.transcript.clear();
    app.overlay.state.language = app.config.preferred_label();
    app.overlay.state.language_code.clear();
    app.overlay.state.languages = dictation_languages(&app.config);
    app.overlay.state.detect_any = false;
    app.overlay.state.lang_menu_open = false;
    app.overlay.state.lang_menu_scroll = 0;
    app.overlay.state.follow_focus = app.follow_focus;
    app.overlay.state.progress = None;
    app.overlay.show(OverlayMode::Listening);
    unsafe {
        RegisterHotKey(
            APP_HWND.load(Ordering::SeqCst) as HWND,
            HOTKEY_ESC,
            MOD_NOREPEAT,
            VK_ESCAPE as u32,
        );
    }
    app.capture_running.store(true, Ordering::SeqCst);
    match start_capture(
        session_source(app),
        app.audio_tx.clone(),
        app.capture_running.clone(),
    ) {
        Ok(cap) => app._capture = Some(cap),
        Err(e) => {
            stop_session_error(app, e);
            return;
        }
    }
    let _ = app.cmd_tx.send(EngineCmd::Start {
        preferred: app.config.preferred_languages.clone(),
        auto_stop: if write { app.config.auto_stop } else { false },
        silence_seconds: app.config.silence_seconds,
        follow_focus: app.follow_focus,
    });
}

fn follow_focused_box(app: &mut App) {
    if !app.dictating || app.live {
        return;
    }
    // With return-to-original on, typing stays in the first box.
    if !app.follow_focus && app.refocus_target {
        return;
    }
    let Some(next) = inject::focused_target() else {
        return;
    };
    if app.focus_key == Some(next) {
        return;
    }
    app.focus_key = Some(next);
    app.target = next.0;
    if app.follow_focus {
        remember_history(app, "");
        app.pending_insert.clear();
        app.session_text.clear();
        app.overlay.state.transcript.clear();
        app.overlay.refresh();
        let _ = app.cmd_tx.send(EngineCmd::NewFocus);
        return;
    }
    // Neither option: keep the whole sentence and write it into the new box too.
    app.pending_insert.clear();
    if !app.session_text.is_empty() {
        inject::type_text(&app.session_text);
        app.pending_insert = app.session_text.clone();
        app.last_commit_len = app.pending_insert.len();
    }
}

fn dictation_languages(config: &Config) -> Vec<(String, String)> {
    let codes = if config.preferred_languages.is_empty() {
        models::downloaded_languages()
    } else {
        config.preferred_languages.clone()
    };
    codes
        .into_iter()
        .map(|code| {
            let name = models::language_name(&code);
            (code, name)
        })
        .collect()
}

fn change_language(app: &mut App, index: usize) {
    if !app.dictating {
        return;
    }
    let Some((code, name)) = app.overlay.state.languages.get(index).cloned() else {
        return;
    };
    app.overlay.state.lang_menu_open = false;
    app.overlay.state.lang_menu_scroll = 0;
    if app.overlay.state.language_code == code && !app.overlay.state.detect_any {
        app.overlay.relayout();
        app.overlay.refresh();
        return;
    }
    app.overlay.state.detect_any = false;
    app.overlay.state.language = name;
    app.overlay.state.language_code = code.clone();
    app.overlay.state.status = "Switching language…".into();
    app.overlay.relayout();
    app.overlay.refresh();
    let _ = app.cmd_tx.send(EngineCmd::SetLanguage(code));
}

fn detect_any_language(app: &mut App) {
    if !app.dictating {
        return;
    }
    app.overlay.state.lang_menu_open = false;
    app.overlay.state.lang_menu_scroll = 0;
    app.overlay.state.detect_any = true;
    app.overlay.state.status = "Detecting any language…".into();
    app.overlay.relayout();
    app.overlay.refresh();
    let _ = app.cmd_tx.send(EngineCmd::DetectAny);
}

fn toggle_language_menu(app: &mut App) {
    if !app.dictating {
        return;
    }
    app.overlay.state.lang_menu_open = !app.overlay.state.lang_menu_open;
    if !app.overlay.state.lang_menu_open {
        app.overlay.state.lang_menu_scroll = 0;
    }
    app.overlay.relayout();
    app.overlay.refresh();
}

fn scroll_language_menu(app: &mut App, delta: i32) {
    if !app.dictating || !app.overlay.state.lang_menu_open {
        return;
    }
    let step = if delta > 0 { -1 } else { 1 };
    let hidden = app.overlay.state.languages.len().saturating_sub(1);
    let max_scroll = ((hidden as i32 + 2) / 3 - 5).max(0);
    app.overlay.state.lang_menu_scroll =
        (app.overlay.state.lang_menu_scroll + step).clamp(0, max_scroll);
    app.overlay.refresh();
}

fn finish_dictate(app: &mut App) {
    if !app.dictating {
        if app.overlay.state.mode != OverlayMode::Hidden {
            app.overlay.hide();
        }
        return;
    }
    app.capture_running.store(false, Ordering::SeqCst);
    app._capture = None;
    let _ = app.cmd_tx.send(EngineCmd::Stop);
}

fn cancel_dictate(app: &mut App) {
    remember_history(app, "");
    app.capture_running.store(false, Ordering::SeqCst);
    app._capture = None;
    app.dictating = false;
    app.live = false;
    app.overlay.state.live = false;
    let _ = app.cmd_tx.send(EngineCmd::Cancel);
    unsafe {
        UnregisterHotKey(APP_HWND.load(Ordering::SeqCst) as HWND, HOTKEY_ESC);
    }
    app.overlay.hide();
}

fn pump_events(app: &mut App) {
    while let Ok(evt) = app.evt_rx.try_recv() {
        match evt {
            EngineEvt::Ready => {
                app.ready = true;
                SettingsWindow::refresh_status(app.settings_hwnd);
                if SettingsWindow::is_open(app.settings_hwnd) {
                    SettingsWindow::set_status(app.settings_hwnd, "Language packs are up to date.");
                }
                if app.overlay.state.mode == OverlayMode::Setup && !app.dictating {
                    app.overlay.hide();
                }
            }
            EngineEvt::Status(s) => {
                if SettingsWindow::is_open(app.settings_hwnd) {
                    SettingsWindow::set_status(app.settings_hwnd, &s);
                }
                app.overlay.state.status = s;
                if matches!(
                    app.overlay.state.mode,
                    OverlayMode::Setup | OverlayMode::Listening | OverlayMode::Error
                ) {
                    app.overlay.refresh();
                }
            }
            EngineEvt::Download { label, got, total } => {
                let progress = match total {
                    Some(t) => format!(
                        "Downloading {label}: {:.1} / {:.1} MB",
                        got as f32 / 1e6,
                        t as f32 / 1e6
                    ),
                    None => format!("Downloading {label}: {:.1} MB", got as f32 / 1e6),
                };
                if SettingsWindow::is_open(app.settings_hwnd) {
                    SettingsWindow::set_status(app.settings_hwnd, &progress);
                }
                app.overlay.state.status = format!("Downloading {label}");
                app.overlay.state.progress = total.map(|t| got as f32 / t.max(1) as f32);
                app.overlay.state.transcript = match total {
                    Some(t) => format!("{:.1} / {:.1} MB", got as f32 / 1e6, t as f32 / 1e6),
                    None => format!("{:.1} MB", got as f32 / 1e6),
                };
                if !SettingsWindow::is_open(app.settings_hwnd) {
                    app.overlay.show(OverlayMode::Setup);
                }
            }
            EngineEvt::Level(v) => {
                if app.dictating {
                    app.overlay.state.level = v;
                    app.overlay.refresh();
                }
            }
            EngineEvt::Partial(text) => {
                app.overlay.state.transcript = text;
                app.overlay.refresh();
            }
            EngineEvt::Commit(piece) => {
                if !piece.is_empty() {
                    if app.live {
                        app.session_text.push_str(&piece);
                    } else {
                        follow_focused_box(app);
                        if app.refocus_target || inject::foreground_is_ours() {
                            inject::restore_target(app.target);
                        }
                        inject::type_text(&piece);
                        app.pending_insert.push_str(&piece);
                        app.session_text.push_str(&piece);
                        app.last_commit_len = app.pending_insert.len();
                    }
                }
            }
            EngineEvt::ReplaceAll { text } => {
                if app.live {
                    app.session_text = text;
                } else {
                    follow_focused_box(app);
                    if app.refocus_target || inject::foreground_is_ours() {
                        inject::restore_target(app.target);
                    }
                    inject::delete_inserted(&app.pending_insert);
                    if !text.is_empty() {
                        inject::type_text(&text);
                    }
                    app.pending_insert = text.clone();
                    app.session_text = text;
                    app.last_commit_len = app.pending_insert.len();
                }
            }
            EngineEvt::Language { code, name } => {
                app.overlay.state.language = name;
                app.overlay.state.language_code = code;
                app.overlay.refresh();
            }
            EngineEvt::Finished { text } => {
                app.capture_running.store(false, Ordering::SeqCst);
                app._capture = None;
                unsafe {
                    UnregisterHotKey(APP_HWND.load(Ordering::SeqCst) as HWND, HOTKEY_ESC);
                }
                // Insert anything that never arrived as a live commit.
                // Follow mode types only the current box, so never replay the whole session.
                if !app.live && app.pending_insert.trim().is_empty() && !text.trim().is_empty() {
                    follow_focused_box(app);
                    if app.refocus_target || inject::foreground_is_ours() {
                        inject::restore_target(app.target);
                    }
                    inject::type_text(text.trim());
                    app.session_text = text.trim().to_string();
                }
                remember_history(app, text.trim());
                app.dictating = false;
                app.live = false;
                app.overlay.state.live = false;
                app.overlay.hide();
            }
            EngineEvt::Cancelled => {
                remember_history(app, "");
                app.dictating = false;
                app.live = false;
                app.overlay.state.live = false;
                app.overlay.hide();
            }
            EngineEvt::Error(e) => {
                remember_history(app, "");
                app.capture_running.store(false, Ordering::SeqCst);
                app._capture = None;
                app.dictating = false;
                app.live = false;
                app.overlay.state.live = false;
                if SettingsWindow::is_open(app.settings_hwnd) {
                    SettingsWindow::set_status(app.settings_hwnd, &e);
                }
                app.overlay.state.status = e;
                app.overlay.show(OverlayMode::Error);
            }
        }
    }
}

fn needs_setup(config: &Config) -> bool {
    if !models::shared_ready() {
        return true;
    }
    let langs = if config.preferred_languages.is_empty() {
        vec!["en".to_string()]
    } else {
        config.preferred_languages.clone()
    };
    models::packs_for_langs(&langs)
        .iter()
        .any(|pack| !models::pack_ready(pack))
}

fn save_settings(app: &mut App, hwnd: HWND) {
    if !SettingsWindow::is_open(hwnd) {
        return;
    }
    let mut cfg = SettingsWindow::read_config(hwnd, &app.config);
    if cfg.preferred_languages.is_empty() {
        SettingsWindow::set_status(hwnd, "Check at least one language.");
        return;
    }
    cfg.normalize();
    cfg.save();
    apply_startup(cfg.start_with_windows);
    let missing: Vec<String> = models::packs_for_langs(&cfg.preferred_languages)
        .into_iter()
        .filter(|pack| !models::pack_ready(pack))
        .collect();
    app.config = cfg;
    app.settings_hwnd = hwnd;
    if missing.is_empty() {
        SettingsWindow::set_status(
            hwnd,
            &format!(
                "Saved. Detecting among {}. Silence wait: {:.0}s.{}",
                app.config.preferred_label(),
                app.config.silence_seconds,
                if app.config.follow_focus {
                    " New speech follows each text box."
                } else {
                    ""
                }
            ),
        );
        if !app.ready {
            let _ = app.cmd_tx.send(EngineCmd::Prepare);
        }
    } else {
        SettingsWindow::set_status(
            hwnd,
            &format!(
                "Saved. Downloading {} new language pack{}…",
                missing.len(),
                if missing.len() == 1 { "" } else { "s" }
            ),
        );
        let _ = app.cmd_tx.send(EngineCmd::DownloadPacks(missing));
    }
}

fn download_checked(app: &mut App, hwnd: HWND) {
    if !SettingsWindow::is_open(hwnd) {
        return;
    }
    app.settings_hwnd = hwnd;
    let packs = SettingsWindow::checked_packs(hwnd);
    if packs.is_empty() {
        SettingsWindow::set_status(hwnd, "Check at least one language to download.");
        return;
    }
    SettingsWindow::set_status(hwnd, "Downloading checked language packs…");
    let _ = app.cmd_tx.send(EngineCmd::DownloadPacks(packs));
}

fn apply_startup(enable: bool) {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY_CURRENT_USER, KEY_SET_VALUE,
        REG_SZ,
    };
    unsafe {
        let mut hkey = std::ptr::null_mut();
        let path = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        if RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) != 0 {
            return;
        }
        let name = wide(APP_NAME);
        let old_name = wide("TinyDictation");
        let _ = RegDeleteValueW(hkey, old_name.as_ptr());
        if enable {
            if let Ok(exe) = std::env::current_exe() {
                let value = wide(&exe.to_string_lossy());
                let bytes = std::slice::from_raw_parts(
                    value.as_ptr() as *const u8,
                    value.len() * 2,
                );
                let _ = RegSetValueExW(
                    hkey,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    bytes.as_ptr(),
                    bytes.len() as u32,
                );
            }
        } else {
            let _ = RegDeleteValueW(hkey, name.as_ptr());
        }
        RegCloseKey(hkey);
    }
}

fn live_transcript(app: &App) -> String {
    let shown = app.overlay.state.transcript.trim();
    if !shown.is_empty() {
        return shown.to_string();
    }
    app.session_text.trim().to_string()
}

fn remember_history(app: &mut App, extra: &str) {
    if !app.config.save_history || app.overlay.state.mode == OverlayMode::Setup {
        return;
    }
    let extra = extra.trim();
    let live = live_transcript(app);
    let text = if extra.len() >= live.len() && !extra.is_empty() {
        extra
    } else {
        live.as_str()
    };
    if text.is_empty() {
        return;
    }
    history::push(text);
    HistoryWindow::reload(app.history_hwnd);
}

fn open_history(app: &mut App) {
    if app.dictating {
        app.history_target = app.target;
    } else if let Some((foreground, _)) = inject::focused_target() {
        app.history_target = foreground;
    } else if !inject::foreground_is_ours() {
        app.history_target = inject::remember_target();
    }
    app.history_hwnd = HistoryWindow::open(app.history_hwnd);
}

fn copy_history(app: &mut App, hwnd: HWND) {
    let Some(text) = HistoryWindow::selected_text(hwnd) else {
        HistoryWindow::set_status(hwnd, "Select a saved dictation first.");
        return;
    };
    if overlay::copy_text(hwnd, &text) {
        HistoryWindow::set_status(hwnd, "Copied.");
    } else {
        HistoryWindow::set_status(hwnd, "Could not copy that text.");
    }
    let _ = app;
}

fn insert_history(app: &mut App, hwnd: HWND) {
    let Some(text) = HistoryWindow::selected_text(hwnd) else {
        HistoryWindow::set_status(hwnd, "Select a saved dictation first.");
        return;
    };
    let target = if app.dictating && !app.target.is_null() {
        app.target
    } else {
        app.history_target
    };
    if target.is_null() {
        HistoryWindow::set_status(hwnd, "Click a text box first, then insert.");
        return;
    }
    inject::restore_target(target);
    inject::type_text(&text);
    HistoryWindow::set_status(hwnd, "Inserted into the last text box.");
}

fn attach_console() {
    unsafe {
        const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
        if windows_sys::Win32::System::Console::AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            windows_sys::Win32::System::Console::AllocConsole();
        }
    }
}

fn download_cli(all: bool) {
    println!("Downloading TinyASR models into {}", models::models_dir().display());
    let files: Vec<String> = if all {
        models::SHARED_FILES
            .iter()
            .map(|s| s.to_string())
            .chain(models::PACKS.iter().map(|p| format!("{p}.tzf.gz")))
            .collect()
    } else {
        let mut v: Vec<String> = models::SHARED_FILES.iter().map(|s| s.to_string()).collect();
        v.push(format!("{}.tzf.gz", models::default_pack_for_ui()));
        v
    };
    for file in files {
        print!("  {file} ... ");
        match models::download_and_unpack(&file, |_, _| {}) {
            Ok(p) => println!("ok ({})", p.display()),
            Err(e) => {
                println!("FAILED: {e}");
                std::process::exit(1);
            }
        }
    }
}

#[allow(dead_code)]
static _KEEP: Mutex<()> = Mutex::new(());
