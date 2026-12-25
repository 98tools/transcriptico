import { useEffect, useMemo, useState } from 'react'
import { useAppState } from '../app/useAppState'
import { isRtlText } from '../lib/languages'

export function DictatePage() {
  const { view, field, setField, controller } = useAppState()
  const [copied, setCopied] = useState(false)
  const [menuOpen, setMenuOpen] = useState(false)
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
  const visible = chips.slice(0, 6)
  const extra = chips.slice(6)

  const action = useMemo(() => {
    if (view?.mode === 'error') return 'Close'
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
    <div className="grid gap-4">
      {view?.mode === 'setup' && (
        <section className="rounded-2xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
          <p className="font-medium">The models are still preparing.</p>
          <p className="mt-1 text-sm text-zinc-500">{view.status}</p>
          {view.progressLabel && <p className="mt-2 text-sm text-zinc-500">{view.progressLabel}</p>}
          {view.progress != null && (
            <div className="mt-3 h-2 overflow-hidden rounded-full bg-zinc-200 dark:bg-zinc-800">
              <div className="h-full bg-teal-600" style={{ width: `${Math.round(view.progress * 100)}%` }} />
            </div>
          )}
        </section>
      )}

      {view?.mode === 'error' && (
        <section className="rounded-2xl border border-red-200 bg-red-50 p-4 text-red-800 dark:border-red-900 dark:bg-red-950 dark:text-red-200">
          {view.status}
        </section>
      )}

      <section className="rounded-2xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
        <div className="mb-2 flex items-center justify-between gap-3">
          <p className="text-sm font-medium text-zinc-500">Live transcript</p>
          <p className="text-sm text-teal-700 dark:text-teal-300">{view?.language}</p>
        </div>
        <div
          className={`min-h-32 whitespace-pre-wrap text-lg leading-7 ${rtl ? 'text-right' : 'text-left'}`}
          dir={rtl ? 'rtl' : 'ltr'}
        >
          {shown || <span className="text-zinc-400">Dictation appears here.</span>}
        </div>
      </section>

      {view?.dictating && (
        <div className="flex flex-wrap gap-2">
          {visible.map((lang) => {
            const on = view.languageCode === lang.code && !view.detectAny
            return (
              <button
                key={lang.code}
                type="button"
                onClick={() => void controller?.setLanguage(lang.code)}
                className={`rounded-full border px-3 py-1 text-sm ${
                  on
                    ? 'border-teal-600 bg-teal-600 text-white'
                    : 'border-zinc-300 bg-white dark:border-zinc-700 dark:bg-zinc-900'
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
                : 'border-zinc-300 bg-white dark:border-zinc-700 dark:bg-zinc-900'
            }`}
          >
            Any
          </button>
          {extra.length > 0 && (
            <button
              type="button"
              onClick={() => setMenuOpen((open) => !open)}
              className="rounded-full border border-zinc-300 px-3 py-1 text-sm dark:border-zinc-700"
            >
              {menuOpen ? 'Less' : 'More'}
            </button>
          )}
        </div>
      )}

      {menuOpen && extra.length > 0 && (
        <div className="grid max-h-40 gap-1 overflow-auto rounded-2xl border border-zinc-200 p-2 dark:border-zinc-800">
          {extra.map((lang) => (
            <button
              key={lang.code}
              type="button"
              className="rounded-lg px-3 py-2 text-left hover:bg-zinc-100 dark:hover:bg-zinc-800"
              onClick={() => {
                setMenuOpen(false)
                void controller?.setLanguage(lang.code)
              }}
            >
              {lang.name}
            </button>
          ))}
        </div>
      )}

      <label className="grid gap-2">
        <span className="text-sm font-medium text-zinc-500">Text box</span>
        <textarea
          value={field}
          onChange={(event) => setField(event.target.value)}
          placeholder="Dictation appears here when you start inside transcriptico"
          className={`min-h-36 rounded-2xl border border-zinc-300 bg-white p-3 outline-none focus:border-teal-600 dark:border-zinc-700 dark:bg-zinc-900 ${
            isRtlText(field) ? 'text-right' : 'text-left'
          }`}
        />
      </label>

      <div className="flex items-center justify-between gap-3">
        <button
          type="button"
          onClick={() => (view?.dictating ? void controller?.cancel() : void copyTranscript())}
          className="rounded-xl border border-zinc-300 px-4 py-2 text-sm font-medium dark:border-zinc-700"
        >
          {view?.dictating ? 'Cancel' : copied ? 'Copied' : 'Copy'}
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
          className={`rounded-full px-6 py-3 text-sm font-semibold text-white ${
            view?.dictating ? 'bg-red-600' : 'bg-teal-600'
          } disabled:opacity-50`}
        >
          {action}
        </button>
        <button
          type="button"
          onClick={() => void copyTranscript()}
          className="rounded-xl border border-zinc-300 px-4 py-2 text-sm font-medium dark:border-zinc-700"
        >
          {copied ? 'Copied' : 'Copy'}
        </button>
      </div>
      <p className="text-sm text-zinc-500">
        Recognition runs in this browser. Audio is not uploaded. Esc cancels dictation.
      </p>
    </div>
  )
}
