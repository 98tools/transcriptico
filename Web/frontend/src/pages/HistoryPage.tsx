import { useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { useAppState } from '../app/useAppState'
import { clearHistory, removeHistory } from '../lib/history'
import { isRtlText } from '../lib/languages'

export function HistoryPage() {
  const { history, refreshHistory, field, setField } = useAppState()
  const [selected, setSelected] = useState(0)
  const [copied, setCopied] = useState(false)
  const navigate = useNavigate()
  const entry = history[selected]

  async function copyEntry() {
    if (!entry) return
    await navigator.clipboard.writeText(entry.text)
    setCopied(true)
    setTimeout(() => setCopied(false), 1200)
  }

  function insertEntry() {
    if (!entry) return
    setField(field ? `${field}\n${entry.text}` : entry.text)
    navigate('..')
  }

  return (
    <div className="grid gap-4 md:grid-cols-[minmax(0,16rem)_1fr]">
      <section className="rounded-2xl border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
        <div className="flex items-center justify-between border-b border-zinc-200 px-3 py-2 dark:border-zinc-800">
          <p className="text-sm font-medium">History</p>
          <button
            type="button"
            className="text-sm text-red-600"
            onClick={() => {
              void clearHistory().then(refreshHistory)
              setSelected(0)
            }}
          >
            Clear
          </button>
        </div>
        <ul className="max-h-[28rem] overflow-auto">
          {history.length === 0 && <li className="px-3 py-4 text-sm text-zinc-500">No saved dictations.</li>}
          {history.map((item, index) => (
            <li key={`${item.when}-${index}`}>
              <button
                type="button"
                onClick={() => setSelected(index)}
                className={`block w-full px-3 py-2 text-left text-sm ${
                  index === selected ? 'bg-teal-50 dark:bg-teal-950' : ''
                }`}
              >
                <span className="block text-xs text-zinc-500">{item.when}</span>
                <span className="line-clamp-2">{item.text}</span>
              </button>
            </li>
          ))}
        </ul>
      </section>
      <section className="rounded-2xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
        <div
          className={`min-h-40 whitespace-pre-wrap ${entry && isRtlText(entry.text) ? 'text-right' : 'text-left'}`}
          dir={entry && isRtlText(entry.text) ? 'rtl' : 'ltr'}
        >
          {entry?.text || <span className="text-zinc-400">Select a saved dictation.</span>}
        </div>
        <div className="mt-4 flex flex-wrap gap-2">
          <button type="button" onClick={() => void copyEntry()} className="rounded-xl border border-zinc-300 px-3 py-2 text-sm dark:border-zinc-700">
            {copied ? 'Copied' : 'Copy'}
          </button>
          <button type="button" onClick={insertEntry} className="rounded-xl border border-zinc-300 px-3 py-2 text-sm dark:border-zinc-700">
            Insert
          </button>
          <button
            type="button"
            onClick={() => {
              void removeHistory(selected).then(refreshHistory)
              setSelected(0)
            }}
            className="rounded-xl border border-zinc-300 px-3 py-2 text-sm text-red-600 dark:border-zinc-700"
          >
            Delete
          </button>
        </div>
      </section>
    </div>
  )
}
