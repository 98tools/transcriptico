import { useEffect, useRef, useState } from 'react'
import { Copy, LoaderCircle, Mic, Square, Upload } from 'lucide-react'
import { useAppState } from '../app/useAppState'
import { transcribeAudioFile } from '../engine/files'
import { appendText } from '../engine/text'
import { AUDIO_ACCEPT } from '../lib/audio'
import { normalizeConfig, saveConfig, type EngineMode } from '../lib/app-config'
import { LANGUAGES, isRtlText } from '../lib/languages'
import { pushHistory } from '../lib/history'
import { EngineToggle } from '../components/EngineToggle'
import { ModelsPanel } from '../components/ModelsPanel'
import { ProgressBar } from '../components/ProgressBar'

export function DictatePage() {
  const { view, field, setField, controller, config, setConfig, refreshHistory, bootError } = useAppState()
  const inputRef = useRef<HTMLInputElement>(null)
  const [fileStatus, setFileStatus] = useState('')
  const [fileProgress, setFileProgress] = useState<number | null>(null)
  const [busy, setBusy] = useState(false)
  const [dragging, setDragging] = useState(false)
  const [copied, setCopied] = useState(false)
  const [arming, setArming] = useState(false)
  const [closing, setClosing] = useState(false)

  const starting = arming || !!view?.starting
  const finishing = closing || !!view?.finishing
  const dictating = !!view?.dictating
  const live = ((dictating && !starting) || finishing) ? view?.transcript ?? '' : ''
  const shown = live ? appendText(field, live) : field
  const rtl = isRtlText(shown)
  const ready = !!view?.ready
  const idleLang = view?.idleLang ?? 'auto'
  const level = Math.min(1, (view?.level ?? 0) * 8)

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && (dictating || finishing)) {
        event.preventDefault()
        setClosing(false)
        setArming(false)
        void controller?.cancel()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [controller, dictating, finishing])

  useEffect(() => {
    if (view?.starting || (view && !view.dictating)) setArming(false)
    if (view?.finishing || (view && !view.dictating && !view.finishing)) setClosing(false)
  }, [view])

  function chooseEngine(engine: EngineMode) {
    if (engine === config.engine) return
    const next = normalizeConfig({ ...config, engine })
    setConfig(next)
    void saveConfig(next)
  }

  function chooseLanguage(code: string) {
    if (code === 'auto') {
      controller?.setIdleLanguage('auto')
      return
    }
    const next = normalizeConfig({
      ...config,
      language: code,
      preferred_languages: [code],
    })
    setConfig(next)
    controller?.setIdleLanguage(code)
    void saveConfig(next)
    void controller?.boot()
  }

  async function copyShown() {
    if (!shown) return
    setCopied(true)
    setTimeout(() => setCopied(false), 1200)
    try {
      await navigator.clipboard.writeText(shown)
    } catch {
      setCopied(false)
    }
  }

  async function runFiles(files: FileList | File[]) {
    const list = Array.from(files)
    if (!list.length || busy || dictating || finishing) return
    if (!ready) {
      setFileStatus(config.engine === 'cloud' ? 'Cloud recognition is still preparing.' : 'The speech models are still preparing.')
      return
    }
    setBusy(true)
    setFileStatus(list.length > 1 ? `Transcribing ${list.length} files…` : `Transcribing ${list[0].name}…`)
    setFileProgress(null)
    try {
      let nextField = field
      for (const file of list) {
        const result = await transcribeAudioFile(file, config.preferred_languages, (update) => {
          setFileStatus(update.status)
          setFileProgress(update.progress)
        }, { engine: config.engine, language: idleLang })
        if (result.text) {
          nextField = appendText(nextField, list.length > 1 ? `${file.name}\n${result.text}` : result.text)
          setField(nextField)
          if (config.save_history) {
            await pushHistory(result.text)
            await refreshHistory()
          }
        }
      }
      setFileStatus(list.length > 1 ? `Done. Transcribed ${list.length} files.` : 'Done.')
      setFileProgress(null)
    } catch (err) {
      setFileStatus(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  const status =
    bootError ||
    fileStatus ||
    (view?.mode === 'error' ? view.status : '') ||
    (view?.mode === 'setup' ? view.status : '') ||
    (starting ? (view?.starting ? view.status : 'Starting microphone…') : '') ||
    (finishing ? (view?.finishing ? view.status : 'Finishing…') : '') ||
    (dictating ? view?.status : '') ||
    (ready ? 'Ready.' : view?.status ?? 'Loading…')

  const statusTone =
    bootError || view?.mode === 'error'
      ? 'text-[var(--tc-danger)]'
      : starting || finishing || dictating
        ? 'text-[var(--tc-accent)]'
        : 'text-[var(--tc-muted)]'

  return (
    <div
      onDragOver={(event) => {
        event.preventDefault()
        setDragging(true)
      }}
      onDragLeave={(event) => {
        if (event.currentTarget.contains(event.relatedTarget as Node)) return
        setDragging(false)
      }}
      onDrop={(event) => {
        event.preventDefault()
        setDragging(false)
        void runFiles(event.dataTransfer.files)
      }}
    >
      <div className="flex flex-wrap items-center justify-between gap-3">
        <EngineToggle value={config.engine} disabled={dictating || finishing || busy} onChange={chooseEngine} />
        <select
          value={idleLang}
          disabled={dictating || finishing || busy}
          onChange={(event) => chooseLanguage(event.target.value)}
          className="min-w-[200px] flex-1 rounded-xl border border-[var(--tc-border)] bg-[var(--tc-surface)] px-3 py-2 text-sm sm:max-w-[280px] sm:flex-none"
        >
          <option value="auto">Auto-detect language</option>
          {LANGUAGES.map((lang) => (
            <option key={lang.code} value={lang.code}>
              {lang.name}
            </option>
          ))}
        </select>
      </div>

      <section className="mt-5 rounded-2xl border border-[var(--tc-border)] bg-[var(--tc-surface)] px-4 py-6 text-center shadow-sm">
        <button
          type="button"
          disabled={(!ready && view?.mode !== 'error') || busy || finishing}
          onClick={() => {
            if (view?.mode === 'error') {
              void controller?.boot()
              return
            }
            if (starting) {
              setArming(false)
              void controller?.cancel()
              return
            }
            if (dictating) {
              setClosing(true)
              void controller?.finish()
              return
            }
            setArming(true)
            void controller?.start()
          }}
          className={`mx-auto flex h-20 w-20 items-center justify-center rounded-full text-white shadow-md disabled:opacity-50 ${
            starting || finishing
              ? 'bg-[var(--tc-accent)]'
              : dictating
                ? 'tc-listening bg-[var(--tc-danger)]'
                : 'bg-[var(--tc-accent)]'
          }`}
          aria-label={view?.mode === 'error' ? 'Retry' : starting ? 'Cancel' : finishing ? 'Finishing' : dictating ? 'Done' : 'Dictate'}
          aria-busy={starting || finishing}
        >
          {starting || finishing ? (
            <LoaderCircle className="h-8 w-8 tc-spin" />
          ) : dictating ? (
            <Square className="h-7 w-7 fill-current" />
          ) : (
            <Mic className="h-8 w-8" />
          )}
        </button>
        <p className="mt-3 mb-0 text-base font-semibold">
          {view?.mode === 'error' ? 'Retry' : starting ? 'Starting…' : finishing ? 'Finishing…' : dictating ? 'Done' : 'Dictate'}
        </p>
        <p className={`mt-1 mb-0 min-h-5 text-sm ${statusTone}`}>
          {status}
          {view?.progressLabel ? ` ${view.progressLabel}` : ''}
        </p>
        {dictating && !starting && (
          <div className="mx-auto mt-3 h-1.5 w-40 overflow-hidden rounded-full bg-[var(--tc-surface-2)]">
            <div className="h-full rounded-full bg-[var(--tc-danger)] transition-[width] duration-75" style={{ width: `${Math.max(8, Math.round(level * 100))}%` }} />
          </div>
        )}
        {dictating && !starting && view?.language && (
          <p className="mt-2 mb-0 text-xs tabular-nums text-[var(--tc-muted)]">{view.language}</p>
        )}
        {(dictating || finishing) && (
          <div className="mt-4 flex flex-wrap items-center justify-center gap-2">
            <button
              type="button"
              disabled={starting || finishing}
              onClick={() => {
                setClosing(true)
                void controller?.finish()
              }}
              className="rounded-lg bg-[var(--tc-accent)] px-3 py-1.5 text-sm font-medium text-white disabled:opacity-50 dark:text-[#003258]"
            >
              Done
            </button>
            <button
              type="button"
              onClick={() => {
                setClosing(false)
                setArming(false)
                void controller?.cancel()
              }}
              className="rounded-lg border border-[var(--tc-border)] px-3 py-1.5 text-sm"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={!shown}
              onClick={() => void copyShown()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--tc-border)] px-3 py-1.5 text-sm disabled:opacity-50"
            >
              <Copy className="h-3.5 w-3.5" />
              {copied ? 'Copied' : 'Copy'}
            </button>
          </div>
        )}
        {((view?.mode === 'setup' && (view.progress != null || /download|prepar|loading/i.test(view.status))) || fileProgress != null) && (
          <div className="mx-auto mt-3 max-w-sm">
            <ProgressBar value={fileProgress ?? view?.progress ?? null} />
          </div>
        )}
      </section>

      <section
        className={`mt-4 overflow-hidden rounded-2xl border bg-[var(--tc-surface)] shadow-sm ${
          dragging ? 'border-[var(--tc-accent)]' : 'border-[var(--tc-border)]'
        }`}
      >
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--tc-border)] px-4 py-2.5">
          <p className="m-0 text-sm font-medium">Transcript</p>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              disabled={busy || dictating || finishing}
              onClick={() => inputRef.current?.click()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--tc-border)] px-2.5 py-1.5 text-sm disabled:opacity-50"
            >
              <Upload className="h-3.5 w-3.5" />
              File
            </button>
            <button
              type="button"
              disabled={!shown}
              onClick={() => void copyShown()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--tc-border)] px-2.5 py-1.5 text-sm disabled:opacity-50"
            >
              <Copy className="h-3.5 w-3.5" />
              {copied ? 'Copied' : 'Copy'}
            </button>
            <button
              type="button"
              disabled={!shown || dictating || finishing}
              onClick={() => {
                setField('')
                setFileStatus('')
              }}
              className="rounded-lg border border-[var(--tc-border)] px-2.5 py-1.5 text-sm disabled:opacity-50"
            >
              Clear
            </button>
          </div>
        </div>
        <textarea
          value={shown}
          readOnly={dictating || finishing || busy}
          onChange={(event) => setField(event.target.value)}
          placeholder="Speak, or drop an audio or video file here."
          dir={rtl ? 'rtl' : 'ltr'}
          className={`min-h-[220px] w-full resize-y bg-transparent px-4 py-3.5 text-[17px] leading-[1.65] outline-none placeholder:text-[var(--tc-muted)] ${
            rtl ? 'text-right' : 'text-left'
          }`}
          style={{ maxHeight: '60vh' }}
        />
      </section>

      <input
        ref={inputRef}
        type="file"
        accept={AUDIO_ACCEPT}
        multiple
        className="hidden"
        onChange={(event) => {
          if (event.target.files) void runFiles(event.target.files)
          event.target.value = ''
        }}
      />

      {config.engine !== 'cloud' && <ModelsPanel />}
    </div>
  )
}
