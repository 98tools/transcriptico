import { useEffect, useRef, useState } from 'react'
import { ArrowLeftRight, Cloud, Laptop } from 'lucide-react'
import { useAppState } from '../app/useAppState'
import { transcribeAudioFile } from '../engine/files'
import { appendText } from '../engine/text'
import { AUDIO_ACCEPT } from '../lib/audio'
import { saveConfig, type EngineMode } from '../lib/app-config'
import { LANGUAGES, isRtlText } from '../lib/languages'
import { pushHistory } from '../lib/history'
import { ModelsPanel } from '../components/ModelsPanel'
import { ProgressBar } from '../components/ProgressBar'

const ENGINE_OPTIONS = [
  { engine: 'cloud', label: 'Cloud', Icon: Cloud },
  { engine: 'hybrid', label: 'Hybrid', Icon: ArrowLeftRight },
  { engine: 'local', label: 'Local', Icon: Laptop },
] as const satisfies ReadonlyArray<{ engine: EngineMode; label: string; Icon: typeof Cloud }>

export function DictatePage() {
  const { view, field, setField, controller, config, setConfig, refreshHistory, bootError } = useAppState()
  const inputRef = useRef<HTMLInputElement>(null)
  const [fileStatus, setFileStatus] = useState('')
  const [fileProgress, setFileProgress] = useState<number | null>(null)
  const [busy, setBusy] = useState(false)
  const [dragging, setDragging] = useState(false)

  const dictating = !!view?.dictating
  const live = dictating ? view?.transcript ?? '' : ''
  const shown = live ? appendText(field, live) : field
  const rtl = isRtlText(shown)
  const ready = !!view?.ready
  const idleLang = view?.idleLang ?? 'auto'

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && dictating) {
        event.preventDefault()
        void controller?.cancel()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [controller, dictating])

  async function chooseEngine(engine: EngineMode) {
    if (engine === config.engine) return
    const next = await saveConfig({ ...config, engine })
    setConfig(next)
  }

  async function chooseLanguage(code: string) {
    if (code === 'auto') {
      controller?.setIdleLanguage('auto')
      return
    }
    const next = await saveConfig({
      ...config,
      language: code,
      preferred_languages: [code],
    })
    setConfig(next)
    controller?.setIdleLanguage(code)
    await controller?.boot()
  }

  async function runFiles(files: FileList | File[]) {
    const list = Array.from(files)
    if (!list.length || busy || dictating) return
    if (!ready) {
      setFileStatus(config.engine === 'cloud' ? 'Cloud recognition is still preparing.' : 'The speech models are still preparing.')
      return
    }
    setBusy(true)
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
    (dictating ? view?.status : '') ||
    (ready ? 'Ready.' : view?.status ?? 'Loading…')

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
      <div className="mt-[18px] mb-3 flex flex-wrap items-center gap-2.5">
        <div className="inline-flex overflow-hidden rounded-lg border border-[#e4e3df] dark:border-[#2e2e2b]">
          {ENGINE_OPTIONS.map(({ engine, label, Icon }) => (
            <button
              key={engine}
              type="button"
              disabled={dictating || busy}
              onClick={() => void chooseEngine(engine)}
              className={`inline-flex items-center gap-1.5 px-3 py-[7px] text-[15px] disabled:opacity-50 ${
                config.engine === engine
                  ? 'bg-[#2f6fde] text-white'
                  : 'bg-white text-[#1c1c1a] dark:bg-[#1e1e1c] dark:text-[#ececea]'
              }`}
            >
              <Icon className="h-4 w-4" aria-hidden="true" />
              {label}
            </button>
          ))}
        </div>

        <button
          type="button"
          disabled={(!ready && view?.mode !== 'error') || busy}
          onClick={() => {
            if (view?.mode === 'error') {
              void controller?.boot()
              return
            }
            void controller?.start()
          }}
          className={`rounded-lg border px-3 py-[7px] text-[15px] text-white disabled:opacity-50 ${
            dictating
              ? 'border-[#c23b2b] bg-[#c23b2b]'
              : 'border-[#2f6fde] bg-[#2f6fde]'
          }`}
        >
          {view?.mode === 'error' ? 'Retry' : dictating ? '■ Stop' : '● Record'}
        </button>

        <select
          value={idleLang}
          disabled={dictating || busy}
          onChange={(event) => void chooseLanguage(event.target.value)}
          className="min-w-[220px] flex-1 rounded-lg border border-[#e4e3df] bg-white px-3 py-[7px] text-[15px] dark:border-[#2e2e2b] dark:bg-[#1e1e1c]"
        >
          <option value="auto">Auto-detect language</option>
          {LANGUAGES.map((lang) => (
            <option key={lang.code} value={lang.code}>
              {lang.name}
            </option>
          ))}
        </select>

        <button
          type="button"
          disabled={busy || dictating}
          onClick={() => inputRef.current?.click()}
          className="rounded-lg border border-[#e4e3df] bg-white px-3 py-[7px] text-[15px] disabled:opacity-50 dark:border-[#2e2e2b] dark:bg-[#1e1e1c]"
        >
          Transcribe a file…
        </button>

        <button
          type="button"
          disabled={!shown || dictating}
          onClick={() => {
            setField('')
            setFileStatus('')
          }}
          className="rounded-lg border border-[#e4e3df] bg-white px-3 py-[7px] text-[15px] disabled:opacity-50 dark:border-[#2e2e2b] dark:bg-[#1e1e1c]"
        >
          Clear
        </button>
      </div>

      <p className="my-2 min-h-5 text-[13px] text-[#6b6b66] dark:text-[#a3a39d]">
        {status}
        {view?.progressLabel ? ` ${view.progressLabel}` : ''}
      </p>
      {((view?.mode === 'setup' && (view.progress != null || /download|prepar|loading/i.test(view.status))) || fileProgress != null) && (
        <div className="mb-2">
          <ProgressBar value={fileProgress ?? view?.progress ?? null} />
        </div>
      )}
      {dictating && view?.language && (
        <p className="-mt-1 mb-2 text-[12px] tabular-nums text-[#6b6b66] dark:text-[#a3a39d]">{view.language}</p>
      )}

      <textarea
        value={shown}
        readOnly={dictating || busy}
        onChange={(event) => setField(event.target.value)}
        placeholder="Transcript appears here. Record, or drop an audio or video file on the page."
        dir={rtl ? 'rtl' : 'ltr'}
        className={`min-h-[200px] w-full resize-y rounded-[10px] border bg-white px-4 py-3.5 text-[17px] leading-[1.6] outline-none placeholder:text-[#a3a39d] dark:bg-[#1e1e1c] ${
          dragging ? 'border-[#2f6fde]' : 'border-[#e4e3df] dark:border-[#2e2e2b]'
        } ${rtl ? 'text-right' : 'text-left'}`}
        style={{ maxHeight: '60vh' }}
      />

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
