import { useRef, useState } from 'react'
import { Copy, Upload } from 'lucide-react'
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
      setStatus('The models are still preparing.')
      return
    }
    setBusy(true)
    setResults([])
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
    await navigator.clipboard.writeText(transcript)
    setCopied(true)
    setTimeout(() => setCopied(false), 1200)
  }

  return (
    <div className="grid gap-5">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Files</h1>
        <p className="mt-1 text-sm text-zinc-500">
          Transcribe one or more recordings. Recognition follows the Local, Hybrid, or Cloud choice in Settings. The browser decoder handles WAV, MP3, M4A, AAC, OGG, OPUS, FLAC, WebM, and other common formats.
        </p>
      </div>

      <section
        className={`rounded-3xl border border-dashed p-8 text-center ${
          dragging
            ? 'border-teal-500 bg-teal-50 dark:bg-teal-950'
            : 'border-zinc-300 bg-white dark:border-zinc-700 dark:bg-zinc-900'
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
        <Upload className="mx-auto text-teal-600" size={28} />
        <p className="mt-3 font-medium">Drop files to transcribe</p>
        <p className="mt-1 text-sm text-zinc-500">Several files are processed in order. Nothing is uploaded.</p>
        <button
          type="button"
          disabled={busy}
          onClick={() => inputRef.current?.click()}
          className="mt-4 rounded-xl bg-teal-600 px-4 py-2 text-sm font-semibold text-white disabled:opacity-50"
        >
          Choose files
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
        <p className="text-sm text-zinc-500">{status}</p>
        {progress != null && <ProgressBar value={progress} />}
      </div>

      <section className="rounded-3xl border border-zinc-200 bg-white p-5 shadow-sm dark:border-zinc-800 dark:bg-zinc-900">
        <div className="mb-3 flex items-center justify-between">
          <p className="text-sm font-medium text-zinc-500">Transcript</p>
          <button
            type="button"
            onClick={() => void copyTranscript()}
            className="inline-flex items-center gap-2 rounded-lg border border-zinc-300 px-3 py-1 text-sm dark:border-zinc-700"
          >
            <Copy size={14} />
            {copied ? 'Copied' : 'Copy'}
          </button>
        </div>
        {results.length > 1 && (
          <ul className="mb-4 grid gap-2">
            {results.map((item) => (
              <li key={item.name} className="rounded-xl bg-zinc-50 px-3 py-2 text-sm dark:bg-zinc-950">
                <span className="font-medium">{item.name}</span>
                <span className="ml-2 text-zinc-500">{item.language}</span>
              </li>
            ))}
          </ul>
        )}
        <div
          className={`min-h-48 whitespace-pre-wrap leading-7 ${isRtlText(transcript) ? 'text-right' : 'text-left'}`}
          dir={isRtlText(transcript) ? 'rtl' : 'ltr'}
        >
          {transcript || <span className="text-zinc-400">The transcript appears here.</span>}
        </div>
      </section>
    </div>
  )
}
