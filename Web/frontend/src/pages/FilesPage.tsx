import { useRef, useState } from 'react'
import { useAppState } from '../app/useAppState'
import { transcribeAudioFile } from '../engine/files'
import { AUDIO_ACCEPT } from '../lib/audio'
import { isRtlText } from '../lib/languages'
import { pushHistory } from '../lib/history'

export function FilesPage() {
  const { config, view, refreshHistory } = useAppState()
  const inputRef = useRef<HTMLInputElement>(null)
  const [status, setStatus] = useState('Choose an audio file, or drop files here.')
  const [progress, setProgress] = useState<number | null>(null)
  const [transcript, setTranscript] = useState('')
  const [busy, setBusy] = useState(false)
  const [copied, setCopied] = useState(false)

  async function runFiles(files: FileList | File[]) {
    const list = Array.from(files)
    if (!list.length || busy) return
    if (!view?.ready) {
      setStatus('The models are still preparing.')
      return
    }
    setBusy(true)
    setTranscript('')
    const parts: string[] = []
    try {
      for (const file of list) {
        const result = await transcribeAudioFile(file, config.preferred_languages, (next) => {
          setStatus(next.status)
          setProgress(next.progress)
        })
        const block = list.length > 1 ? `${file.name}\n${result.text}` : result.text
        parts.push(block)
        setTranscript(parts.join('\n\n'))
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
    <div className="grid gap-4">
      <section
        className="rounded-2xl border border-dashed border-zinc-300 bg-white p-6 text-center dark:border-zinc-700 dark:bg-zinc-900"
        onDragOver={(event) => event.preventDefault()}
        onDrop={(event) => {
          event.preventDefault()
          void runFiles(event.dataTransfer.files)
        }}
      >
        <p className="font-medium">Transcribe audio files on this device</p>
        <p className="mt-1 text-sm text-zinc-500">
          WAV, MP3, M4A, AAC, OGG, OPUS, FLAC, AMR, 3GP, WebM, AIFF, CAF, WMA, and other formats the browser can decode.
        </p>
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

      <p className="text-sm text-zinc-500">{status}</p>
      {progress != null && (
        <div className="h-2 overflow-hidden rounded-full bg-zinc-200 dark:bg-zinc-800">
          <div className="h-full bg-teal-600" style={{ width: `${Math.round(progress * 100)}%` }} />
        </div>
      )}

      <section className="rounded-2xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
        <div className="mb-2 flex items-center justify-between">
          <p className="text-sm font-medium text-zinc-500">Transcript</p>
          <button
            type="button"
            onClick={() => void copyTranscript()}
            className="rounded-lg border border-zinc-300 px-3 py-1 text-sm dark:border-zinc-700"
          >
            {copied ? 'Copied' : 'Copy'}
          </button>
        </div>
        <div
          className={`min-h-40 whitespace-pre-wrap ${isRtlText(transcript) ? 'text-right' : 'text-left'}`}
          dir={isRtlText(transcript) ? 'rtl' : 'ltr'}
        >
          {transcript || <span className="text-zinc-400">The transcript appears here.</span>}
        </div>
      </section>
    </div>
  )
}
