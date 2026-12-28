import type { Config } from '../lib/app-config'
import { isCloudEngine, preferredLabel, usesCloud } from '../lib/app-config'
import { concatPcm, openMic, rms, type MicHandle } from '../lib/audio'
import { pushHistory } from '../lib/history'
import { languageName, normalizeLang, packForLang } from '../lib/languages'
import { downloadedLanguages, downloadAndUnpack, needsSetup, packReady } from '../lib/models'
import { ensureSession } from '../lib/ensure-session'
import { applyUserCurrentPoints } from '../lib/user-points'
import { isCfSession, startCloudSession, type AnyCloudSession } from './cloud'
import { runtime } from './runtime'
import { fetchServerHealth, type ServerLiveEvent } from './server'
import { appendText, joinWords, type SessionEvent } from './text'

export type DictationView = {
  mode: 'hidden' | 'setup' | 'listening' | 'error'
  status: string
  transcript: string
  language: string
  languageCode: string
  languages: { code: string; name: string }[]
  detectAny: boolean
  idleLang: string
  level: number
  progress: number | null
  progressLabel: string
  ready: boolean
  dictating: boolean
  starting: boolean
  finishing: boolean
}

type Listener = (view: DictationView, fieldText: string) => void

const emptyView = (): DictationView => ({
  mode: 'setup',
  status: 'Preparing models…',
  transcript: '',
  language: 'English',
  languageCode: '',
  languages: [],
  detectAny: false,
  idleLang: 'auto',
  level: 0,
  progress: null,
  progressLabel: '',
  ready: false,
  dictating: false,
  starting: false,
  finishing: false,
})

export class DictationController {
  config: Config
  view: DictationView = emptyView()
  fieldText = ''
  private listener: Listener | null = null
  private historyListeners: (() => void)[] = []
  private committed = ''
  private partial = ''
  private chunks: Float32Array[] = []
  private mic: MicHandle | null = null
  private sessionReady = false
  private sessionLang = 'auto'
  private allowed: string[] = []
  private detectAny = false
  private speechSeen = false
  private lastVoice = 0
  private started = 0
  private detecting = false
  private lastLevelEmit = 0
  private fileWaiters: Array<(msg: Record<string, unknown>) => void> = []
  private cloud: AnyCloudSession | null = null
  private usingLocal = false
  private startSeq = 0
  private finishSeq = 0
  private cloudLive = false

  constructor(config: Config) {
    this.config = config
    runtime.onAsrMessage = (msg) => this.onEngine(msg)
  }

  subscribe(listener: Listener) {
    this.listener = listener
    listener(this.view, this.fieldText)
    return () => {
      if (this.listener === listener) this.listener = null
    }
  }

  onHistory(listener: () => void) {
    this.historyListeners.push(listener)
  }

  setConfig(config: Config) {
    const engineChanged = this.config.engine !== config.engine
    this.config = config
    this.refreshLangs()
    if (engineChanged) void this.boot()
  }

  setFieldText(text: string) {
    this.fieldText = text
    this.emit()
  }

  private emit() {
    this.listener?.(this.view, this.fieldText)
  }

  private setView(patch: Partial<DictationView>) {
    this.view = { ...this.view, ...patch }
    this.emit()
  }

  private refreshLangs() {
    const codes = this.config.preferred_languages.length ? this.config.preferred_languages : ['en']
    let idleLang = this.view.idleLang || 'auto'
    if (idleLang !== 'auto' && !packForLang(idleLang)) {
      idleLang = codes.length === 1 ? codes[0] : 'auto'
    }
    this.setView({
      languages: codes.map((code) => ({ code, name: languageName(code) })),
      idleLang,
      language: this.view.dictating
        ? this.view.language
        : idleLang === 'auto'
          ? preferredLabel(this.config)
          : languageName(idleLang),
      languageCode: this.view.dictating ? this.view.languageCode : idleLang === 'auto' ? '' : idleLang,
    })
  }

  setIdleLanguage(code: string) {
    const idleLang = code === 'auto' ? 'auto' : normalizeLang(code)
    this.setView({
      idleLang,
      detectAny: idleLang === 'auto',
      language: idleLang === 'auto' ? preferredLabel(this.config) : languageName(idleLang),
      languageCode: idleLang === 'auto' ? '' : idleLang,
    })
    if (this.view.dictating) {
      if (idleLang === 'auto') void this.detectAnyLanguage()
      else void this.setLanguage(idleLang)
    }
  }

  async boot(): Promise<void> {
    this.refreshLangs()
    this.usingLocal = this.config.engine === 'local'
    if (isCloudEngine(this.config) || this.config.engine === 'hybrid') {
      await this.bootCloud()
      return
    }
    try {
      const { ensureModels, neededPacks } = await import('../lib/models')
      const packs = neededPacks(this.config.preferred_languages)
      this.setView({
        status: `Preparing shared models and ${packs.join(', ')}…`,
        mode: 'setup',
      })
      await ensureModels(
        this.config.preferred_languages,
        (progress) => {
          const total = progress.total ?? 0
          this.setView({
            mode: 'setup',
            status: `Downloading ${progress.label}`,
            progress: total > 0 ? progress.got / total : null,
            progressLabel: `${(progress.got / 1e6).toFixed(1)} / ${total > 0 ? (total / 1e6).toFixed(1) : '?'} MB`,
          })
        },
        (status) => this.setView({ status, mode: 'setup' }),
      )
      await runtime.boot((status) => this.setView({ status }))
      const first = this.config.preferred_languages[0] ?? 'en'
      await runtime.ensureLang(first)
      this.setView({
        mode: 'hidden',
        status: 'Ready',
        ready: true,
        progress: null,
        progressLabel: '',
        language: this.view.idleLang === 'auto' ? preferredLabel(this.config) : languageName(this.view.idleLang),
      })
    } catch (err) {
      this.setView({
        mode: 'error',
        status: err instanceof Error ? err.message : String(err),
        ready: false,
      })
    }
  }

  private async bootCloud(): Promise<void> {
    this.setView({
      mode: 'setup',
      status: 'Connecting to cloud recognition…',
      ready: false,
      progress: null,
      progressLabel: '',
    })
    try {
      const health = await fetchServerHealth()
      if (!health.ready) throw new Error('Cloud recognition is still preparing.')
      this.setView({
        mode: 'hidden',
        status: 'Ready',
        ready: true,
        progress: null,
        progressLabel: '',
        language: this.view.idleLang === 'auto' ? preferredLabel(this.config) : languageName(this.view.idleLang),
      })
    } catch (err) {
      this.setView({
        mode: 'error',
        status: err instanceof Error ? err.message : String(err),
        ready: false,
      })
    }
  }

  async afterModelsChanged(): Promise<void> {
    if (this.view.dictating) await this.cancel()
    if (isCloudEngine(this.config) || this.config.engine === 'hybrid') {
      await this.boot()
      return
    }
    runtime.reset()
    if (await needsSetup(this.config.preferred_languages)) {
      this.setView({
        mode: 'setup',
        ready: false,
        status: 'Some models are missing. Download them to continue.',
        progress: null,
        progressLabel: '',
      })
      return
    }
    await this.boot()
  }

  async start(): Promise<void> {
    if (!this.view.ready) {
      this.setView({ mode: 'setup', status: 'The models are still preparing.' })
      return
    }
    if (this.view.finishing) return
    if (this.view.starting) {
      await this.cancel()
      return
    }
    if (this.view.dictating) {
      await this.finish()
      return
    }
    const seq = ++this.startSeq
    this.committed = ''
    this.partial = ''
    this.chunks = []
    this.sessionReady = false
    this.speechSeen = false
    this.cloudLive = false
    this.detectAny = this.view.idleLang === 'auto'
    this.usingLocal = this.config.engine === 'local'
    this.sessionLang = this.view.idleLang !== 'auto' ? this.view.idleLang : 'auto'
    this.started = performance.now()
    this.lastVoice = this.started
    this.setView({
      mode: 'listening',
      dictating: true,
      starting: true,
      transcript: '',
      detectAny: this.detectAny,
      level: 0,
      status: 'Starting microphone…',
      languageCode: this.sessionLang === 'auto' ? '' : this.sessionLang,
      language: this.sessionLang === 'auto' ? 'Detecting…' : languageName(this.sessionLang),
    })
    try {
      const micPromise = openMic((pcm) => this.onAudio(pcm), true)
      const sessionPromise = usesCloud(this.config) ? ensureSession() : Promise.resolve()
      this.allowed =
        this.view.idleLang !== 'auto'
          ? [this.view.idleLang]
          : usesCloud(this.config)
            ? this.config.preferred_languages
            : await downloadedLanguages()
      if (this.allowed.length === 0) {
        this.allowed = this.config.preferred_languages.length ? this.config.preferred_languages : ['en']
      }
      if (this.view.idleLang === 'auto' && this.allowed.length === 1 && !usesCloud(this.config)) {
        this.sessionLang = this.allowed[0]
      }
      await sessionPromise
      if (seq !== this.startSeq) {
        this.mic = await micPromise.catch(() => null)
        this.stopMic()
        return
      }
      this.mic = await micPromise
      if (seq !== this.startSeq) {
        this.stopMic()
        return
      }
      this.setView({
        starting: false,
        status: usesCloud(this.config)
          ? 'Connecting to cloud recognition…'
          : this.sessionLang === 'auto'
            ? 'Listening… detecting language'
            : 'Listening…',
        languageCode: this.sessionLang === 'auto' ? '' : this.sessionLang,
        language: this.sessionLang === 'auto' ? 'Detecting…' : languageName(this.sessionLang),
      })
      if (usesCloud(this.config)) {
        await this.startCloud(this.sessionLang)
        if (seq !== this.startSeq) {
          this.cloud?.cancel()
          this.cloud = null
          this.stopMic()
          return
        }
        this.cloudLive = true
        if (this.cloud) {
          for (const chunk of this.chunks) this.cloud.push(chunk)
        }
        this.setView({
          status: this.sessionLang === 'auto' ? 'Listening… detecting language' : 'Listening…',
        })
        if (this.config.engine === 'hybrid') {
          void this.prepareLocalThenSwitch()
        }
      } else if (this.sessionLang !== 'auto') {
        await this.beginLanguage(this.sessionLang)
      }
    } catch (err) {
      if (seq !== this.startSeq) return
      this.stopMic()
      this.cloud?.cancel()
      this.cloud = null
      this.cloudLive = false
      this.setView({
        mode: 'error',
        dictating: false,
        starting: false,
        finishing: false,
        level: 0,
        status: err instanceof Error ? err.message : 'No microphone found',
      })
    }
  }

  private async startCloud(language: string) {
    this.cloud?.cancel()
    const auto = language === 'auto'
    const session = await startCloudSession({
      language,
      languages: this.detectAny ? [] : this.allowed,
      auto,
    })
    session.onEvent = (event) => this.onCloudEvent(event)
    if (isCfSession(session)) {
      session.onAsrEvents = (events) => {
        if (!this.usingLocal) this.applyEvents(events)
      }
    }
    this.cloud = session
    this.sessionReady = true
  }

  private async prepareLocalThenSwitch(): Promise<void> {
    try {
      const { ensureModels, neededPacks } = await import('../lib/models')
      const packs = neededPacks(this.config.preferred_languages)
      this.setView({
        status: this.view.status || `Downloading ${packs.join(', ')} for local recognition…`,
      })
      await ensureModels(
        this.config.preferred_languages,
        (progress) => {
          if (this.usingLocal || !this.view.dictating) return
          const total = progress.total ?? 0
          this.setView({
            progress: total > 0 ? progress.got / total : null,
            progressLabel: `${(progress.got / 1e6).toFixed(1)} / ${total > 0 ? (total / 1e6).toFixed(1) : '?'} MB`,
            status: `Downloading ${progress.label}`,
          })
        },
        (status) => {
          if (!this.usingLocal && this.view.dictating) this.setView({ status })
        },
      )
      if (!this.view.dictating || this.config.engine !== 'hybrid') return
      await runtime.boot((status) => {
        if (!this.usingLocal && this.view.dictating) this.setView({ status })
      })
      const first = this.sessionLang !== 'auto' ? this.sessionLang : this.config.preferred_languages[0] ?? 'en'
      await runtime.ensureLang(first)
      if (!this.view.dictating || this.config.engine !== 'hybrid' || this.usingLocal) return
      await this.switchToLocal()
    } catch (err) {
      if (this.view.dictating) {
        this.setView({
          status: err instanceof Error ? err.message : String(err),
          progress: null,
          progressLabel: '',
        })
      }
    }
  }

  private async switchToLocal(): Promise<void> {
    if (this.usingLocal || !this.view.dictating) return
    this.usingLocal = true
    this.cloudLive = false
    const cloud = this.cloud
    this.cloud = null
    cloud?.close()
    this.committed = ''
    this.partial = ''
    const audio = concatPcm(this.chunks)
    this.setView({ progress: null, progressLabel: '', status: 'Listening on this device' })
    if (this.sessionLang === 'auto') {
      this.sessionReady = false
      if (audio.length) await this.maybeDetect()
      return
    }
    await this.beginLanguage(this.sessionLang, audio.length ? audio : undefined)
  }

  private onCloudEvent(event: ServerLiveEvent) {
    if (event.type === 'error') {
      this.setView({
        mode: 'error',
        status: event.message || 'Cloud recognition error',
        dictating: false,
        starting: false,
        finishing: false,
      })
      this.cloudLive = false
      this.stopMic()
      this.cloud?.close()
      this.cloud = null
      return
    }
    if (event.type === 'billing') {
      if (typeof event.remainingPoints === 'number') applyUserCurrentPoints(event.remainingPoints)
      return
    }
    if (event.type === 'language' && event.code) {
      const lang = normalizeLang(event.code)
      this.sessionLang = lang
      this.setView({ languageCode: lang, language: event.name || languageName(lang) })
    }
    if ((event.type === 'partial' || event.type === 'replace' || event.type === 'commit') && event.text != null) {
      this.partial = event.text
      this.setView({ transcript: event.text })
    }
    if (event.type === 'end' && event.text) {
      this.partial = event.text
      this.setView({ transcript: event.text })
    }
  }

  private onAudio(pcm: Float32Array) {
    if (!this.view.dictating) return
    this.chunks.push(pcm)
    const level = rms(pcm)
    const now = performance.now()
    if (now - this.lastLevelEmit > 70) {
      this.lastLevelEmit = now
      this.setView({ level })
    }
    if (level > 0.015) {
      this.speechSeen = true
      this.lastVoice = now
    }
    if (this.cloudLive && this.cloud) {
      this.cloud.push(pcm)
    } else if (!this.sessionReady && this.sessionLang === 'auto') {
      void this.maybeDetect()
      return
    } else if (this.sessionReady) {
      runtime.pushAudio(pcm)
    }
    if (
      this.config.auto_stop &&
      this.speechSeen &&
      this.sessionReady &&
      (now - this.lastVoice) / 1000 > this.config.silence_seconds &&
      (now - this.started) / 1000 > 1.2
    ) {
      void this.finish()
    }
  }

  private async maybeDetect() {
    if (this.detecting || this.sessionReady) return
    const audio = concatPcm(this.chunks)
    const elapsed = (performance.now() - this.started) / 1000
    const enough = audio.length >= 16000 && this.speechSeen
    const timeout = elapsed > 3.5 && audio.length > 8000
    if (!enough && !timeout) return
    this.detecting = true
    try {
      const guess = await runtime.detect(audio, this.detectAny ? [] : this.allowed, timeout)
      const confident = !!guess && guess.p >= 0.58
      if (!confident && !timeout) return
      const detected = this.pickLang(guess?.lang)
      await this.beginLanguage(detected, audio)
    } finally {
      this.detecting = false
    }
  }

  private pickLang(code?: string): string {
    const lang = code ? normalizeLang(code) : ''
    if (lang && packForLang(lang) && (this.detectAny || this.allowed.length === 0 || this.allowed.includes(lang))) {
      return lang
    }
    if (this.allowed.includes('en')) return 'en'
    return this.allowed[0] ?? 'en'
  }

  private async beginLanguage(lang: string, replay?: Float32Array) {
    const pack = packForLang(lang)
    if (pack && !(await packReady(pack))) {
      this.setView({ status: `Downloading ${pack}.tzf.gz…` })
      await downloadAndUnpack(`${pack}.tzf.gz`, (progress) => {
        const total = progress.total ?? 0
        this.setView({
          progress: total > 0 ? progress.got / total : null,
          progressLabel: `${progress.label} ${(progress.got / 1e6).toFixed(1)} MB`,
        })
      })
    }
    const file = await runtime.ensureLang(lang)
    this.sessionLang = lang
    this.sessionReady = true
    this.setView({
      languageCode: lang,
      language: languageName(lang),
      status: this.view.finishing ? this.view.status : 'Listening…',
      progress: null,
      progressLabel: '',
    })
    if (replay && replay.length) {
      runtime.replay(file, lang, lang, [replay], false)
    } else {
      runtime.startSession(file, lang, lang)
      for (const chunk of this.chunks) runtime.pushAudio(chunk)
    }
  }

  async setLanguage(code: string): Promise<void> {
    if (!this.view.dictating) return
    const lang = normalizeLang(code)
    if (!packForLang(lang) || (this.sessionReady && this.sessionLang === lang)) return
    this.setView({ status: `Switching to ${languageName(lang)}…` })
    this.committed = ''
    this.partial = ''
    if (usesCloud(this.config) && !this.usingLocal) {
      this.sessionLang = lang
      await this.startCloud(lang)
      this.setView({ languageCode: lang, language: languageName(lang), status: 'Listening…' })
      return
    }
    const audio = concatPcm(this.chunks)
    await this.beginLanguage(lang, audio)
  }

  async detectAnyLanguage(): Promise<void> {
    if (!this.view.dictating) return
    this.detectAny = true
    if (usesCloud(this.config) && !this.usingLocal) {
      this.sessionLang = 'auto'
      this.setView({ detectAny: true, status: 'Detecting language…', language: 'Detecting…', languageCode: '' })
      await this.startCloud('auto')
      return
    }
    this.allowed = await downloadedLanguages()
    this.setView({ detectAny: true, status: 'Detecting among downloaded languages…' })
    const audio = concatPcm(this.chunks)
    const guess = await runtime.detect(audio, this.allowed, true)
    await this.setLanguage(this.pickLang(guess?.lang))
  }

  async finish(): Promise<void> {
    if (this.view.starting) {
      await this.cancel()
      return
    }
    if (this.view.finishing) return
    if (!this.view.dictating && this.view.mode !== 'listening') return
    const seq = ++this.finishSeq
    this.stopMic()
    this.cloudLive = false
    const preview = (this.view.transcript || this.partial || this.committed).trim()
    this.setView({
      finishing: true,
      dictating: false,
      starting: false,
      level: 0,
      status: 'Finishing…',
      transcript: preview,
    })
    try {
      if (this.cloud) {
        const end = await this.cloud.finishAndWait()
        if (seq !== this.finishSeq) return
        this.cloud.close()
        this.cloud = null
        if (end.text) this.partial = end.text
      } else {
        if (!this.sessionReady) {
          const audio = concatPcm(this.chunks)
          if (audio.length) {
            const guess = await runtime.detect(audio, this.allowed, true)
            if (seq !== this.finishSeq) return
            await this.beginLanguage(this.pickLang(guess?.lang), audio)
          }
        }
        if (seq !== this.finishSeq) return
        await new Promise<void>((resolve) => {
          const prev = runtime.onAsrMessage
          runtime.onAsrMessage = (msg) => {
            prev?.(msg)
            if (msg.type === 'stopped') resolve()
          }
          runtime.stopSession()
          setTimeout(resolve, 4000)
        })
        runtime.onAsrMessage = (msg) => this.onEngine(msg)
      }
    } catch {
      /* keep whatever text already arrived */
    }
    if (seq !== this.finishSeq) return
    const text = (this.partial || this.committed || preview).trim()
    if (text) this.fieldText = appendText(this.fieldText, text)
    this.setView({
      mode: 'hidden',
      dictating: false,
      starting: false,
      finishing: false,
      transcript: text,
      level: 0,
      status: 'Ready',
    })
    this.committed = ''
    this.partial = ''
    this.chunks = []
    if (this.config.save_history && text) {
      await pushHistory(text)
      this.historyListeners.forEach((fn) => fn())
    }
  }

  async cancel(): Promise<void> {
    if (!this.view.dictating && !this.view.starting && !this.view.finishing) return
    this.startSeq++
    this.finishSeq++
    this.cloudLive = false
    this.stopMic()
    if (this.cloud) {
      this.cloud.cancel()
      this.cloud = null
    } else {
      runtime.stopSession()
    }
    const keep = this.view.finishing
      ? (this.view.transcript || this.partial || this.committed).trim()
      : ''
    if (keep) this.fieldText = appendText(this.fieldText, keep)
    this.committed = ''
    this.partial = ''
    this.chunks = []
    this.setView({
      mode: 'hidden',
      dictating: false,
      starting: false,
      finishing: false,
      transcript: keep,
      level: 0,
      status: 'Ready',
    })
  }

  private stopMic() {
    this.mic?.stop()
    this.mic = null
  }

  private onEngine(msg: Record<string, unknown>) {
    if (msg.type === 'error') {
      this.setView({ mode: 'error', status: String(msg.text ?? 'Recognition error'), dictating: false, starting: false, finishing: false })
      this.stopMic()
      return
    }
    if (msg.type === 'events') {
      if (msg.reset) {
        this.committed = ''
        this.partial = ''
      }
      this.applyEvents((msg.ev as SessionEvent[]) ?? [])
    }
    this.fileWaiters.forEach((fn) => fn(msg))
  }

  waitFileMessage(fn: (msg: Record<string, unknown>) => void): () => void {
    this.fileWaiters.push(fn)
    return () => {
      this.fileWaiters = this.fileWaiters.filter((item) => item !== fn)
    }
  }

  private applyEvents(events: SessionEvent[]) {
    for (const event of events) {
      if (event.type === 'commit') {
        this.committed = appendText(this.committed, joinWords(event.words))
        this.partial = ''
      } else if (event.type === 'replace') {
        this.committed = joinWords(event.words)
        this.partial = ''
      } else if (event.type === 'partial') {
        let live = this.committed
        live = appendText(live, joinWords(event.open ?? []))
        live = appendText(live, joinWords(event.tail ?? []))
        this.partial = live
      } else if (event.type === 'language' && event.lang) {
        const lang = normalizeLang(event.lang)
        this.sessionLang = lang
        this.setView({ languageCode: lang, language: languageName(lang) })
      }
    }
    const shown = this.partial || this.committed
    this.setView({ transcript: shown || (this.view.dictating ? '' : this.view.transcript) })
  }
}
