import { useRef, useState } from 'react'
import { Copy, LoaderCircle, Upload } from 'lucide-react'
import { useAppState } from '../app/useAppState'
import { transcribeAudioFile } from '../engine/files'
import { AUDIO_ACCEPT } from '../lib/audio'
import { isRtlText } from '../lib/languages'
import { pushHistory } from '../lib/history'
import { ProgressBar } from '../components/ProgressBar'

type FileResult = { name: string; text: string; language: string }

export function FilesPage() {
  const { config, view, refreshHistory } = useAppState()
  const inputRef = useRef<HTMLInputElement>(null)
  const [status, setStatus] = useState('Drop audio files here, or choose them from disk.')
  const [progress, setProgress] = useState<number | null>(null)
  const [results, setResults] = useState<FileResult[]>([])
  const [busy, setBusy] = useState(false)
  const [copied, setCopied] = useState(false)
  const [dragging, setDragging] = useState(false)

  const transcript = results
    .map((item) => (results.length > 1 ? `${item.name}\n${item.text}` : item.text))
    .join('\n\n')

  async function runFiles(files: FileList | File[]) {
    const list = Array.from(files)
    if (!list.length || busy) return
    if (!view?.ready) {
      setStatus(config.engine === 'cloud' ? 'Cloud recognition is still preparing.' : 'The models are still preparing.')
      return
    }
    setBusy(true)
    setResults([])
    setStatus(list.length > 1 ? `Transcribing ${list.length} files…` : `Transcribing ${list[0].name}…`)
    setProgress(null)
    const next: FileResult[] = []
    try {
      for (const file of list) {
        const result = await transcribeAudioFile(file, config.preferred_languages, (update) => {
          setStatus(update.status)
          setProgress(update.progress)
        }, { engine: config.engine === 'cloud' ? 'cloud' : 'local', language: config.language })
        next.push({ name: file.name, text: result.text, language: result.language })
        setResults([...next])
        if (config.save_history && result.text) {
          await pushHistory(result.text)
          await refreshHistory()
        }
      }
      setStatus(list.length > 1 ? `Transcribed ${list.length} files.` : 'Done.')
      setProgress(null)
    } catch (err) {
      setStatus(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  async function copyTranscript() {
    if (!transcript) return
    setCopied(true)
    setTimeout(() => setCopied(false), 1200)
    try {
      await navigator.clipboard.writeText(transcript)
    } catch {
      setCopied(false)
    }
  }

  return (
    <div className="grid gap-4">
      <div>
        <h1 className="m-0 text-xl font-semibold">Files</h1>
        <p className="mt-1 mb-0 text-sm text-[var(--tc-muted)]">
          Transcribe one or more recordings. Recognition follows the Cloud, Hybrid, or Local choice. Cloud files use 5 credits per minute of audio, rounded up. Hybrid and Local file transcription stay on this device and do not use credits. The browser decoder handles WAV, MP3, M4A, AAC, OGG, OPUS, FLAC, WebM, and other common formats.
        </p>
      </div>

      <section
        className={`rounded-2xl border border-dashed px-6 py-10 text-center ${
          dragging
            ? 'border-[var(--tc-accent)] bg-[var(--tc-accent-soft)]'
            : 'border-[var(--tc-border)] bg-[var(--tc-surface)]'
        }`}
        onDragOver={(event) => {
          event.preventDefault()
          setDragging(true)
        }}
        onDragLeave={() => setDragging(false)}
        onDrop={(event) => {
          event.preventDefault()
          setDragging(false)
          void runFiles(event.dataTransfer.files)
        }}
      >
        <Upload className="mx-auto text-[var(--tc-accent)]" size={28} />
        <p className="mt-3 mb-0 font-medium">Drop files to transcribe</p>
        <p className="mt-1 mb-0 text-sm text-[var(--tc-muted)]">Several files are processed in order.</p>
        <button
          type="button"
          disabled={busy}
          onClick={() => inputRef.current?.click()}
          className="mt-4 rounded-xl bg-[var(--tc-accent)] px-4 py-2 text-sm font-semibold text-white disabled:opacity-50 dark:text-[#003258]"
        >
          {busy ? (
            <span className="inline-flex items-center gap-2">
              <LoaderCircle className="h-4 w-4 tc-spin" />
              Transcribing…
            </span>
          ) : (
            'Choose files'
          )}
        </button>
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
      </section>

      <div className="grid gap-2">
        <p className="m-0 text-sm text-[var(--tc-muted)]">{status}</p>
        {progress != null && <ProgressBar value={progress} />}
      </div>

      <section className="rounded-2xl border border-[var(--tc-border)] bg-[var(--tc-surface)] p-5 shadow-sm">
        <div className="mb-3 flex items-center justify-between">
          <p className="m-0 text-sm font-medium">Transcript</p>
          <button
            type="button"
            onClick={() => void copyTranscript()}
            className="inline-flex items-center gap-2 rounded-lg border border-[var(--tc-border)] px-3 py-1 text-sm"
          >
            <Copy size={14} />
            {copied ? 'Copied' : 'Copy'}
          </button>
        </div>
        {results.length > 1 && (
          <ul className="mb-4 grid gap-2 p-0">
            {results.map((item) => (
              <li key={item.name} className="list-none rounded-xl bg-[var(--tc-surface-2)] px-3 py-2 text-sm">
                <span className="font-medium">{item.name}</span>
                <span className="ml-2 text-[var(--tc-muted)]">{item.language}</span>
              </li>
            ))}
          </ul>
        )}
        <div
          className={`min-h-48 whitespace-pre-wrap leading-7 ${isRtlText(transcript) ? 'text-right' : 'text-left'}`}
          dir={isRtlText(transcript) ? 'rtl' : 'ltr'}
        >
          {transcript || <span className="text-[var(--tc-muted)]">The transcript appears here.</span>}
        </div>
      </section>
    </div>
  )
}
