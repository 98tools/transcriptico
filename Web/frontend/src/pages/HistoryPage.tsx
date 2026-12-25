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
    <div className="flex h-full min-h-0 flex-col">
      <div className="mb-3 flex items-start justify-between gap-3">
        <div>
          <p className="text-sm text-zinc-500">
            {config.save_history
              ? 'Saved transcripts stay in this browser.'
              : 'History is off. Turn on Save history in Settings to keep transcripts.'}
          </p>
        </div>
        <button
          type="button"
          className="rounded-lg px-2 py-1 text-sm text-red-600"
          onClick={() => {
            void clearHistory().then(refreshHistory)
            setSelected(0)
          }}
        >
          Clear all
        </button>
      </div>

      <input
        value={query}
        onChange={(event) => setQuery(event.target.value)}
        placeholder="Search history"
        className="mb-3 w-full rounded-xl border border-zinc-200 bg-zinc-50 px-3 py-2 text-sm outline-none focus:border-[#40A8E4] dark:border-zinc-700 dark:bg-zinc-950"
      />

      <div className="grid min-h-0 flex-1 gap-3 md:grid-cols-[minmax(0,14rem)_1fr]">
        <ul className="min-h-0 overflow-auto rounded-2xl border border-zinc-200 dark:border-zinc-800">
          {filtered.length === 0 && <li className="px-4 py-6 text-sm text-zinc-500">No saved transcripts.</li>}
          {filtered.map(({ item, index }) => (
            <li key={`${item.when}-${index}`}>
              <button
                type="button"
                onClick={() => setSelected(index)}
                className={`block w-full px-3 py-2.5 text-left text-sm ${
                  current?.index === index ? 'bg-[#40A8E4]/10' : 'hover:bg-zinc-50 dark:hover:bg-zinc-800'
                }`}
              >
                <span className="block text-xs text-zinc-500">{item.when}</span>
                <span className="line-clamp-2">{item.text}</span>
              </button>
            </li>
          ))}
        </ul>
        <div className="flex min-h-0 flex-col rounded-2xl border border-zinc-200 p-4 dark:border-zinc-800">
          <div
            className={`min-h-0 flex-1 overflow-auto whitespace-pre-wrap leading-7 ${
              entry && isRtlText(entry.text) ? 'text-right' : 'text-left'
            }`}
            dir={entry && isRtlText(entry.text) ? 'rtl' : 'ltr'}
          >
            {entry?.text || <span className="text-zinc-400">Select a saved transcript.</span>}
          </div>
          <div className="mt-3 flex flex-wrap gap-2">
            <button type="button" onClick={() => void copyEntry()} className="rounded-lg border border-zinc-300 px-3 py-1.5 text-sm dark:border-zinc-700">
              {copied ? 'Copied' : 'Copy'}
            </button>
            <button type="button" onClick={insertEntry} className="rounded-lg border border-zinc-300 px-3 py-1.5 text-sm dark:border-zinc-700">
              Insert
            </button>
            <button
              type="button"
              onClick={() => {
                if (!current) return
                void removeHistory(current.index).then(refreshHistory)
                setSelected(0)
              }}
              className="rounded-lg border border-zinc-300 px-3 py-1.5 text-sm text-red-600 dark:border-zinc-700"
            >
              Delete
            </button>
          </div>
        </div>
      </div>
    </div>
  )
}
