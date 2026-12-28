use crate::models::{
    self, default_pack_for_ui, language_name, pack_for_lang, pack_path, pack_ready, para_path,
    tinylid_path, vad_path,
};
use crossbeam_channel::{Receiver, Sender};
use std::fs;
use std::time::Instant;
use tinyasr::lid::{Mode, Model as LidModel};
use tinyasr::{Event, Models, Options, Session, Word};

#[derive(Debug)]
pub enum EngineCmd {
    Prepare,
    Start {
        preferred: Vec<String>,
        auto_stop: bool,
        silence_seconds: f32,
        follow_focus: bool,
    },
    Audio(Vec<f32>),
    Stop,
    Cancel,
    DownloadPack(String),
    DownloadPacks(Vec<String>),
    DownloadAll,
    SetLanguage(String),
    DetectAny,
    NewFocus,
    SetAutoStop(bool),
    SetFollowFocus(bool),
    Shutdown,
}

#[derive(Clone, Debug)]
pub enum EngineEvt {
    Status(String),
    Download {
        label: String,
        got: u64,
        total: Option<u64>,
    },
    Ready,
    Level(f32),
    Partial(String),
    Commit(String),
    Language { code: String, name: String },
    ReplaceAll { text: String },
    Finished { text: String },
    Cancelled,
    Error(String),
}

pub fn spawn(cmd_rx: Receiver<EngineCmd>, evt_tx: Sender<EngineEvt>) {
    std::thread::Builder::new()
        .name("tiny-engine".into())
        .spawn(move || engine_loop(cmd_rx, evt_tx))
        .expect("engine thread");
}

struct Engine {
    lid: Option<LidModel>,
    pack: Option<String>,
    models: Option<Box<Models>>,
    threads: usize,
}

impl Engine {
    fn new() -> Self {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(1, 4))
            .unwrap_or(2);
        Self {
            lid: None,
            pack: None,
            models: None,
            threads,
        }
    }

    fn load_shared(&mut self, evt: &Sender<EngineEvt>) -> Result<(), String> {
        if self.lid.is_some() {
            return Ok(());
        }
        let _ = evt.send(EngineEvt::Status("Loading language detector…".into()));
        let mut lid = LidModel::from_file(tinylid_path()).map_err(|e| e.to_string())?;
        let vad = fs::read(vad_path()).map_err(|e| format!("vad: {e}"))?;
        lid.set_vad(&vad).map_err(|e| e.to_string())?;
        lid.set_threads(self.threads);
        self.lid = Some(lid);
        Ok(())
    }

    fn load_pack(&mut self, pack: &str, evt: &Sender<EngineEvt>) -> Result<(), String> {
        if self.pack.as_deref() == Some(pack) && self.models.is_some() {
            return Ok(());
        }
        if !pack_ready(pack) {
            return Err(format!("Language pack {pack} is not downloaded"));
        }
        let _ = evt.send(EngineEvt::Status(format!("Loading {pack} model…")));
        // load_file streams tensors into owned storage, so Models does not borrow the file bytes.
        let mut models =
            Models::load_file(pack_path(pack), vad_path()).map_err(|e| e.to_string())?;
        let _ = models.set_para_file(Some(para_path().as_path()));
        models.set_threads(self.threads);
        self.models = Some(Box::new(models));
        self.pack = Some(pack.to_string());
        Ok(())
    }

    fn detect_language(&self, audio: &[f32], allowed: &[String]) -> Option<(String, f32)> {
        self.detect_language_mode(audio, allowed, Mode::Fast)
    }

    fn detect_language_mode(
        &self,
        audio: &[f32],
        allowed: &[String],
        mode: Mode,
    ) -> Option<(String, f32)> {
        let lid = self.lid.as_ref()?;
        let speech = lid.speech(audio).unwrap_or_else(|| audio.to_vec());
        if speech.len() < 16_000 / 4 {
            return None;
        }
        let mut probs = lid.predict_parallel(&speech, mode);
        if !allowed.is_empty() {
            let refs: Vec<&str> = allowed.iter().map(|s| s.as_str()).collect();
            probs = lid.restrict(&probs, &refs);
        }
        for (code, prob) in lid.top(&probs, 8) {
            let lang = models::normalize_lang(code);
            if lang == "other" || lang == "nospeech" {
                continue;
            }
            if pack_for_lang(&lang).is_none() {
                continue;
            }
            if !allowed.is_empty() && !allowed.iter().any(|a| a == &lang) {
                continue;
            }
            return Some((lang, prob));
        }
        None
    }
}

fn segment_audio(buffer: &[f32], follow_focus: bool, segment_at: usize) -> &[f32] {
    if follow_focus {
        &buffer[segment_at.min(buffer.len())..]
    } else {
        buffer
    }
}

fn detect_langs(preferred: &[String]) -> Vec<String> {
    if preferred.is_empty() {
        models::downloaded_languages()
    } else {
        preferred.to_vec()
    }
}

fn fallback_lang(allowed: &[String]) -> Option<String> {
    // A failed detection used to pick the first preferred language. With Arabic
    // first, English speech was locked in as Arabic.
    if allowed.iter().any(|lang| lang == "en")
        && pack_for_lang("en").is_some_and(|pack| pack_ready(pack))
    {
        return Some("en".into());
    }
    allowed
        .iter()
        .find(|lang| pack_for_lang(lang).is_some_and(|pack| pack_ready(pack)))
        .cloned()
        .or_else(|| allowed.first().cloned())
        .or_else(|| Some("en".into()))
}

/// Session borrows Models. Both live in this holder; Models is boxed and never moved after the
/// session is created, so the transmuted lifetime stays valid until Drop.
struct Live {
    models: Box<Models>,
    session: Session<'static>,
}

impl Live {
    fn start(engine: &Engine, lang: &str) -> Result<Self, String> {
        let pack = engine
            .pack
            .clone()
            .ok_or_else(|| "no pack loaded".to_string())?;
        let mut models =
            Models::load_file(pack_path(&pack), vad_path()).map_err(|e| e.to_string())?;
        let _ = models.set_para_file(Some(para_path().as_path()));
        models.set_threads(engine.threads);
        let models = Box::new(models);
        let asr_lang = pick_model_lang(&models, lang);
        let mut opt = Options::default();
        opt.start_lang = asr_lang.clone();
        opt.beam = 4;
        let session = {
            let models_ref: &'static Models = unsafe { &*(&*models as *const Models) };
            if asr_lang.is_empty() {
                Session::new(models_ref, &[], opt)
            } else {
                Session::new(models_ref, &[asr_lang.as_str()], opt)
            }
        };
        Ok(Self { models, session })
    }

    fn push(&mut self, pcm: &[f32]) -> Vec<Event> {
        self.session.push(pcm)
    }

    fn finish(&mut self) -> Vec<Event> {
        self.session.finish()
    }
}

fn engine_loop(cmd_rx: Receiver<EngineCmd>, evt_tx: Sender<EngineEvt>) {
    let mut engine = Engine::new();
    let mut session_lang = String::from("auto");
    let mut allowed_langs: Vec<String> = Vec::new();
    let mut auto_stop = true;
    let mut silence_seconds = 3.0f32;
    let mut follow_focus = false;
    let mut segment_at = 0usize;
    let mut listening = false;
    let mut buffer: Vec<f32> = Vec::new();
    let mut session_ready = false;
    let mut committed = String::new();
    let mut partial = String::new();
    let mut speech_seen = false;
    let mut last_voice = Instant::now();
    let mut started = Instant::now();
    let mut live: Option<Live> = None;

    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            EngineCmd::Shutdown => break,
            EngineCmd::Prepare => {
                if let Err(e) = prepare_models(&mut engine, &evt_tx) {
                    let _ = evt_tx.send(EngineEvt::Error(e));
                }
            }
            EngineCmd::DownloadPack(pack) => {
                if let Err(e) = download_pack(&pack, &evt_tx) {
                    let _ = evt_tx.send(EngineEvt::Error(e));
                } else {
                    let _ = evt_tx.send(EngineEvt::Ready);
                }
            }
            EngineCmd::DownloadPacks(packs) => {
                if let Err(e) = download_packs(&packs, &evt_tx) {
                    let _ = evt_tx.send(EngineEvt::Error(e));
                } else {
                    let _ = evt_tx.send(EngineEvt::Status("Selected language packs downloaded".into()));
                    let _ = evt_tx.send(EngineEvt::Ready);
                }
            }
            EngineCmd::DownloadAll => {
                if let Err(e) = download_all(&evt_tx) {
                    let _ = evt_tx.send(EngineEvt::Error(e));
                } else {
                    let _ = evt_tx.send(EngineEvt::Ready);
                }
            }
            EngineCmd::SetAutoStop(on) => {
                auto_stop = on;
                if on {
                    last_voice = Instant::now();
                }
            }
            EngineCmd::SetFollowFocus(on) => {
                follow_focus = on;
            }
            EngineCmd::NewFocus => {
                if !listening || !follow_focus {
                    continue;
                }
                // Drop the unfinished tail from the previous box. It was never typed,
                // and the click has already moved focus to the next box.
                live = None;
                committed.clear();
                partial.clear();
                segment_at = buffer.len();
                speech_seen = false;
                if session_ready && session_lang != "auto" {
                    match Live::start(&engine, &session_lang) {
                        Ok(session) => live = Some(session),
                        Err(e) => {
                            listening = false;
                            let _ = evt_tx.send(EngineEvt::Error(e));
                            continue;
                        }
                    }
                } else {
                    session_ready = false;
                    session_lang = "auto".into();
                    started = Instant::now();
                }
                let _ = evt_tx.send(EngineEvt::Partial(String::new()));
                let _ = evt_tx.send(EngineEvt::Status("Listening…".into()));
            }
            EngineCmd::DetectAny => {
                if !listening {
                    continue;
                }
                allowed_langs.clear();
                let _ = evt_tx.send(EngineEvt::Status("Detecting any language…".into()));
                if !session_ready {
                    session_lang = "auto".into();
                    continue;
                }
                let audio = segment_audio(&buffer, follow_focus, segment_at);
                let detected = engine
                    .detect_language(audio, &allowed_langs)
                    .map(|(c, _)| models::normalize_lang(&c))
                    .filter(|c| pack_for_lang(c).is_some())
                    .unwrap_or_else(|| {
                        if session_lang.is_empty() || session_lang == "auto" {
                            "en".into()
                        } else {
                            session_lang.clone()
                        }
                    });
                if let Err(e) = restart_in_language(
                    &mut engine,
                    &mut live,
                    &mut session_lang,
                    &mut session_ready,
                    &mut committed,
                    &mut partial,
                    audio,
                    &detected,
                    &evt_tx,
                ) {
                    listening = false;
                    let _ = evt_tx.send(EngineEvt::Error(e));
                    continue;
                }
                let _ = evt_tx.send(EngineEvt::Status("Listening…".into()));
            }
            EngineCmd::SetLanguage(lang) => {
                if !listening {
                    continue;
                }
                let lang = models::normalize_lang(&lang);
                if pack_for_lang(&lang).is_none() {
                    continue;
                }
                if session_ready && session_lang == lang {
                    continue;
                }
                let _ = evt_tx.send(EngineEvt::Status(format!(
                    "Switching to {}…",
                    language_name(&lang)
                )));
                let audio = segment_audio(&buffer, follow_focus, segment_at);
                if let Err(e) = restart_in_language(
                    &mut engine,
                    &mut live,
                    &mut session_lang,
                    &mut session_ready,
                    &mut committed,
                    &mut partial,
                    audio,
                    &lang,
                    &evt_tx,
                ) {
                    listening = false;
                    let _ = evt_tx.send(EngineEvt::Error(e));
                    continue;
                }
                let _ = evt_tx.send(EngineEvt::Status("Listening…".into()));
            }
            EngineCmd::Start {
                preferred,
                auto_stop: stop,
                silence_seconds: silence,
                follow_focus: follow,
            } => {
                listening = true;
                session_ready = false;
                follow_focus = follow;
                segment_at = 0;
                allowed_langs = detect_langs(&preferred);
                session_lang = if allowed_langs.len() == 1 {
                    allowed_langs[0].clone()
                } else {
                    "auto".into()
                };
                auto_stop = stop;
                silence_seconds = silence.clamp(1.0, 60.0);
                buffer.clear();
                committed.clear();
                partial.clear();
                speech_seen = false;
                last_voice = Instant::now();
                started = Instant::now();
                live = None;
                if let Err(e) = engine.load_shared(&evt_tx) {
                    listening = false;
                    let _ = evt_tx.send(EngineEvt::Error(e));
                    continue;
                }
                if session_lang != "auto" {
                    if let Err(e) = ensure_lang_session(&mut engine, &session_lang, &evt_tx) {
                        listening = false;
                        let _ = evt_tx.send(EngineEvt::Error(e));
                        continue;
                    }
                    match Live::start(&engine, &session_lang) {
                        Ok(session) => {
                            live = Some(session);
                            session_ready = true;
                            emit_lang(&evt_tx, &session_lang);
                            let _ = evt_tx.send(EngineEvt::Status("Listening…".into()));
                        }
                        Err(e) => {
                            listening = false;
                            let _ = evt_tx.send(EngineEvt::Error(e));
                        }
                    }
                } else {
                    let _ = evt_tx.send(EngineEvt::Status("Listening… detecting language".into()));
                }
            }
            EngineCmd::Audio(chunk) => {
                if !listening {
                    continue;
                }
                let level = rms(&chunk);
                let _ = evt_tx.send(EngineEvt::Level(level));
                if level > 0.015 {
                    speech_seen = true;
                    last_voice = Instant::now();
                }
                buffer.extend_from_slice(&chunk);

                if !session_ready && session_lang == "auto" {
                    let audio = segment_audio(&buffer, follow_focus, segment_at);
                    let elapsed = started.elapsed().as_secs_f32();
                    let enough = audio.len() >= 16_000 && speech_seen;
                    let timeout = elapsed > 3.5 && audio.len() > 8_000;
                    if enough || timeout {
                        let mode = if timeout { Mode::Exact } else { Mode::Fast };
                        let guess = engine.detect_language_mode(audio, &allowed_langs, mode);
                        let confident = guess.as_ref().is_some_and(|(_, prob)| *prob >= 0.58);
                        // One second of speech is often too little to tell English from Arabic.
                        // Keep listening until the guess is clear, or until the 3.5s detection window ends.
                        if !confident && !timeout {
                            continue;
                        }
                        let detected = guess
                            .map(|(c, _)| models::normalize_lang(&c))
                            .filter(|c| pack_for_lang(c).is_some())
                            .or_else(|| fallback_lang(&allowed_langs))
                            .unwrap_or_else(|| "en".into());
                        session_lang = detected;
                        emit_lang(&evt_tx, &session_lang);
                        if let Err(e) = ensure_lang_session(&mut engine, &session_lang, &evt_tx) {
                            listening = false;
                            let _ = evt_tx.send(EngineEvt::Error(e));
                            continue;
                        }
                        match Live::start(&engine, &session_lang) {
                            Ok(mut session) => {
                                apply_events(
                                    session.push(audio),
                                    &mut committed,
                                    &mut partial,
                                    &evt_tx,
                                );
                                live = Some(session);
                                session_ready = true;
                                let _ = evt_tx.send(EngineEvt::Status("Listening…".into()));
                            }
                            Err(e) => {
                                listening = false;
                                let _ = evt_tx.send(EngineEvt::Error(e));
                            }
                        }
                    }
                    continue;
                }

                if let Some(session) = live.as_mut() {
                    apply_events(session.push(&chunk), &mut committed, &mut partial, &evt_tx);
                }

                if auto_stop
                    && speech_seen
                    && session_ready
                    && last_voice.elapsed().as_secs_f32() > silence_seconds
                    && started.elapsed().as_secs_f32() > 1.2
                {
                    finish_live(
                        &mut listening,
                        &mut live,
                        &mut committed,
                        &mut partial,
                        &evt_tx,
                    );
                }
            }
            EngineCmd::Stop => {
                if listening {
                    let audio = segment_audio(&buffer, follow_focus, segment_at);
                    if !session_ready && !audio.is_empty() {
                        session_lang = engine
                            .detect_language(audio, &allowed_langs)
                            .map(|(c, _)| models::normalize_lang(&c))
                            .filter(|c| pack_for_lang(c).is_some())
                            .or_else(|| fallback_lang(&allowed_langs))
                            .unwrap_or_else(|| "en".into());
                        emit_lang(&evt_tx, &session_lang);
                        if ensure_lang_session(&mut engine, &session_lang, &evt_tx).is_ok() {
                            if let Ok(mut session) = Live::start(&engine, &session_lang) {
                                apply_events(
                                    session.push(audio),
                                    &mut committed,
                                    &mut partial,
                                    &evt_tx,
                                );
                                live = Some(session);
                            }
                        }
                    }
                    finish_live(
                        &mut listening,
                        &mut live,
                        &mut committed,
                        &mut partial,
                        &evt_tx,
                    );
                }
            }
            EngineCmd::Cancel => {
                listening = false;
                live = None;
                buffer.clear();
                committed.clear();
                partial.clear();
                let _ = evt_tx.send(EngineEvt::Cancelled);
            }
        }
    }
}

fn restart_in_language(
    engine: &mut Engine,
    live: &mut Option<Live>,
    session_lang: &mut String,
    session_ready: &mut bool,
    committed: &mut String,
    partial: &mut String,
    buffer: &[f32],
    lang: &str,
    evt: &Sender<EngineEvt>,
) -> Result<(), String> {
    ensure_lang_session(engine, lang, evt)?;
    *live = None;
    committed.clear();
    partial.clear();
    let mut session = Live::start(engine, lang)?;
    if !buffer.is_empty() {
        apply_events_quiet(session.push(buffer), committed, partial);
    }
    *live = Some(session);
    *session_lang = lang.to_string();
    *session_ready = true;
    emit_lang(evt, lang);
    let _ = evt.send(EngineEvt::ReplaceAll {
        text: committed.clone(),
    });
    let shown = if partial.trim().is_empty() {
        committed.clone()
    } else {
        partial.clone()
    };
    let _ = evt.send(EngineEvt::Partial(shown));
    Ok(())
}

fn apply_events_quiet(events: Vec<Event>, committed: &mut String, partial: &mut String) {
    for e in events {
        match e {
            Event::Commit(words) => {
                let piece = join_words(&words);
                append_text(committed, &piece);
                partial.clear();
            }
            Event::Replace(words) => {
                *committed = join_words(&words);
                partial.clear();
            }
            Event::Partial { open, tail } => {
                let mut live = committed.clone();
                append_text(&mut live, &join_words(&open));
                append_text(&mut live, &join_words(&tail));
                *partial = live;
            }
            Event::Language(_) | Event::Eou { .. } => {}
        }
    }
}

fn ensure_lang_session(
    engine: &mut Engine,
    lang: &str,
    evt: &Sender<EngineEvt>,
) -> Result<(), String> {
    let pack = pack_for_lang(lang).ok_or_else(|| format!("No TinyASR pack for language {lang}"))?;
    if !pack_ready(pack) {
        let _ = evt.send(EngineEvt::Status(format!(
            "Downloading {} pack…",
            language_name(lang)
        )));
        download_pack(pack, evt)?;
    }
    engine.load_pack(pack, evt)
}

fn pick_model_lang(models: &Models, lang: &str) -> String {
    let want = models::normalize_lang(lang);
    let langs = models.langs();
    if let Some(found) = langs.iter().find(|c| models::normalize_lang(c) == want) {
        return (*found).to_string();
    }
    if let Some(found) = langs.iter().find(|c| c.eq_ignore_ascii_case(lang)) {
        return (*found).to_string();
    }
    langs.first().copied().unwrap_or("en").to_string()
}

fn apply_events(
    events: Vec<Event>,
    committed: &mut String,
    partial: &mut String,
    evt: &Sender<EngineEvt>,
) {
    for e in events {
        match e {
            Event::Commit(words) => {
                let piece = join_words(&words);
                append_text(committed, &piece);
                partial.clear();
                let _ = evt.send(EngineEvt::Commit(piece));
                let _ = evt.send(EngineEvt::Partial(committed.clone()));
            }
            Event::Replace(words) => {
                *committed = join_words(&words);
                partial.clear();
                let _ = evt.send(EngineEvt::ReplaceAll {
                    text: committed.clone(),
                });
                let _ = evt.send(EngineEvt::Partial(committed.clone()));
            }
            Event::Partial { open, tail } => {
                let mut live = committed.clone();
                append_text(&mut live, &join_words(&open));
                append_text(&mut live, &join_words(&tail));
                *partial = live.clone();
                let _ = evt.send(EngineEvt::Partial(live));
            }
            Event::Language(code) => emit_lang(evt, &code),
            Event::Eou { .. } => {}
        }
    }
}

fn finish_live(
    listening: &mut bool,
    live: &mut Option<Live>,
    committed: &mut String,
    partial: &mut String,
    evt: &Sender<EngineEvt>,
) {
    *listening = false;
    if let Some(session) = live.as_mut() {
        apply_events(session.finish(), committed, partial, evt);
    }
    *live = None;
    let text = if committed.trim().is_empty() {
        partial.clone()
    } else {
        committed.clone()
    };
    let _ = evt.send(EngineEvt::Finished { text });
}

fn emit_lang(evt: &Sender<EngineEvt>, code: &str) {
    let _ = evt.send(EngineEvt::Language {
        code: models::normalize_lang(code),
        name: language_name(code),
    });
}

fn join_words(words: &[Word]) -> String {
    let mut out = String::new();
    for w in words {
        if w.text == "\n" || w.text == "\n\n" {
            out.push_str(&w.text);
            continue;
        }
        if !out.is_empty() && !w.join && !out.ends_with('\n') && !out.ends_with(' ') {
            out.push(' ');
        }
        out.push_str(&w.text);
    }
    out
}

fn append_text(dst: &mut String, piece: &str) {
    if piece.is_empty() {
        return;
    }
    if dst.is_empty() || piece.starts_with('\n') || dst.ends_with('\n') || dst.ends_with(' ') {
        dst.push_str(piece);
    } else {
        dst.push(' ');
        dst.push_str(piece);
    }
}

fn rms(x: &[f32]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    let s: f32 = x.iter().map(|v| v * v).sum();
    (s / x.len() as f32).sqrt()
}

fn prepare_models(engine: &mut Engine, evt: &Sender<EngineEvt>) -> Result<(), String> {
    for file in models::missing_shared() {
        let _ = evt.send(EngineEvt::Status(format!("Downloading {file}…")));
        models::download_and_unpack(file, |got, total| {
            let _ = evt.send(EngineEvt::Download {
                label: file.to_string(),
                got,
                total,
            });
        })?;
    }
    let cfg = crate::config::Config::load();
    let langs = if cfg.preferred_languages.is_empty() {
        vec!["en".into()]
    } else {
        cfg.preferred_languages.clone()
    };
    let mut packs = models::packs_for_langs(&langs);
    if packs.is_empty() {
        packs.push(default_pack_for_ui().to_string());
    }
    for pack in &packs {
        if !pack_ready(pack) {
            download_pack(pack, evt)?;
        }
    }
    engine.load_shared(evt)?;
    engine.load_pack(&packs[0], evt)?;
    let _ = evt.send(EngineEvt::Status("Ready".into()));
    let _ = evt.send(EngineEvt::Ready);
    Ok(())
}

fn download_pack(pack: &str, evt: &Sender<EngineEvt>) -> Result<(), String> {
    let name = format!("{pack}.tzf.gz");
    let _ = evt.send(EngineEvt::Status(format!("Downloading {name}…")));
    models::download_and_unpack(&name, |got, total| {
        let _ = evt.send(EngineEvt::Download {
            label: name.clone(),
            got,
            total,
        });
    })?;
    Ok(())
}

fn download_packs(packs: &[String], evt: &Sender<EngineEvt>) -> Result<(), String> {
    for file in models::missing_shared() {
        let _ = evt.send(EngineEvt::Status(format!("Downloading {file}…")));
        models::download_and_unpack(file, |got, total| {
            let _ = evt.send(EngineEvt::Download {
                label: file.to_string(),
                got,
                total,
            });
        })?;
    }
    if packs.is_empty() {
        return Err("Check at least one language to download".into());
    }
    for pack in packs {
        if !pack_ready(pack) {
            download_pack(pack, evt)?;
        }
    }
    Ok(())
}

fn download_all(evt: &Sender<EngineEvt>) -> Result<(), String> {
    for file in models::SHARED_FILES {
        if !models::models_dir()
            .join(models::unpacked_name(file))
            .is_file()
        {
            models::download_and_unpack(file, |got, total| {
                let _ = evt.send(EngineEvt::Download {
                    label: file.to_string(),
                    got,
                    total,
                });
            })?;
        }
    }
    for pack in models::PACKS {
        if !pack_ready(pack) {
            download_pack(pack, evt)?;
        }
    }
    let _ = evt.send(EngineEvt::Status("All language packs downloaded".into()));
    Ok(())
}

pub fn transcribe_file(path: &std::path::Path, language: &str) -> Result<String, String> {
    let pcm = crate::wav::load_wav_16k_mono(path)?;
    let mut engine = Engine::new();
    let dummy = crossbeam_channel::unbounded().0;
    prepare_models(&mut engine, &dummy)?;
    let cfg = crate::config::Config::load();
    let allowed = if language == "auto" {
        detect_langs(&cfg.preferred_languages)
    } else {
        Vec::new()
    };
    let lang = if language == "auto" {
        if allowed.len() == 1 {
            allowed[0].clone()
        } else {
            engine
                .detect_language(&pcm, &allowed)
                .map(|(c, _)| models::normalize_lang(&c))
                .or_else(|| fallback_lang(&allowed))
                .unwrap_or_else(|| "en".into())
        }
    } else {
        models::normalize_lang(language)
    };
    ensure_lang_session(&mut engine, &lang, &dummy)?;
    let models = engine.models.as_ref().ok_or("models not loaded")?;
    let asr_lang = pick_model_lang(models, &lang);
    let mut opt = Options::default();
    opt.start_lang = asr_lang.clone();
    let mut session = Session::new(models, &[asr_lang.as_str()], opt);
    let mut text = String::new();
    for chunk in pcm.chunks(1600) {
        for e in session.push(chunk) {
            match e {
                Event::Commit(words) => append_text(&mut text, &join_words(&words)),
                Event::Replace(words) => text = join_words(&words),
                _ => {}
            }
        }
    }
    for e in session.finish() {
        match e {
            Event::Commit(words) => append_text(&mut text, &join_words(&words)),
            Event::Replace(words) => text = join_words(&words),
            _ => {}
        }
    }
    Ok(text)
}
