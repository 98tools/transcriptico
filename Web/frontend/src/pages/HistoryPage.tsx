import { useMemo, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { useAppState } from '../app/useAppState'
import { clearHistory, removeHistory } from '../lib/history'
import { isRtlText } from '../lib/languages'
import { appPath } from '../federation/basename'

export function HistoryPage() {
  const { history, refreshHistory, field, setField, config } = useAppState()
  const [selected, setSelected] = useState(0)
  const [copied, setCopied] = useState(false)
  const [query, setQuery] = useState('')
  const navigate = useNavigate()

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase()
    if (!q) return history.map((item, index) => ({ item, index }))
    return history
      .map((item, index) => ({ item, index }))
      .filter(({ item }) => item.text.toLowerCase().includes(q) || item.when.includes(q))
  }, [history, query])

  const current = filtered.find((row) => row.index === selected) ?? filtered[0]
  const entry = current?.item

  async function copyEntry() {
    if (!entry) return
    await navigator.clipboard.writeText(entry.text)
    setCopied(true)
    setTimeout(() => setCopied(false), 1200)
  }

  function insertEntry() {
    if (!entry) return
    setField(field ? `${field}\n${entry.text}` : entry.text)
    navigate(appPath())
  }

  return (
    <div className="grid gap-5">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">History</h1>
          <p className="mt-1 text-sm text-zinc-500">
            {config.save_history
              ? 'Saved dictations stay in this browser.'
              : 'History is off. Turn on Save dictation history in Settings to keep transcripts.'}
          </p>
        </div>
        <button
          type="button"
          className="rounded-xl border border-zinc-300 px-3 py-2 text-sm text-red-600 dark:border-zinc-700"
          onClick={() => {
            void clearHistory().then(refreshHistory)
            setSelected(0)
          }}
        >
          Clear all
        </button>
      </div>

      <div className="grid gap-4 lg:grid-cols-[minmax(0,20rem)_1fr]">
        <section className="rounded-3xl border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
          <div className="border-b border-zinc-200 p-3 dark:border-zinc-800">
            <input
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Search history"
              className="w-full rounded-xl border border-zinc-200 bg-zinc-50 px-3 py-2 text-sm outline-none focus:border-teal-600 dark:border-zinc-700 dark:bg-zinc-950"
            />
          </div>
          <ul className="max-h-[32rem] overflow-auto">
            {filtered.length === 0 && <li className="px-4 py-6 text-sm text-zinc-500">No saved dictations.</li>}
            {filtered.map(({ item, index }) => (
              <li key={`${item.when}-${index}`}>
                <button
                  type="button"
                  onClick={() => setSelected(index)}
                  className={`block w-full px-4 py-3 text-left text-sm ${
                    current?.index === index ? 'bg-teal-50 dark:bg-teal-950' : 'hover:bg-zinc-50 dark:hover:bg-zinc-800'
                  }`}
                >
                  <span className="block text-xs text-zinc-500">{item.when}</span>
                  <span className="line-clamp-2">{item.text}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
        <section className="rounded-3xl border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
          <div
            className={`min-h-48 whitespace-pre-wrap leading-7 ${entry && isRtlText(entry.text) ? 'text-right' : 'text-left'}`}
            dir={entry && isRtlText(entry.text) ? 'rtl' : 'ltr'}
          >
            {entry?.text || <span className="text-zinc-400">Select a saved dictation.</span>}
          </div>
          <div className="mt-4 flex flex-wrap gap-2">
            <button type="button" onClick={() => void copyEntry()} className="rounded-xl border border-zinc-300 px-3 py-2 text-sm dark:border-zinc-700">
              {copied ? 'Copied' : 'Copy'}
            </button>
            <button type="button" onClick={insertEntry} className="rounded-xl border border-zinc-300 px-3 py-2 text-sm dark:border-zinc-700">
              Insert into Dictate
            </button>
            <button
              type="button"
              onClick={() => {
                if (!current) return
                void removeHistory(current.index).then(refreshHistory)
                setSelected(0)
              }}
              className="rounded-xl border border-zinc-300 px-3 py-2 text-sm text-red-600 dark:border-zinc-700"
            >
              Delete
            </button>
          </div>
        </section>
      </div>
    </div>
  )
}
