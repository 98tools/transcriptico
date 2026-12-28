import { useMemo, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { Copy, Search } from 'lucide-react'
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
    setCopied(true)
    setTimeout(() => setCopied(false), 1200)
    try {
      await navigator.clipboard.writeText(entry.text)
    } catch {
      setCopied(false)
    }
  }

  function insertEntry() {
    if (!entry) return
    setField(field ? `${field}\n${entry.text}` : entry.text)
    navigate(appPath())
  }

  return (
    <div className="flex min-h-[28rem] flex-col">
      <div className="mb-4 flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="m-0 text-xl font-semibold">History</h1>
          <p className="mt-1 mb-0 text-sm text-[var(--tc-muted)]">
            {config.save_history
              ? 'Saved transcripts stay in this browser.'
              : 'History is off. Turn on Save history in Settings to keep transcripts.'}
          </p>
        </div>
        <button
          type="button"
          className="rounded-lg px-2 py-1 text-sm text-[var(--tc-danger)]"
          onClick={() => {
            void clearHistory().then(refreshHistory)
            setSelected(0)
          }}
        >
          Clear all
        </button>
      </div>

      <label className="relative mb-3 block">
        <Search className="pointer-events-none absolute top-2.5 left-3 h-4 w-4 text-[var(--tc-muted)]" />
        <input
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder="Search history"
          className="w-full rounded-xl border border-[var(--tc-border)] bg-[var(--tc-surface)] py-2 pr-3 pl-9 text-sm outline-none"
        />
      </label>

      <div className="grid min-h-0 flex-1 gap-3 md:grid-cols-[minmax(0,16rem)_1fr]">
        <ul className="m-0 min-h-0 overflow-auto rounded-2xl border border-[var(--tc-border)] bg-[var(--tc-surface)] p-0">
          {filtered.length === 0 && <li className="list-none px-4 py-6 text-sm text-[var(--tc-muted)]">No saved transcripts.</li>}
          {filtered.map(({ item, index }) => (
            <li key={`${item.when}-${index}`} className="list-none border-b border-[var(--tc-border)] last:border-b-0">
              <button
                type="button"
                onClick={() => setSelected(index)}
                className={`block w-full px-3 py-2.5 text-left text-sm ${
                  current?.index === index ? 'bg-[var(--tc-accent-soft)]' : 'hover:bg-[var(--tc-surface-2)]'
                }`}
              >
                <span className="block text-xs text-[var(--tc-muted)]">{item.when}</span>
                <span className="line-clamp-2">{item.text}</span>
              </button>
            </li>
          ))}
        </ul>
        <div className="flex min-h-0 flex-col rounded-2xl border border-[var(--tc-border)] bg-[var(--tc-surface)] p-4">
          <div
            className={`min-h-0 flex-1 overflow-auto whitespace-pre-wrap leading-7 ${
              entry && isRtlText(entry.text) ? 'text-right' : 'text-left'
            }`}
            dir={entry && isRtlText(entry.text) ? 'rtl' : 'ltr'}
          >
            {entry?.text || <span className="text-[var(--tc-muted)]">Select a saved transcript.</span>}
          </div>
          <div className="mt-3 flex flex-wrap gap-2">
            <button
              type="button"
              onClick={() => void copyEntry()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--tc-border)] px-3 py-1.5 text-sm"
            >
              <Copy className="h-3.5 w-3.5" />
              {copied ? 'Copied' : 'Copy'}
            </button>
            <button type="button" onClick={insertEntry} className="rounded-lg border border-[var(--tc-border)] px-3 py-1.5 text-sm">
              Insert
            </button>
            <button
              type="button"
              onClick={() => {
                if (!current) return
                void removeHistory(current.index).then(refreshHistory)
                setSelected(0)
              }}
              className="rounded-lg border border-[var(--tc-border)] px-3 py-1.5 text-sm text-[var(--tc-danger)]"
            >
              Delete
            </button>
          </div>
        </div>
      </div>
    </div>
  )
}
