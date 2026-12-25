import { readJson, writeJson } from './storage'

export type HistoryEntry = {
  when: string
  text: string
}

function nowLabel(): string {
  const d = new Date()
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`
}

export async function loadHistory(): Promise<HistoryEntry[]> {
  const entries = await readJson<HistoryEntry[]>('history.json', [])
  return Array.isArray(entries) ? entries : []
}

export async function saveHistory(entries: HistoryEntry[]): Promise<void> {
  await writeJson('history.json', entries)
}

export async function pushHistory(text: string): Promise<HistoryEntry[]> {
  const trimmed = text.trim()
  const entries = await loadHistory()
  if (!trimmed) return entries
  if (entries[0]?.text === trimmed) return entries
  const next = [{ when: nowLabel(), text: trimmed }, ...entries].slice(0, 500)
  await saveHistory(next)
  return next
}

export async function removeHistory(index: number): Promise<HistoryEntry[]> {
  const entries = await loadHistory()
  if (index >= 0 && index < entries.length) {
    entries.splice(index, 1)
    await saveHistory(entries)
  }
  return entries
}

export async function clearHistory(): Promise<HistoryEntry[]> {
  await saveHistory([])
  return []
}
