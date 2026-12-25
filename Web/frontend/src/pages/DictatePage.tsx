import { useEffect, useMemo, useState } from 'react'
import { Copy, Mic, Square } from 'lucide-react'
import { useAppState } from '../app/useAppState'
import { isRtlText } from '../lib/languages'
import { ProgressBar } from '../components/ProgressBar'

export function DictatePage() {
  const { view, field, setField, controller } = useAppState()
  const [copied, setCopied] = useState(false)
  const shown = view?.transcript || (view?.dictating ? 'Listening…' : '')
  const rtl = isRtlText(shown || field)

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && view?.dictating) {
        event.preventDefault()
        void controller?.cancel()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [controller, view?.dictating])

  const chips = view?.languages ?? []
  const action = useMemo(() => {
    if (view?.mode === 'error') return 'Retry'
    if (view?.dictating) return 'Done'
    return 'Dictate'
  }, [view?.dictating, view?.mode])

  async function copyTranscript() {
    const text = view?.transcript || field
    if (!text) return
    await navigator.clipboard.writeText(text)
    setCopied(true)
    setTimeout(() => setCopied(false), 1200)
  }

  return (
    <div className="grid gap-5">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Dictate</h1>
          <p className="mt-1 text-sm text-zinc-500">Speak, then edit the transcript in the box below.</p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {view?.dictating && (
            <button
              type="button"
              onClick={() => void controller?.cancel()}
              className="rounded-xl border border-zinc-300 px-4 py-2 text-sm font-medium dark:border-zinc-700"
            >
              Cancel
            </button>
          )}
          <button
            type="button"
            onClick={() => void copyTranscript()}
            className="inline-flex items-center gap-2 rounded-xl border border-zinc-300 px-4 py-2 text-sm font-medium dark:border-zinc-700"
          >
            <Copy size={16} />
            {copied ? 'Copied' : 'Copy'}
          </button>
          <button
            type="button"
            disabled={!view?.ready && view?.mode !== 'error'}
            onClick={() => {
              if (view?.mode === 'error') {
                void controller?.boot()
                return
              }
              void controller?.start()
            }}
            className={`inline-flex items-center gap-2 rounded-xl px-5 py-2.5 text-sm font-semibold text-white ${
              view?.dictating ? 'bg-red-600' : 'bg-teal-600'
            } disabled:opacity-50`}
          >
            {view?.dictating ? <Square size={16} /> : <Mic size={16} />}
            {action}
          </button>
        </div>
      </div>

      {(view?.mode === 'setup' || view?.mode === 'error') && (
        <section
          className={`rounded-2xl border p-4 ${
            view.mode === 'error'
              ? 'border-red-200 bg-red-50 text-red-800 dark:border-red-900 dark:bg-red-950 dark:text-red-200'
              : 'border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900'
          }`}
        >
          <p className="font-medium">{view.mode === 'error' ? view.status : 'Preparing only the models you need'}</p>
          {view.mode !== 'error' && <p className="mt-1 text-sm text-zinc-500">{view.status}</p>}
          {view.progressLabel && <p className="mt-2 text-sm text-zinc-500">{view.progressLabel}</p>}
          {view.mode === 'setup' && (
            <div className="mt-3">
              <ProgressBar value={view.progress} />
            </div>
          )}
        </section>
      )}

      <div className="grid gap-4 lg:grid-cols-[minmax(0,1.1fr)_minmax(0,0.9fr)]">
        <section className="rounded-3xl border border-zinc-200 bg-white p-5 shadow-sm dark:border-zinc-800 dark:bg-zinc-900">
          <div className="mb-3 flex items-center justify-between gap-3">
            <p className="text-sm font-medium text-zinc-500">Live transcript</p>
            <p className="text-sm text-teal-700 dark:text-teal-300">{view?.language}</p>
          </div>
          <div
            className={`min-h-48 whitespace-pre-wrap text-lg leading-8 ${rtl ? 'text-right' : 'text-left'}`}
            dir={rtl ? 'rtl' : 'ltr'}
          >
            {shown || <span className="text-zinc-400">Press Dictate and start speaking.</span>}
          </div>
          {view?.dictating && (
            <div className="mt-4 flex flex-wrap gap-2">
              {chips.map((lang) => {
                const on = view.languageCode === lang.code && !view.detectAny
                return (
                  <button
                    key={lang.code}
                    type="button"
                    onClick={() => void controller?.setLanguage(lang.code)}
                    className={`rounded-full border px-3 py-1 text-sm ${
                      on
                        ? 'border-teal-600 bg-teal-600 text-white'
                        : 'border-zinc-300 bg-white dark:border-zinc-700 dark:bg-zinc-950'
                    }`}
                  >
                    {lang.name}
                  </button>
                )
              })}
              <button
                type="button"
                onClick={() => void controller?.detectAnyLanguage()}
                className={`rounded-full border px-3 py-1 text-sm ${
                  view.detectAny
                    ? 'border-teal-600 bg-teal-600 text-white'
                    : 'border-zinc-300 bg-white dark:border-zinc-700 dark:bg-zinc-950'
                }`}
              >
                Any language
              </button>
            </div>
          )}
        </section>

        <label className="grid gap-2">
          <span className="text-sm font-medium text-zinc-500">Transcript</span>
          <textarea
            value={field}
            onChange={(event) => setField(event.target.value)}
            placeholder="The finished dictation lands here. You can edit it."
            className={`min-h-64 rounded-3xl border border-zinc-200 bg-white p-5 text-base leading-7 shadow-sm outline-none focus:border-teal-600 dark:border-zinc-800 dark:bg-zinc-900 ${
              isRtlText(field) ? 'text-right' : 'text-left'
            }`}
          />
        </label>
      </div>
      <p className="text-sm text-zinc-500">Esc cancels dictation. Models download only for the languages you selected.</p>
    </div>
  )
}
