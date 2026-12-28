mod audio;
mod clipboard;
mod config;
mod engine;
mod history;
mod hotkey;
mod inject;
mod models;
mod startup;
mod theme;
mod rtl;
mod tray;
mod ui;
mod wav;
mod x11win;

use crate::audio::start_capture;
use crate::config::Config;
use crate::engine::{spawn as spawn_engine, EngineCmd, EngineEvt};
use crate::hotkey::{spawn as spawn_hotkey, HotkeyEvt};
use crate::inject::Target;
use crate::tray::{refresh as refresh_tray, AppTray, TrayCmd};
use crate::ui::{OverlayMode, OverlayState, TranscripticoApp};
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct App {
    pub overlay: OverlayState,
    pub config: Config,
    cmd_tx: Sender<EngineCmd>,
    evt_rx: Receiver<EngineEvt>,
    audio_tx: Sender<Vec<f32>>,
    capture_running: Arc<AtomicBool>,
    capture: Option<audio::Capture>,
    target: Target,
    focus_key: Option<Target>,
    pending_focus: Option<Target>,
    pending_focus_at: Instant,
    follow_focus: bool,
    refocus_target: bool,
    pub dictating: bool,
    pub live: bool,
    ready: bool,
    last_commit_len: usize,
    pending_insert: String,
    session_text: String,
    pub settings_open: bool,
    pub history_open: bool,
    history_target: Target,
    pub settings_status: String,
    tray: Option<ksni::blocking::Handle<tray::AppTray>>,
    ui_tx: Sender<UiCmd>,
    ui_rx: Receiver<UiCmd>,
    hotkey_rx: Receiver<HotkeyEvt>,
    tray_rx: Receiver<TrayCmd>,
    pub hover: bool,
    pub copied: bool,
    pub text_scroll: f32,
    pub stick_bottom: bool,
    pub sel_anchor: Option<usize>,
    pub sel_caret: Option<usize>,
    pub selecting: bool,
    pub overlay_placed: bool,
    pub overlay_place_applied: bool,
    pub settings: ui::SettingsState,
    pub history: ui::HistoryState,
    pub quit: bool,
}

#[derive(Clone, Debug)]
pub enum UiCmd {
    Toggle,
    Finish,
    Cancel,
    Lang(usize),
    DetectAny,
    ToggleMenu,
    ScrollMenu(i32),
    Settings,
    History,
    ToggleWrite,
    SaveSettings,
    DownloadChecked,
    HistoryCopy,
    HistoryInsert,
    HistoryDelete,
    HistoryClear,
}

fn prefer_x11_backend() {
    if std::env::var_os("DISPLAY").is_none() {
        return;
    }
    // XWayland keeps the borderless overlay above other windows on GNOME.
    std::env::set_var("WINIT_UNIX_BACKEND", "x11");
    std::env::remove_var("WAYLAND_DISPLAY");
    std::env::remove_var("WAYLAND_SOCKET");
}

fn main() {
    prefer_x11_backend();
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--transcribe") {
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
        download_cli(args.iter().any(|a| a == "--all"));
        return;
    }

    if already_running() {
        return;
    }

    startup::install_desktop_file();
    startup::install_icon();
    run_gui();
}

fn already_running() -> bool {
    let path = config::runtime_dir().join("transcriptico.sock");
    if UnixStream::connect(&path).is_ok() {
        return true;
    }
    let _ = std::fs::remove_file(&path);
    match UnixListener::bind(&path) {
        Ok(listener) => {
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    drop(stream);
                }
            });
            false
        }
        Err(_) => true,
    }
}

fn run_gui() {
    let (cmd_tx, cmd_rx) = unbounded();
    let (evt_tx, evt_rx) = unbounded();
    let (audio_tx, audio_rx) = unbounded();
    let (ui_tx, ui_rx) = unbounded();
    let (hotkey_tx, hotkey_rx) = unbounded();
    let (tray_tx, tray_rx) = unbounded();
    spawn_engine(cmd_rx, evt_tx);
    pump_audio(audio_rx, cmd_tx.clone());
    spawn_hotkey(hotkey_tx);
    let tray = AppTray::spawn(tray_tx);

    let config = Config::load();
    startup::apply_startup(config.start_with_windows);
    let settings = ui::SettingsState::from_config(&config);
    let history = ui::HistoryState::load();
    let overlay_placed = config.popup_x.is_some() && config.popup_y.is_some();

    let mut app = App {
        overlay: OverlayState::new(),
        config,
        cmd_tx: cmd_tx.clone(),
        evt_rx,
        audio_tx,
        capture_running: Arc::new(AtomicBool::new(false)),
        capture: None,
        target: Target::empty(),
        focus_key: None,
        pending_focus: None,
        pending_focus_at: Instant::now(),
        follow_focus: false,
        refocus_target: false,
        dictating: false,
        live: false,
        ready: false,
        last_commit_len: 0,
        pending_insert: String::new(),
        session_text: String::new(),
        settings_open: false,
        history_open: false,
        history_target: Target::empty(),
        settings_status: String::new(),
        tray,
        ui_tx,
        ui_rx,
        hotkey_rx,
        tray_rx,
        hover: false,
        copied: false,
        text_scroll: 0.0,
        stick_bottom: true,
        sel_anchor: None,
        sel_caret: None,
        selecting: false,
        overlay_placed,
        overlay_place_applied: false,
        settings,
        history,
        quit: false,
    };

    if needs_setup(&app.config) {
        app.overlay.status = "Preparing models…".into();
        app.overlay.show(OverlayMode::Setup);
    }
    let _ = cmd_tx.send(EngineCmd::Prepare);

    let native = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("transcriptico")
            .with_app_id(startup::APP_ID)
            .with_decorations(false)
            .with_transparent(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_active(false)
            .with_inner_size([440.0, 92.0])
            .with_visible(app.overlay.mode != OverlayMode::Hidden),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "transcriptico",
        native,
        Box::new(move |cc| {
            ui::install_fonts(&cc.egui_ctx);
            Ok(Box::new(TranscripticoApp {
                app,
                window_shown: true,
            }))
        }),
    );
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

impl App {
    pub fn tick(&mut self) {
        while let Ok(evt) = self.hotkey_rx.try_recv() {
            match evt {
                HotkeyEvt::Toggle => self.toggle_dictate(),
                HotkeyEvt::Escape => {
                    if self.dictating {
                        self.cancel_dictate();
                    }
                }
            }
        }
        while let Ok(cmd) = self.tray_rx.try_recv() {
            self.handle_tray(cmd);
        }
        while let Ok(cmd) = self.ui_rx.try_recv() {
            self.handle_ui(cmd);
        }
        self.follow_focused_box();
        if self.dictating && !self.live && !self.settings_open && !self.history_open {
            inject::keep_target_focused(&self.target);
        }
        self.pump_events();
        crate::hotkey::set_dictating(self.dictating);
        if let Some(tray) = &self.tray {
            let languages = self.config.preferred_label();
            refresh_tray(
                tray,
                &languages,
                self.config.auto_stop,
                self.config.start_with_windows,
                self.config.follow_focus,
            );
        }
    }

    fn handle_tray(&mut self, cmd: TrayCmd) {
        match cmd {
            TrayCmd::Dictate => self.toggle_dictate(),
            TrayCmd::Settings => self.open_settings(),
            TrayCmd::History => self.open_history(),
            TrayCmd::DownloadAll => {
                self.overlay.status = "Downloading all language packs…".into();
                self.overlay.show(OverlayMode::Setup);
                let _ = self.cmd_tx.send(EngineCmd::DownloadAll);
            }
            TrayCmd::ToggleAutoStop => {
                self.config.auto_stop = !self.config.auto_stop;
                self.config.save();
            }
            TrayCmd::ToggleStartup => {
                self.config.start_with_windows = !self.config.start_with_windows;
                self.config.save();
                startup::apply_startup(self.config.start_with_windows);
            }
            TrayCmd::ToggleFollow => {
                self.config.follow_focus = !self.config.follow_focus;
                self.config.save();
            }
            TrayCmd::Quit => self.quit = true,
        }
    }

    fn handle_ui(&mut self, cmd: UiCmd) {
        match cmd {
            UiCmd::Toggle => self.toggle_dictate(),
            UiCmd::Finish => self.finish_dictate(),
            UiCmd::Cancel => self.cancel_dictate(),
            UiCmd::Lang(i) => self.change_language(i),
            UiCmd::DetectAny => self.detect_any_language(),
            UiCmd::ToggleMenu => self.toggle_language_menu(),
            UiCmd::ScrollMenu(delta) => self.scroll_language_menu(delta),
            UiCmd::Settings => self.open_settings(),
            UiCmd::History => self.open_history(),
            UiCmd::ToggleWrite => self.toggle_write(),
            UiCmd::SaveSettings => self.save_settings(),
            UiCmd::DownloadChecked => self.download_checked(),
            UiCmd::HistoryCopy => self.copy_history(),
            UiCmd::HistoryInsert => self.insert_history(),
            UiCmd::HistoryDelete => self.history.delete_selected(),
            UiCmd::HistoryClear => self.history.clear(),
        }
    }

    fn toggle_dictate(&mut self) {
        if self.dictating {
            self.finish_dictate();
        } else {
            self.start_session();
        }
    }

    fn session_source(&self) -> crate::config::AudioSource {
        if self.config.write {
            self.config.dictate_source
        } else {
            self.config.listen_source
        }
    }

    fn listening_status(&self) -> String {
        if !self.config.write
            && self.config.listen_source.desktop_on()
            && !self.config.listen_source.mic_on()
        {
            "Listening to PC audio…".into()
        } else {
            "Listening…".into()
        }
    }

    fn apply_writing_runtime(&mut self) {
        let write = self.config.write;
        self.live = !write;
        self.overlay.live = !write;
        self.overlay.write = write;
        if write {
            if self.target.id.is_empty() {
                self.target = inject::remember_target();
                self.focus_key = inject::focused_target();
            }
            self.follow_focus = self.config.follow_focus;
            self.refocus_target = self.config.refocus_target && !self.follow_focus;
        } else {
            self.follow_focus = false;
            self.refocus_target = false;
        }
        self.overlay.follow_focus = self.follow_focus;
        self.overlay.status = self.listening_status();
        let _ = self
            .cmd_tx
            .send(EngineCmd::SetAutoStop(write && self.config.auto_stop));
        let _ = self.cmd_tx.send(EngineCmd::SetFollowFocus(self.follow_focus));
    }

    fn restart_capture(&mut self) -> Result<(), String> {
        self.capture_running.store(false, Ordering::SeqCst);
        self.capture = None;
        self.capture_running.store(true, Ordering::SeqCst);
        match start_capture(
            self.session_source(),
            self.audio_tx.clone(),
            self.capture_running.clone(),
        ) {
            Ok(cap) => {
                self.capture = Some(cap);
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    fn stop_session_error(&mut self, error: String) {
        self.capture_running.store(false, Ordering::SeqCst);
        self.capture = None;
        self.dictating = false;
        self.live = false;
        self.overlay.live = false;
        self.overlay.status = error;
        self.overlay.show(OverlayMode::Error);
    }

    fn toggle_write(&mut self) {
        if !self.dictating {
            return;
        }
        self.config.write = !self.config.write;
        self.config.save();
        if self.config.write {
            if let Err(e) = inject::ensure_keyboard() {
                self.config.write = false;
                self.config.save();
                self.overlay.status = e;
                return;
            }
            // Later writing starts from new speech. Do not dump the earlier captions.
            self.pending_insert.clear();
            self.last_commit_len = 0;
        }
        self.apply_writing_runtime();
        if let Err(e) = self.restart_capture() {
            self.stop_session_error(e);
        }
    }

    fn start_session(&mut self) {
        if !self.ready {
            self.settings_open = false;
            self.history_open = false;
            self.overlay.status = "Still preparing models…".into();
            self.overlay.show(OverlayMode::Setup);
            let _ = self.cmd_tx.send(EngineCmd::Prepare);
            return;
        }
        let write = self.config.write;
        self.live = !write;
        self.overlay.live = !write;
        self.overlay.write = write;
        if write {
            self.target = inject::remember_target();
            self.follow_focus = self.config.follow_focus;
            self.refocus_target = self.config.refocus_target && !self.follow_focus;
            self.focus_key = inject::focused_target();
        } else {
            self.target = Target::empty();
            self.follow_focus = false;
            self.refocus_target = false;
            self.focus_key = None;
        }
        self.pending_focus = None;
        self.dictating = true;
        self.last_commit_len = 0;
        self.pending_insert.clear();
        self.session_text.clear();
        self.settings_open = false;
        self.history_open = false;
        self.overlay.status = self.listening_status();
        self.overlay.transcript.clear();
        self.overlay.language = self.config.preferred_label();
        self.overlay.language_code.clear();
        self.overlay.languages = dictation_languages(&self.config);
        self.overlay.detect_any = false;
        self.overlay.lang_menu_open = false;
        self.overlay.lang_menu_scroll = 0;
        self.overlay.follow_focus = self.follow_focus;
        self.overlay.progress = None;
        self.copied = false;
        self.stick_bottom = true;
        self.sel_anchor = None;
        self.sel_caret = None;
        self.overlay.show(OverlayMode::Listening);
        if write {
            if let Err(e) = inject::ensure_keyboard() {
                self.dictating = false;
                self.live = false;
                self.overlay.live = false;
                self.overlay.status = e;
                self.overlay.show(OverlayMode::Error);
                return;
            }
        }
        self.capture_running.store(true, Ordering::SeqCst);
        match start_capture(
            self.session_source(),
            self.audio_tx.clone(),
            self.capture_running.clone(),
        ) {
            Ok(cap) => self.capture = Some(cap),
            Err(e) => {
                self.stop_session_error(e);
                return;
            }
        }
        let _ = self.cmd_tx.send(EngineCmd::Start {
            preferred: self.config.preferred_languages.clone(),
            auto_stop: if write { self.config.auto_stop } else { false },
            silence_seconds: self.config.silence_seconds,
            follow_focus: self.follow_focus,
        });
    }

    fn follow_focused_box(&mut self) {
        if !self.dictating || self.live {
            return;
        }
        if !self.follow_focus && self.refocus_target {
            return;
        }
        let Some(next) = inject::focused_target() else {
            return;
        };
        if self
            .focus_key
            .as_ref()
            .is_some_and(|current| current.same_field(&next))
        {
            self.pending_focus = None;
            return;
        }
        if self.focus_key.is_none() {
            let already_here = self.target.same_field(&next);
            self.focus_key = Some(next.clone());
            self.target = next.clone();
            if already_here || self.session_text.is_empty() {
                return;
            }
        } else {
            let same_pending = self
                .pending_focus
                .as_ref()
                .is_some_and(|pending| pending.same_field(&next));
            if !same_pending {
                self.pending_focus = Some(next);
                self.pending_focus_at = Instant::now();
                return;
            }
            if self.pending_focus_at.elapsed() < Duration::from_millis(280) {
                return;
            }
            self.pending_focus = None;
        }
        self.focus_key = Some(next.clone());
        self.target = next;
        if self.follow_focus {
            self.remember_history("");
            self.pending_insert.clear();
            self.session_text.clear();
            self.overlay.transcript.clear();
            let _ = self.cmd_tx.send(EngineCmd::NewFocus);
            return;
        }
        self.pending_insert.clear();
        if !self.session_text.is_empty() {
            inject::type_text(&self.session_text);
            self.pending_insert = self.session_text.clone();
            self.last_commit_len = self.pending_insert.len();
        }
    }

    fn change_language(&mut self, index: usize) {
        if !self.dictating {
            return;
        }
        let Some((code, name)) = self.overlay.languages.get(index).cloned() else {
            return;
        };
        self.overlay.lang_menu_open = false;
        self.overlay.lang_menu_scroll = 0;
        if self.overlay.language_code == code && !self.overlay.detect_any {
            return;
        }
        self.overlay.detect_any = false;
        self.overlay.language = name;
        self.overlay.language_code = code.clone();
        self.overlay.status = "Switching language…".into();
        let _ = self.cmd_tx.send(EngineCmd::SetLanguage(code));
    }

    fn detect_any_language(&mut self) {
        if !self.dictating {
            return;
        }
        self.overlay.lang_menu_open = false;
        self.overlay.lang_menu_scroll = 0;
        self.overlay.detect_any = true;
        self.overlay.status = "Detecting any language…".into();
        let _ = self.cmd_tx.send(EngineCmd::DetectAny);
    }

    fn toggle_language_menu(&mut self) {
        if !self.dictating {
            return;
        }
        self.overlay.lang_menu_open = !self.overlay.lang_menu_open;
        if !self.overlay.lang_menu_open {
            self.overlay.lang_menu_scroll = 0;
        }
    }

    fn scroll_language_menu(&mut self, delta: i32) {
        if !self.dictating || !self.overlay.lang_menu_open {
            return;
        }
        let step = if delta > 0 { -1 } else { 1 };
        let hidden = self.overlay.languages.len().saturating_sub(1);
        let max_scroll = ((hidden as i32 + 2) / 3 - 5).max(0);
        self.overlay.lang_menu_scroll = (self.overlay.lang_menu_scroll + step).clamp(0, max_scroll);
    }

    fn finish_dictate(&mut self) {
        if !self.dictating {
            if self.overlay.mode != OverlayMode::Hidden {
                self.overlay.hide();
            }
            return;
        }
        self.capture_running.store(false, Ordering::SeqCst);
        self.capture = None;
        let _ = self.cmd_tx.send(EngineCmd::Stop);
    }

    fn cancel_dictate(&mut self) {
        self.remember_history("");
        self.capture_running.store(false, Ordering::SeqCst);
        self.capture = None;
        self.dictating = false;
        self.live = false;
        self.overlay.live = false;
        let _ = self.cmd_tx.send(EngineCmd::Cancel);
        self.overlay.hide();
    }

    fn pump_events(&mut self) {
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                EngineEvt::Ready => {
                    self.ready = true;
                    if self.settings_open {
                        self.settings_status = "Language packs are up to date.".into();
                        self.settings.refresh_ready();
                    }
                    if self.overlay.mode == OverlayMode::Setup && !self.dictating {
                        self.overlay.hide();
                    }
                }
                EngineEvt::Status(s) => {
                    if self.settings_open {
                        self.settings_status = s.clone();
                    }
                    self.overlay.status = s;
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
                    if self.settings_open {
                        self.settings_status = progress;
                    }
                    self.overlay.status = format!("Downloading {label}");
                    self.overlay.progress = total.map(|t| got as f32 / t.max(1) as f32);
                    self.overlay.transcript = match total {
                        Some(t) => format!("{:.1} / {:.1} MB", got as f32 / 1e6, t as f32 / 1e6),
                        None => format!("{:.1} MB", got as f32 / 1e6),
                    };
                    if !self.settings_open {
                        self.overlay.show(OverlayMode::Setup);
                    }
                }
                EngineEvt::Level(v) => {
                    if self.dictating {
                        self.overlay.level = v;
                    }
                }
                EngineEvt::Partial(text) => {
                    self.overlay.transcript = text;
                }
                EngineEvt::Commit(piece) => {
                    if !piece.is_empty() {
                        if self.live {
                            self.session_text.push_str(&piece);
                        } else {
                            self.follow_focused_box();
                            if self.refocus_target || inject::foreground_is_ours() {
                                inject::restore_target(&self.target);
                            }
                            inject::type_text(&piece);
                            self.pending_insert.push_str(&piece);
                            self.session_text.push_str(&piece);
                            self.last_commit_len = self.pending_insert.len();
                        }
                    }
                }
                EngineEvt::ReplaceAll { text } => {
                    if self.live {
                        self.session_text = text;
                    } else {
                        self.follow_focused_box();
                        if self.refocus_target || inject::foreground_is_ours() {
                            inject::restore_target(&self.target);
                        }
                        inject::replace_inserted(&self.pending_insert, &text);
                        self.pending_insert = text.clone();
                        self.session_text = text;
                        self.last_commit_len = self.pending_insert.len();
                    }
                }
                EngineEvt::Language { code, name } => {
                    self.overlay.language = name;
                    self.overlay.language_code = code;
                }
                EngineEvt::Finished { text } => {
                    self.capture_running.store(false, Ordering::SeqCst);
                    self.capture = None;
                    if !self.live && self.pending_insert.trim().is_empty() && !text.trim().is_empty() {
                        self.follow_focused_box();
                        if self.refocus_target || inject::foreground_is_ours() {
                            inject::restore_target(&self.target);
                        }
                        inject::type_text(text.trim());
                        self.session_text = text.trim().to_string();
                    }
                    self.remember_history(text.trim());
                    self.dictating = false;
                    self.live = false;
                    self.overlay.live = false;
                    self.overlay.hide();
                }
                EngineEvt::Cancelled => {
                    self.remember_history("");
                    self.dictating = false;
                    self.live = false;
                    self.overlay.live = false;
                    self.overlay.hide();
                }
                EngineEvt::Error(e) => {
                    self.remember_history("");
                    self.capture_running.store(false, Ordering::SeqCst);
                    self.capture = None;
                    self.dictating = false;
                    self.live = false;
                    self.overlay.live = false;
                    if self.settings_open {
                        self.settings_status = e.clone();
                    }
                    self.overlay.status = e;
                    self.overlay.show(OverlayMode::Error);
                }
            }
        }
    }

    fn open_settings(&mut self) {
        self.settings = ui::SettingsState::from_config(&self.config);
        self.settings_status =
            "Save to keep these languages, silence timeout, and history.".into();
        self.history_open = false;
        self.settings_open = true;
    }

    fn save_settings(&mut self) {
        let mut cfg = self.settings.to_config(&self.config);
        if cfg.preferred_languages.is_empty() {
            self.settings_status = "Check at least one language.".into();
            return;
        }
        cfg.normalize();
        cfg.save();
        startup::apply_startup(cfg.start_with_windows);
        let missing: Vec<String> = models::packs_for_langs(&cfg.preferred_languages)
            .into_iter()
            .filter(|pack| !models::pack_ready(pack))
            .collect();
        self.config = cfg;
        if missing.is_empty() {
            self.settings_status = format!(
                "Saved. Detecting among {}. Silence wait: {:.0}s.{}",
                self.config.preferred_label(),
                self.config.silence_seconds,
                if self.config.follow_focus {
                    " New speech follows each text box."
                } else {
                    ""
                }
            );
            if !self.ready {
                let _ = self.cmd_tx.send(EngineCmd::Prepare);
            }
        } else {
            self.settings_status = format!(
                "Saved. Downloading {} new language pack{}…",
                missing.len(),
                if missing.len() == 1 { "" } else { "s" }
            );
            let _ = self.cmd_tx.send(EngineCmd::DownloadPacks(missing));
        }
    }

    fn download_checked(&mut self) {
        let packs = self.settings.checked_packs();
        if packs.is_empty() {
            self.settings_status = "Check at least one language to download.".into();
            return;
        }
        self.settings_status = "Downloading checked language packs…".into();
        let _ = self.cmd_tx.send(EngineCmd::DownloadPacks(packs));
    }

    fn live_transcript(&self) -> String {
        let shown = self.overlay.transcript.trim();
        if !shown.is_empty() {
            return shown.to_string();
        }
        self.session_text.trim().to_string()
    }

    fn remember_history(&mut self, extra: &str) {
        if !self.config.save_history || self.overlay.mode == OverlayMode::Setup {
            return;
        }
        let extra = extra.trim();
        let live = self.live_transcript();
        let text = if extra.len() >= live.len() && !extra.is_empty() {
            extra
        } else {
            live.as_str()
        };
        if text.is_empty() {
            return;
        }
        history::push(text);
        if self.history_open {
            self.history.reload();
        }
    }

    fn open_history(&mut self) {
        if self.dictating {
            self.history_target = self.target.clone();
        } else if let Some(target) = inject::focused_target() {
            self.history_target = target;
        } else if !inject::foreground_is_ours() {
            self.history_target = inject::remember_target();
        }
        self.history.reload();
        self.settings_open = false;
        self.history_open = true;
    }

    fn copy_history(&mut self) {
        let Some(text) = self.history.selected_text() else {
            self.history.status = "Select a saved dictation first.".into();
            return;
        };
        if clipboard::copy_text(&text) {
            self.history.status = "Copied.".into();
        } else {
            self.history.status = "Could not copy that text.".into();
        }
    }

    fn insert_history(&mut self) {
        let Some(text) = self.history.selected_text() else {
            self.history.status = "Select a saved dictation first.".into();
            return;
        };
        let target = if self.dictating && !self.target.id.is_empty() {
            self.target.clone()
        } else {
            self.history_target.clone()
        };
        if target.id.is_empty() {
            self.history.status = "Click a text box first, then insert.".into();
            return;
        }
        inject::restore_target(&target);
        inject::type_text(&text);
        self.history.status = "Inserted into the last text box.".into();
    }

    pub fn copy_overlay(&mut self) {
        let body = ui::display_text(&self.overlay);
        let chars: Vec<char> = body.chars().collect();
        let selected = match (self.sel_anchor, self.sel_caret) {
            (Some(a), Some(b)) if a != b => {
                let start = a.min(b).min(chars.len());
                let end = a.max(b).min(chars.len());
                chars[start..end].iter().collect::<String>()
            }
            _ => {
                let text = self.overlay.transcript.trim();
                if text.is_empty() {
                    body
                } else {
                    self.overlay.transcript.clone()
                }
            }
        };
        if selected.trim().is_empty() {
            return;
        }
        if clipboard::copy_text(&selected) {
            self.copied = true;
        }
    }

    pub fn send(&self, cmd: UiCmd) {
        let _ = self.ui_tx.send(cmd);
    }

    pub fn shutdown(&mut self) {
        let _ = self.cmd_tx.send(EngineCmd::Shutdown);
        if let Some(tray) = self.tray.take() {
            tray.shutdown().wait();
        }
    }
}

impl Target {
    pub fn empty() -> Self {
        Self {
            id: String::new(),
            pid: 0,
            object: None,
        }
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

fn download_cli(all: bool) {
    println!(
        "Downloading TinyASR models into {}",
        models::models_dir().display()
    );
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
