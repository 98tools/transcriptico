use crate::models::{
    self, language_name, pack_for_lang, pack_path, pack_ready, para_path, tinylid_path, vad_path,
};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;
use tinyasr::lid::{Mode, Model as LidModel};
use tinyasr::{Event, Models, Options, Session, Transcription, Word};

#[derive(Clone, Debug)]
pub enum LiveEvent {
    Partial(String),
    Commit(String),
    Replace(String),
    Language { code: String, name: String },
}

pub struct Engine {
    lid: Mutex<Option<LidModel>>,
    packs: Mutex<HashMap<String, Vec<Arc<Models>>>>,
    threads: usize,
}

impl Engine {
    pub fn new() -> Self {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(1, 4))
            .unwrap_or(2);
        Self {
            lid: Mutex::new(None),
            packs: Mutex::new(HashMap::new()),
            threads,
        }
    }

    pub fn load_shared(&self) -> Result<(), String> {
        let mut lid = self.lid.lock();
        if lid.is_some() {
            return Ok(());
        }
        let mut model = LidModel::from_file(tinylid_path()).map_err(|e| e.to_string())?;
        let vad = std::fs::read(vad_path()).map_err(|e| format!("vad: {e}"))?;
        model.set_vad(&vad).map_err(|e| e.to_string())?;
        model.set_threads(self.threads);
        *lid = Some(model);
        Ok(())
    }

    fn load_models(&self, pack: &str) -> Result<Arc<Models>, String> {
        if !pack_ready(pack) {
            return Err(format!("Language pack {pack} is not downloaded"));
        }
        let mut models = Models::load_file(pack_path(pack), vad_path()).map_err(|e| e.to_string())?;
        let _ = models.set_para_file(Some(para_path().as_path()));
        models.set_threads(self.threads);
        Ok(Arc::new(models))
    }

    pub fn checkout(&self, pack: &str) -> Result<Arc<Models>, String> {
        {
            let mut packs = self.packs.lock();
            if let Some(idle) = packs.get_mut(pack) {
                if let Some(models) = idle.pop() {
                    return Ok(models);
                }
            }
        }
        self.load_models(pack)
    }

    pub fn checkin(&self, pack: &str, models: Arc<Models>) {
        self.packs.lock().entry(pack.to_string()).or_default().push(models);
    }

    pub fn detect_language(&self, audio: &[f32], allowed: &[String]) -> Option<String> {
        let lid = self.lid.lock();
        let lid = lid.as_ref()?;
        let speech = lid.speech(audio).unwrap_or_else(|| audio.to_vec());
        if speech.len() < 16_000 / 4 {
            return None;
        }
        let mut probs = lid.predict_parallel(&speech, Mode::Fast);
        if !allowed.is_empty() {
            let refs: Vec<&str> = allowed.iter().map(|s| s.as_str()).collect();
            probs = lid.restrict(&probs, &refs);
        }
        for (code, _) in lid.top(&probs, 8) {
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
            if pack_for_lang(&lang).is_some_and(pack_ready) {
                return Some(lang);
            }
        }
        None
    }

    pub fn resolve_language(
        &self,
        requested: &str,
        enabled: &[String],
        audio: Option<&[f32]>,
    ) -> Result<String, String> {
        let requested = requested.trim();
        if !requested.is_empty() && requested != "auto" {
            let lang = models::normalize_lang(requested);
            if pack_for_lang(&lang).is_none() {
                return Err(format!("unknown language {requested}"));
            }
            if !enabled.is_empty() && !enabled.iter().any(|l| l == &lang) {
                return Err(format!("language {lang} is not enabled"));
            }
            let pack = pack_for_lang(&lang).unwrap();
            if !pack_ready(pack) {
                return Err(format!("language pack {pack} is not downloaded"));
            }
            return Ok(lang);
        }
        if enabled.len() == 1 {
            return Ok(enabled[0].clone());
        }
        if let Some(pcm) = audio {
            if let Some(lang) = self.detect_language(pcm, enabled) {
                return Ok(lang);
            }
        }
        if enabled.iter().any(|l| l == "en") {
            return Ok("en".into());
        }
        enabled
            .first()
            .cloned()
            .ok_or_else(|| "no languages enabled".into())
    }

    pub fn transcribe_file(
        &self,
        pcm: &[f32],
        language: &str,
        enabled: &[String],
    ) -> Result<(String, String, f32), String> {
        self.load_shared()?;
        let lang = self.resolve_language(language, enabled, Some(pcm))?;
        let pack = pack_for_lang(&lang).ok_or("unknown language")?;
        let models = self.checkout(pack)?;
        let asr_lang = pick_model_lang(&models, &lang);
        let mut job = Transcription::new(&models, &[asr_lang.as_str()], 4);
        job.push(pcm);
        job.finish();
        let mut words = Vec::new();
        for piece in job {
            words.extend(piece);
        }
        let text = join_words(&words);
        let duration = pcm.len() as f32 / 16_000.0;
        self.checkin(pack, models);
        Ok((text, lang, duration))
    }
}

pub struct LiveSession {
    session: Session<'static>,
    models: Arc<Models>,
    pack: String,
    committed: String,
    partial: String,
}

impl LiveSession {
    pub fn start(engine: &Engine, lang: &str) -> Result<Self, String> {
        let pack = pack_for_lang(lang)
            .ok_or_else(|| format!("unknown language {lang}"))?
            .to_string();
        let models = engine.checkout(&pack)?;
        let asr_lang = pick_model_lang(&models, lang);
        let mut opt = Options::default();
        opt.start_lang = asr_lang.clone();
        opt.beam = 4;
        let session = {
            let models_ref: &'static Models = unsafe { &*(&*models as *const Models) };
            Session::new(models_ref, &[asr_lang.as_str()], opt)
        };
        Ok(Self {
            session,
            models,
            pack,
            committed: String::new(),
            partial: String::new(),
        })
    }

    pub fn pack(&self) -> &str {
        &self.pack
    }

    pub fn models(&self) -> Arc<Models> {
        self.models.clone()
    }

    pub fn push(&mut self, pcm: &[f32]) -> Vec<LiveEvent> {
        let events = self.session.push(pcm);
        self.apply(events)
    }

    pub fn finish(&mut self) -> (Vec<LiveEvent>, String) {
        let events = self.session.finish();
        let live = self.apply(events);
        let text = if self.committed.trim().is_empty() {
            self.partial.clone()
        } else {
            self.committed.clone()
        };
        (live, text)
    }

    fn apply(&mut self, events: Vec<Event>) -> Vec<LiveEvent> {
        let mut out = Vec::new();
        for event in events {
            match event {
                Event::Commit(words) => {
                    let piece = join_words(&words);
                    append_text(&mut self.committed, &piece);
                    self.partial.clear();
                    out.push(LiveEvent::Commit(piece));
                    out.push(LiveEvent::Partial(self.committed.clone()));
                }
                Event::Replace(words) => {
                    self.committed = join_words(&words);
                    self.partial.clear();
                    out.push(LiveEvent::Replace(self.committed.clone()));
                    out.push(LiveEvent::Partial(self.committed.clone()));
                }
                Event::Partial { open, tail } => {
                    let mut live = self.committed.clone();
                    append_text(&mut live, &join_words(&open));
                    append_text(&mut live, &join_words(&tail));
                    self.partial = live.clone();
                    out.push(LiveEvent::Partial(live));
                }
                Event::Language(code) => out.push(LiveEvent::Language {
                    code: models::normalize_lang(&code),
                    name: language_name(&code),
                }),
                Event::Eou { .. } => {}
            }
        }
        out
    }
}

fn pick_model_lang(models: &Models, lang: &str) -> String {
    let want = models::normalize_lang(lang);
    let langs = models.langs();
    if let Some(found) = langs.iter().find(|c| models::normalize_lang(c) == want) {
        return (*found).to_string();
    }
    langs.first().copied().unwrap_or("en").to_string()
}

pub fn join_words(words: &[Word]) -> String {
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
