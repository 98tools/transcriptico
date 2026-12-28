use crate::config::{AudioSource, Config};
use crate::history::{self, HistoryEntry};
use crate::models::{self, LANGUAGES};
use crate::theme::Theme;
use crate::{App, UiCmd};
use eframe::egui::{
    self, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect, Sense, Stroke,
    Vec2,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayMode {
    Hidden,
    Setup,
    Listening,
    Error,
}

pub struct OverlayState {
    pub mode: OverlayMode,
    pub status: String,
    pub language: String,
    pub language_code: String,
    pub languages: Vec<(String, String)>,
    pub detect_any: bool,
    pub lang_menu_open: bool,
    pub lang_menu_scroll: i32,
    pub follow_focus: bool,
    pub live: bool,
    pub write: bool,
    pub transcript: String,
    pub level: f32,
    pub progress: Option<f32>,
}

impl OverlayState {
    pub fn new() -> Self {
        Self {
            mode: OverlayMode::Hidden,
            status: "Ready".into(),
            language: "Auto".into(),
            language_code: String::new(),
            languages: Vec::new(),
            detect_any: false,
            lang_menu_open: false,
            lang_menu_scroll: 0,
            follow_focus: false,
            live: false,
            write: true,
            transcript: String::new(),
            level: 0.0,
            progress: None,
        }
    }

    pub fn show(&mut self, mode: OverlayMode) {
        self.mode = mode;
    }

    pub fn hide(&mut self) {
        self.mode = OverlayMode::Hidden;
    }
}

pub struct SettingsState {
    pub langs: Vec<bool>,
    pub order: Vec<usize>,
    pub pinned: usize,
    pub auto_stop: bool,
    pub start_with_windows: bool,
    pub follow_focus: bool,
    pub refocus_target: bool,
    pub save_history: bool,
    pub dictate_source: AudioSource,
    pub listen_source: AudioSource,
    pub silence_seconds: f32,
}

impl SettingsState {
    pub fn from_config(config: &Config) -> Self {
        let langs: Vec<bool> = LANGUAGES
            .iter()
            .map(|(code, _, pack)| {
                config.preferred_languages.iter().any(|c| c == code)
                    || (config.preferred_languages.is_empty() && models::pack_ready(pack))
            })
            .collect();
        let mut order: Vec<usize> = (0..LANGUAGES.len()).collect();
        order.sort_by_key(|&index| (!langs.get(index).copied().unwrap_or(false), index));
        let pinned = langs.iter().filter(|checked| **checked).count();
        Self {
            langs,
            order,
            pinned,
            auto_stop: config.auto_stop,
            start_with_windows: config.start_with_windows,
            follow_focus: config.follow_focus,
            refocus_target: config.refocus_target,
            save_history: config.save_history,
            dictate_source: config.dictate_source,
            listen_source: config.listen_source,
            silence_seconds: config.silence_seconds,
        }
    }

    pub fn to_config(&self, base: &Config) -> Config {
        let mut cfg = base.clone();
        cfg.preferred_languages = LANGUAGES
            .iter()
            .enumerate()
            .filter(|(i, _)| self.langs.get(*i).copied().unwrap_or(false))
            .map(|(_, (code, _, _))| (*code).to_string())
            .collect();
        cfg.auto_stop = self.auto_stop;
        cfg.start_with_windows = self.start_with_windows;
        cfg.follow_focus = self.follow_focus;
        cfg.refocus_target = self.refocus_target;
        cfg.save_history = self.save_history;
        cfg.dictate_source = self.dictate_source;
        cfg.listen_source = self.listen_source;
        cfg.silence_seconds = self.silence_seconds;
        cfg.normalize();
        cfg
    }

    pub fn checked_packs(&self) -> Vec<String> {
        let mut packs = Vec::new();
        for (i, (code, _, _)) in LANGUAGES.iter().enumerate() {
            if !self.langs.get(i).copied().unwrap_or(false) {
                continue;
            }
            if let Some(pack) = models::pack_for_lang(code) {
                if !packs.iter().any(|p| p == pack) {
                    packs.push(pack.to_string());
                }
            }
        }
        packs
    }

    pub fn refresh_ready(&mut self) {}
}

pub struct HistoryState {
    pub entries: Vec<HistoryEntry>,
    pub selected: usize,
    pub status: String,
}

impl HistoryState {
    pub fn load() -> Self {
        let entries = history::load();
        let status = status_for(&entries);
        Self {
            entries,
            selected: 0,
            status,
        }
    }

    pub fn reload(&mut self) {
        self.entries = history::load();
        if self.selected >= self.entries.len() {
            self.selected = 0;
        }
        self.status = status_for(&self.entries);
    }

    pub fn selected_text(&self) -> Option<String> {
        self.entries.get(self.selected).map(|e| e.text.clone())
    }

    pub fn delete_selected(&mut self) {
        self.entries = history::remove(self.selected);
        if self.selected >= self.entries.len() {
            self.selected = self.entries.len().saturating_sub(1);
        }
        self.status = status_for(&self.entries);
    }

    pub fn clear(&mut self) {
        history::clear();
        self.entries.clear();
        self.selected = 0;
        self.status = status_for(&self.entries);
    }
}

fn status_for(entries: &[HistoryEntry]) -> String {
    if entries.is_empty() {
        "No saved dictation yet.".into()
    } else {
        format!(
            "{} saved dictation{}.",
            entries.len(),
            if entries.len() == 1 { "" } else { "s" }
        )
    }
}

pub struct TranscripticoApp {
    pub app: App,
    pub window_shown: bool,
}

impl eframe::App for TranscripticoApp {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app.tick();
        ctx.request_repaint_after(std::time::Duration::from_millis(30));
        if self.app.quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let overlay_visible = self.app.overlay.mode != OverlayMode::Hidden;
        let settings_or_history = self.app.settings_open || self.app.history_open;
        let visible = overlay_visible || settings_or_history;
        crate::x11win::apply_focus_policy(frame, overlay_visible && !settings_or_history);
        if visible {
            if !self.window_shown {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            self.window_shown = true;
        } else if self.window_shown {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            self.window_shown = false;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(settings_or_history));
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
            egui::WindowLevel::AlwaysOnTop,
        ));
        ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(!visible));
        if self.app.settings_open {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                "transcriptico Settings".into(),
            ));
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(480.0, 520.0)));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(560.0, 720.0)));
        } else if self.app.history_open {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                "transcriptico History".into(),
            ));
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(520.0, 420.0)));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(640.0, 560.0)));
        } else if overlay_visible {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title("transcriptico".into()));
            ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(200.0, 48.0)));
            let size = overlay_size(&self.app);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
            if self.app.overlay_placed {
                if !self.app.overlay_place_applied {
                    if let (Some(x), Some(y)) = (self.app.config.popup_x, self.app.config.popup_y) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(
                            x as f32, y as f32,
                        )));
                    }
                    self.app.overlay_place_applied = true;
                }
            } else if let Some(pos) = overlay_pos(ctx, size) {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            }
        } else {
            self.app.overlay_place_applied = false;
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        apply_theme(&ctx, Theme::system());
        if self.app.settings_open {
            let theme = Theme::system();
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(theme.bg).inner_margin(16.0))
                .show(ui, |ui| {
                    draw_settings(ui, &mut self.app);
                });
        } else if self.app.history_open {
            let theme = Theme::system();
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(theme.bg).inner_margin(16.0))
                .show(ui, |ui| {
                    draw_history(ui, &mut self.app);
                });
        } else if self.app.overlay.mode != OverlayMode::Hidden {
            let theme = Theme::system();
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(theme.bg).inner_margin(0.0))
                .show(ui, |ui| {
                    draw_overlay(ui, &mut self.app);
                });
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.app.shutdown();
    }
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let candidates = [
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansHebrew-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansDevanagari-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    for (i, path) in candidates.iter().enumerate() {
        if let Ok(bytes) = std::fs::read(path) {
            let name = format!("linux-font-{i}");
            fonts
                .font_data
                .insert(name.clone(), FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .push(name);
        }
    }
    ctx.set_fonts(fonts);
}

fn apply_theme(ctx: &egui::Context, theme: Theme) {
    let mut visuals = if theme.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.override_text_color = Some(theme.text);
    visuals.panel_fill = theme.bg;
    visuals.window_fill = theme.bg;
    visuals.extreme_bg_color = theme.bg_elev;
    visuals.widgets.inactive.bg_fill = theme.bg_elev;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, theme.border);
    visuals.widgets.hovered.bg_fill = theme.bg_elev;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, theme.text);
    visuals.selection.bg_fill = theme.accent;
    visuals.selection.stroke = Stroke::new(1.0, theme.accent_text);
    ctx.set_visuals(visuals);
}

pub fn display_text(state: &OverlayState) -> String {
    if !state.transcript.trim().is_empty() {
        return state.transcript.clone();
    }
    match state.mode {
        OverlayMode::Setup => {
            if state.status.trim().is_empty() {
                "Preparing models…".into()
            } else {
                state.status.clone()
            }
        }
        OverlayMode::Error => state.status.clone(),
        OverlayMode::Listening => {
            let status = state.status.trim();
            if !status.is_empty() && status != "Listening…" && status != "Ready" {
                status.to_string()
            } else if state.live {
                "Listening to PC audio…".into()
            } else {
                "Listening…".into()
            }
        }
        _ => "Listening…".into(),
    }
}

fn overlay_size(app: &App) -> Vec2 {
    let expanded = app.hover || app.overlay.lang_menu_open || app.selecting;
    let width = if expanded { 580.0 } else { 440.0 };
    let lines = display_text(&app.overlay).chars().filter(|c| *c == '\n').count() + 1;
    let text_h = if expanded {
        (lines as f32 * 22.0).clamp(44.0, 132.0)
    } else {
        (lines as f32 * 22.0).clamp(40.0, 72.0)
    };
    let mut height = 36.0 + text_h;
    if app.overlay.mode == OverlayMode::Listening {
        height += 8.0;
    }
    if app.overlay.progress.is_some() {
        height += 14.0;
    }
    if expanded {
        height += 44.0;
        if app.overlay.mode == OverlayMode::Listening {
            height += 44.0;
            if app.overlay.lang_menu_open {
                height += 5.0 * 32.0;
            }
        }
    }
    Vec2::new(width, height)
}

fn overlay_pos(ctx: &egui::Context, size: Vec2) -> Option<Pos2> {
    let monitor = ctx
        .input(|i| i.viewport().monitor_size)
        .unwrap_or(Vec2::new(1920.0, 1080.0));
    let x = ((monitor.x - size.x) / 2.0).max(8.0);
    let y = (monitor.y - size.y - 56.0).max(8.0);
    Some(Pos2::new(x, y))
}

fn draw_overlay(ui: &mut egui::Ui, app: &mut App) {
    let theme = Theme::system();
    let hovered = ui.rect_contains_pointer(ui.max_rect());
    if hovered {
        app.hover = true;
    } else if !app.selecting && !app.overlay.lang_menu_open {
        app.hover = false;
    }
    let expanded = app.hover || app.overlay.lang_menu_open || app.selecting;
    let frame = egui::Frame::new()
        .fill(theme.bg)
        .stroke(Stroke::new(1.0, theme.border))
        .corner_radius(12.0)
        .inner_margin(16.0);
    ui.set_min_size(ui.available_size());
    let move_response = ui.interact(
        ui.max_rect(),
        ui.id().with("overlay-move"),
        Sense::drag(),
    );
    if move_response.drag_started() {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::StartDrag);
        app.overlay_placed = true;
        app.overlay_place_applied = true;
    }
    if move_response.drag_stopped() {
        if let Some(rect) = ui.ctx().input(|i| i.viewport().outer_rect) {
            app.config.popup_x = Some(rect.min.x.round() as i32);
            app.config.popup_y = Some(rect.min.y.round() as i32);
            app.config.save();
            app.overlay_placed = true;
        }
    }
    frame.show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        let body = display_text(&app.overlay);
        let rtl = crate::rtl::contains_rtl(&body);
        let muted = app.overlay.transcript.trim().is_empty();
        let text_color = if muted { theme.muted } else { theme.text };
        let max_h = if expanded { 132.0 } else { 72.0 };
        egui::ScrollArea::vertical()
            .max_height(max_h)
            .stick_to_bottom(app.stick_bottom)
            .show(ui, |ui| {
                let response = crate::rtl::show(
                    ui,
                    &body,
                    FontId::proportional(15.0),
                    text_color,
                    Sense::click_and_drag(),
                );
                handle_text_select(app, &response, &body, rtl);
            });

        if app.overlay.mode == OverlayMode::Listening {
            let level = app.overlay.level.clamp(0.0, 1.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 4.0), Sense::hover());
            ui.painter().rect_filled(rect, 2.0, theme.bg_elev);
            let fill = egui::Rect::from_min_size(rect.min, Vec2::new(rect.width() * level, rect.height()));
            ui.painter().rect_filled(fill, 2.0, theme.accent);
        }

        if let Some(progress) = app.overlay.progress {
            ui.add(
                egui::ProgressBar::new(progress.clamp(0.0, 1.0))
                    .desired_width(ui.available_width())
                    .fill(theme.accent),
            );
        }

        if expanded {
            if app.overlay.mode == OverlayMode::Listening {
                draw_language_bar(ui, app, theme);
            }
            ui.horizontal(|ui| {
                if pill(ui, "Settings", theme, false).clicked() {
                    app.send(UiCmd::Settings);
                }
                if pill(ui, "History", theme, false).clicked() {
                    app.send(UiCmd::History);
                }
                if icon_pill(
                    ui,
                    if app.copied { "Copied" } else { "Copy" },
                    theme,
                    false,
                    PillIcon::Copy,
                )
                .clicked()
                {
                    app.copy_overlay();
                }
                if app.overlay.mode == OverlayMode::Listening
                    && icon_pill(ui, "Writing", theme, app.overlay.write, PillIcon::Write).clicked()
                {
                    app.send(UiCmd::ToggleWrite);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if app.overlay.mode == OverlayMode::Setup {
                        if pill(ui, "Close", theme, false).clicked() {
                            app.send(UiCmd::Cancel);
                        }
                    } else {
                        let done = if app.overlay.mode == OverlayMode::Error {
                            "Close"
                        } else {
                            "Done"
                        };
                        if pill(ui, done, theme, true).clicked() {
                            app.send(UiCmd::Finish);
                        }
                        if pill(ui, "Cancel", theme, false).clicked() {
                            app.send(UiCmd::Cancel);
                        }
                    }
                });
            });
        }

        if expanded
            && ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::C))
        {
            app.copy_overlay();
        }
        if app.dictating && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.send(UiCmd::Cancel);
        }
    });
}

fn handle_text_select(app: &mut App, response: &egui::Response, body: &str, rtl: bool) {
    if response.double_clicked() {
        app.sel_anchor = Some(0);
        app.sel_caret = Some(body.chars().count());
        app.copied = false;
        return;
    }
    if response.drag_started() {
        app.selecting = true;
        app.sel_anchor = Some(0);
        app.sel_caret = Some(0);
        app.copied = false;
    }
    if app.selecting && response.dragged() {
        let len = body.chars().count();
        if let Some(pos) = response.interact_pointer_pos() {
            let rect = response.rect;
            let mut t = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
            if rtl {
                t = 1.0 - t;
            }
            app.sel_caret = Some((t * len as f32).round() as usize);
        }
    }
    if response.drag_stopped() {
        app.selecting = false;
        if app.sel_anchor == app.sel_caret {
            app.sel_anchor = None;
            app.sel_caret = None;
        }
    }
}

fn draw_language_bar(ui: &mut egui::Ui, app: &mut App, theme: Theme) {
    let mut fit = 0usize;
    ui.horizontal(|ui| {
        if chip(ui, "Any", app.overlay.detect_any, theme).clicked() {
            app.send(UiCmd::DetectAny);
        }
        let available = ui.available_width();
        let chip_w = 78.0;
        let more_w = 34.0;
        fit = ((available + 6.0) / (chip_w + 6.0)).floor() as usize;
        let needs_more = fit < app.overlay.languages.len();
        if needs_more {
            fit = (((available - more_w) + 6.0) / (chip_w + 6.0)).floor() as usize;
        }
        fit = fit.min(app.overlay.languages.len());
        for (i, (_, name)) in app.overlay.languages.iter().take(fit).enumerate() {
            let selected = !app.overlay.detect_any && app.overlay.language_code == app.overlay.languages[i].0;
            if chip(ui, name, selected, theme).clicked() {
                app.send(UiCmd::Lang(i));
            }
        }
        if needs_more {
            let label = if app.overlay.lang_menu_open { "▴" } else { "▾" };
            if chip(ui, label, app.overlay.lang_menu_open, theme).clicked() {
                app.send(UiCmd::ToggleMenu);
            }
        }
    });
    if app.overlay.lang_menu_open {
        let hidden: Vec<(usize, String)> = app
            .overlay
            .languages
            .iter()
            .enumerate()
            .skip(fit)
            .map(|(i, (_, name))| (i, name.clone()))
            .collect();
        egui::ScrollArea::vertical()
            .max_height(5.0 * 30.0)
            .show(ui, |ui| {
                egui::Grid::new("lang-overflow").num_columns(3).show(ui, |ui| {
                    for (n, (i, name)) in hidden.iter().enumerate() {
                        let selected = !app.overlay.detect_any
                            && app.overlay.language_code == app.overlay.languages[*i].0;
                        if chip(ui, name, selected, theme).clicked() {
                            app.send(UiCmd::Lang(*i));
                        }
                        if n % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
            });
        let _ = app.overlay.lang_menu_scroll;
    }
}

fn draw_settings(ui: &mut egui::Ui, app: &mut App) {
    let theme = Theme::system();
    if ui.ctx().input(|i| i.viewport().close_requested()) {
        app.settings_open = false;
    }
    ui.heading("Settings");
    ui.label(
        egui::RichText::new("Choose the languages you speak. Detection stays inside this list.")
            .color(theme.muted),
    );
    ui.add_space(8.0);
    let footer = 168.0;
    let list_height = (ui.available_height() - footer).clamp(160.0, 280.0);
    egui::ScrollArea::vertical()
        .max_height(list_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (order_index, &index) in app.settings.order.clone().iter().enumerate() {
                if app.settings.pinned > 0
                    && app.settings.pinned < app.settings.order.len()
                    && order_index == app.settings.pinned
                {
                    ui.separator();
                }
                let (code, name, pack) = LANGUAGES[index];
                ui.horizontal(|ui| {
                    let mut checked = app.settings.langs[index];
                    if ui.checkbox(&mut checked, "").changed() {
                        app.settings.langs[index] = checked;
                    }
                    ui.label(format!("{name}  ·  {code}"));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if models::pack_ready(pack) {
                            ui.label(egui::RichText::new("Ready").color(theme.muted));
                        } else {
                            ui.label(egui::RichText::new("Download").color(theme.danger));
                        }
                    });
                });
            }
        });
    ui.add_space(8.0);
    if ui.button("Download checked").clicked() {
        app.send(UiCmd::DownloadChecked);
    }
    ui.checkbox(
        &mut app.settings.auto_stop,
        "Stop automatically after silence",
    );
    ui.add(
        egui::Slider::new(&mut app.settings.silence_seconds, 1.0..=60.0)
            .suffix(" s")
            .integer(),
    );
    ui.checkbox(&mut app.settings.start_with_windows, "Start at login");
    ui.checkbox(
        &mut app.settings.follow_focus,
        "Type only new speech into each text box I click",
    );
    ui.add_enabled_ui(!app.settings.follow_focus, |ui| {
        ui.checkbox(
            &mut app.settings.refocus_target,
            "Return to the original text box when typing",
        );
    });
    ui.checkbox(&mut app.settings.save_history, "Save dictation history");
    ui.add_space(4.0);
    ui.label("Writing  ·  speak and write");
    source_row(ui, &mut app.settings.dictate_source, theme);
    ui.add_space(4.0);
    ui.label("Listening  ·  listen and display");
    source_row(ui, &mut app.settings.listen_source, theme);
    if ui.button("Open history").clicked() {
        app.send(UiCmd::History);
    }
    ui.add_space(8.0);
    ui.label(egui::RichText::new(&app.settings_status).color(theme.muted));
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.button("Close").clicked() {
            app.settings_open = false;
        }
        if ui
            .add(egui::Button::new(egui::RichText::new("Save").color(theme.accent_text)).fill(theme.accent))
            .clicked()
        {
            app.send(UiCmd::SaveSettings);
        }
    });
}

fn draw_history(ui: &mut egui::Ui, app: &mut App) {
    let theme = Theme::system();
    if ui.ctx().input(|i| i.viewport().close_requested()) {
        app.history_open = false;
    }
    ui.heading("History");
    ui.label(egui::RichText::new(&app.history.status).color(theme.muted));
    ui.add_space(6.0);
    let list_height = (ui.available_height() - 48.0).max(220.0);
    ui.columns(2, |cols| {
        egui::ScrollArea::vertical()
            .max_height(list_height)
            .show(&mut cols[0], |ui| {
                for (i, entry) in app.history.entries.iter().enumerate() {
                    let selected = i == app.history.selected;
                    let fill = if selected { theme.accent } else { theme.bg_elev };
                    let text = if selected {
                        theme.accent_text
                    } else {
                        theme.text
                    };
                    let time = if selected {
                        theme.accent_text
                    } else {
                        theme.muted
                    };
                    let response = ui.add_sized(
                        [ui.available_width(), 56.0],
                        egui::Button::new("").fill(fill),
                    );
                    let rect = response.rect.shrink(8.0);
                    ui.painter().text(
                        rect.left_top(),
                        Align2::LEFT_TOP,
                        &entry.when,
                        FontId::proportional(12.0),
                        time,
                    );
                    let preview = ellipsize(entry.text.trim(), 32);
                    let preview_rect = egui::Rect::from_min_max(
                        rect.left_top() + Vec2::new(0.0, 18.0),
                        rect.right_bottom(),
                    );
                    crate::rtl::paint_preview(
                        ui.painter(),
                        ui,
                        &preview,
                        FontId::proportional(14.0),
                        text,
                        preview_rect,
                    );
                    if response.clicked() {
                        app.history.selected = i;
                    }
                }
            });
        egui::Frame::new()
            .fill(theme.bg_elev)
            .stroke(Stroke::new(1.0, theme.border))
            .corner_radius(8.0)
            .inner_margin(12.0)
            .show(&mut cols[1], |ui| {
                egui::ScrollArea::vertical()
                    .max_height(list_height - 16.0)
                    .show(ui, |ui| {
                        if let Some(entry) = app.history.entries.get(app.history.selected) {
                            crate::rtl::show(
                                ui,
                                &entry.text,
                                FontId::proportional(15.0),
                                theme.text,
                                Sense::click(),
                            );
                        } else {
                            ui.label(
                                egui::RichText::new("Select a saved dictation.").color(theme.muted),
                            );
                        }
                    });
            });
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if ui.button("Copy").clicked() {
            app.send(UiCmd::HistoryCopy);
        }
        if ui
            .add(egui::Button::new(egui::RichText::new("Insert").color(theme.accent_text)).fill(theme.accent))
            .clicked()
        {
            app.send(UiCmd::HistoryInsert);
        }
        if ui.button("Delete").clicked() {
            app.send(UiCmd::HistoryDelete);
        }
        if ui.button("Clear").clicked() {
            app.send(UiCmd::HistoryClear);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Close").clicked() {
                app.history_open = false;
            }
        });
    });
}

fn ellipsize(text: &str, max: usize) -> String {
    let mut chars = text.chars();
    let taken: String = chars.by_ref().take(max).collect();
    if chars.next().is_some() {
        format!("{taken}…")
    } else {
        taken
    }
}

#[derive(Clone, Copy)]
enum SourceIcon {
    Microphone,
    Pc,
}

fn source_row(ui: &mut egui::Ui, source: &mut AudioSource, theme: Theme) {
    ui.horizontal(|ui| {
        if source_toggle(ui, source.mic_on(), SourceIcon::Microphone, "Microphone", theme).clicked()
        {
            *source = source.with_mic(!source.mic_on());
        }
        if source_toggle(ui, source.desktop_on(), SourceIcon::Pc, "PC audio", theme).clicked() {
            *source = source.with_desktop(!source.desktop_on());
        }
    });
}

fn source_toggle(
    ui: &mut egui::Ui,
    on: bool,
    icon: SourceIcon,
    label: &str,
    theme: Theme,
) -> egui::Response {
    let (fill, text) = if on {
        (theme.accent, theme.accent_text)
    } else {
        (theme.bg_elev, theme.text)
    };
    let response = ui.add(
        egui::Button::new(egui::RichText::new(format!("     {label}")).color(text))
            .fill(fill)
            .min_size(Vec2::new(148.0, 36.0)),
    );
    let icon_center = Pos2::new(response.rect.left() + 18.0, response.rect.center().y);
    paint_source_icon(ui, icon_center, icon, text);
    response
}

fn paint_source_icon(ui: &egui::Ui, center: Pos2, icon: SourceIcon, color: Color32) {
    let painter = ui.painter();
    match icon {
        SourceIcon::Microphone => {
            painter.circle_stroke(center + Vec2::new(0.0, -3.0), 5.0, Stroke::new(1.6, color));
            painter.line_segment(
                [
                    center + Vec2::new(0.0, 2.0),
                    center + Vec2::new(0.0, 7.0),
                ],
                Stroke::new(1.6, color),
            );
            painter.line_segment(
                [
                    center + Vec2::new(-4.0, 7.0),
                    center + Vec2::new(4.0, 7.0),
                ],
                Stroke::new(1.6, color),
            );
        }
        SourceIcon::Pc => {
            let screen = Rect::from_center_size(center + Vec2::new(0.0, -2.0), Vec2::new(14.0, 10.0));
            painter.rect_stroke(screen, 1.5, Stroke::new(1.6, color), egui::StrokeKind::Middle);
            painter.line_segment(
                [
                    center + Vec2::new(-4.0, 6.0),
                    center + Vec2::new(4.0, 6.0),
                ],
                Stroke::new(1.6, color),
            );
        }
    }
}

#[derive(Clone, Copy)]
enum PillIcon {
    Copy,
    Write,
}

fn icon_pill(
    ui: &mut egui::Ui,
    label: &str,
    theme: Theme,
    accent: bool,
    icon: PillIcon,
) -> egui::Response {
    let (fill, text) = if accent {
        (theme.accent, theme.accent_text)
    } else {
        (theme.bg_elev, theme.text)
    };
    let font = FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), text);
    let icon_w = 14.0;
    let gap = 8.0;
    let pad_x = 12.0;
    let width = pad_x * 2.0 + icon_w + gap + galley.size().x;
    let response = ui.add(
        egui::Button::new("")
            .fill(fill)
            .min_size(Vec2::new(width, 24.0)),
    );
    let total = icon_w + gap + galley.size().x;
    let start = response.rect.center().x - total / 2.0;
    let icon_center = Pos2::new(start + icon_w / 2.0, response.rect.center().y);
    paint_pill_icon(ui, icon_center, icon, text, fill);
    ui.painter().galley(
        Pos2::new(
            start + icon_w + gap,
            response.rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        text,
    );
    response
}

fn paint_pill_icon(ui: &egui::Ui, center: Pos2, icon: PillIcon, color: Color32, fill: Color32) {
    let painter = ui.painter();
    let stroke = Stroke::new(1.5, color);
    match icon {
        PillIcon::Copy => {
            let back = Rect::from_center_size(center + Vec2::new(-1.6, -1.6), Vec2::new(8.0, 9.0));
            let front = Rect::from_center_size(center + Vec2::new(1.6, 1.6), Vec2::new(8.0, 9.0));
            painter.rect_stroke(back, 1.0, stroke, egui::StrokeKind::Middle);
            painter.rect_filled(front, 1.0, fill);
            painter.rect_stroke(front, 1.0, stroke, egui::StrokeKind::Middle);
        }
        PillIcon::Write => {
            painter.line_segment(
                [
                    center + Vec2::new(-4.5, 4.5),
                    center + Vec2::new(3.5, -3.5),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    center + Vec2::new(2.2, -4.8),
                    center + Vec2::new(4.8, -2.2),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    center + Vec2::new(-5.2, 5.2),
                    center + Vec2::new(-2.6, 4.0),
                ],
                stroke,
            );
        }
    }
}

fn pill(ui: &mut egui::Ui, label: &str, theme: Theme, accent: bool) -> egui::Response {
    let (fill, text) = if accent {
        (theme.accent, theme.accent_text)
    } else {
        (theme.bg_elev, theme.text)
    };
    ui.add(egui::Button::new(egui::RichText::new(label).color(text)).fill(fill))
}

fn chip(ui: &mut egui::Ui, label: &str, selected: bool, theme: Theme) -> egui::Response {
    let (fill, text) = if selected {
        (theme.accent, theme.accent_text)
    } else {
        (theme.bg_elev, theme.text)
    };
    ui.add(egui::Button::new(egui::RichText::new(label).color(text)).fill(fill))
}

#[allow(dead_code)]
fn _colors(_: Color32, _: Rect) {}
