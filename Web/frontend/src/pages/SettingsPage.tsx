import { useEffect, useMemo, useState } from 'react'
import { useAppState } from '../app/useAppState'
import { preferredLabel, saveConfig } from '../lib/app-config'
import { LANGUAGES, packsForLangs } from '../lib/languages'
import { downloadPacks, packReady, storedPacks } from '../lib/models'

export function SettingsPage() {
  const { config, setConfig, controller } = useAppState()
  const [checked, setChecked] = useState<Record<string, boolean>>(() => {
    const initial: Record<string, boolean> = {}
    for (const lang of LANGUAGES) initial[lang.code] = config.preferred_languages.includes(lang.code)
    return initial
  })
  const [autoStop, setAutoStop] = useState(config.auto_stop)
  const [silence, setSilence] = useState(config.silence_seconds)
  const [saveHistoryFlag, setSaveHistoryFlag] = useState(config.save_history)
  const [status, setStatus] = useState('Only packs for the languages you save are downloaded.')
  const [readyMap, setReadyMap] = useState<Record<string, boolean>>({})
  const [stored, setStored] = useState<string[]>([])
  const [query, setQuery] = useState('')
  const [seenConfig, setSeenConfig] = useState(config)

  if (seenConfig !== config) {
    const next: Record<string, boolean> = {}
    for (const lang of LANGUAGES) next[lang.code] = config.preferred_languages.includes(lang.code)
    setSeenConfig(config)
    setChecked(next)
    setAutoStop(config.auto_stop)
    setSilence(config.silence_seconds)
    setSaveHistoryFlag(config.save_history)
  }

  useEffect(() => {
    void (async () => {
      const next: Record<string, boolean> = {}
      for (const lang of LANGUAGES) next[lang.pack] = await packReady(lang.pack)
      setReadyMap(next)
      setStored(await storedPacks())
    })()
  }, [status])

  const selectedCodes = LANGUAGES.filter((lang) => checked[lang.code]).map((lang) => lang.code)
  const selectedPacks = packsForLangs(selectedCodes)

  const visible = useMemo(() => {
    const q = query.trim().toLowerCase()
    const selected = LANGUAGES.filter((lang) => config.preferred_languages.includes(lang.code))
    const rest = LANGUAGES.filter((lang) => !config.preferred_languages.includes(lang.code))
    const match = (lang: (typeof LANGUAGES)[number]) =>
      !q || lang.name.toLowerCase().includes(q) || lang.code.includes(q) || lang.pack.includes(q)
    return { selected: selected.filter(match), rest: rest.filter(match) }
  }, [config.preferred_languages, query])

  async function save() {
    if (selectedCodes.length === 0) {
      setStatus('Check at least one language.')
      return
    }
    const next = await saveConfig({
      ...config,
      preferred_languages: selectedCodes,
      auto_stop: autoStop,
      silence_seconds: silence,
      save_history: saveHistoryFlag,
    })
    setConfig(next)
    const missing = []
    for (const pack of packsForLangs(next.preferred_languages)) {
      if (!(await packReady(pack))) missing.push(pack)
    }
    if (missing.length === 0) {
      setStatus(`Saved. Detecting among ${preferredLabel(next)}. Silence wait: ${Math.round(next.silence_seconds)}s.`)
      await controller?.boot()
    } else {
      setStatus(`Saved. Downloading ${missing.join(', ')}…`)
      try {
        await downloadPacks(
          packsForLangs(next.preferred_languages),
          (progress) => setStatus(`Downloading ${progress.label} ${(progress.got / 1e6).toFixed(1)} MB`),
          setStatus,
        )
        await controller?.boot()
        setStatus(`Saved. Detecting among ${preferredLabel(next)}.`)
      } catch (err) {
        setStatus(err instanceof Error ? err.message : String(err))
      }
    }
  }

  function row(lang: (typeof LANGUAGES)[number]) {
    return (
      <label key={lang.code} className="flex items-center gap-3 rounded-xl px-3 py-2 hover:bg-zinc-50 dark:hover:bg-zinc-800">
        <input
          type="checkbox"
          checked={!!checked[lang.code]}
          onChange={(event) => setChecked((prev) => ({ ...prev, [lang.code]: event.target.checked }))}
          className="h-4 w-4 accent-teal-600"
        />
        <span className="min-w-0 flex-1">
          <span className="block">{lang.name}</span>
          <span className="text-xs text-zinc-400">
            {lang.code} · {lang.pack}
          </span>
        </span>
        <span className={`text-xs ${readyMap[lang.pack] ? 'text-teal-700 dark:text-teal-300' : 'text-zinc-500'}`}>
          {readyMap[lang.pack] ? 'Ready' : 'Not downloaded'}
        </span>
      </label>
    )
  }

  return (
    <div className="grid gap-5">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Settings</h1>
        <p className="mt-1 text-sm text-zinc-500">
          Choose the languages you speak. transcriptico downloads those packs, plus the shared detector models.
        </p>
      </div>

      <section className="rounded-3xl border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
          <p className="font-medium">Languages</p>
          <p className="text-sm text-zinc-500">
            {selectedCodes.length} selected · {selectedPacks.length} pack{selectedPacks.length === 1 ? '' : 's'}
          </p>
        </div>
        <input
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder="Search languages"
          className="mb-3 w-full rounded-xl border border-zinc-200 bg-zinc-50 px-3 py-2 text-sm outline-none focus:border-teal-600 dark:border-zinc-700 dark:bg-zinc-950"
        />
        <div className="max-h-96 overflow-auto rounded-2xl border border-zinc-200 dark:border-zinc-800">
          {visible.selected.map(row)}
          {visible.selected.length > 0 && visible.rest.length > 0 && <div className="border-t border-zinc-200 dark:border-zinc-800" />}
          {visible.rest.map(row)}
        </div>
      </section>

      <section className="grid gap-4 rounded-3xl border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
        <label className="flex items-center justify-between gap-3">
          <span>Stop automatically after silence</span>
          <input type="checkbox" checked={autoStop} onChange={(event) => setAutoStop(event.target.checked)} className="h-4 w-4 accent-teal-600" />
        </label>
        <label className="grid gap-1 text-sm">
          <span>Silence wait: {silence} seconds</span>
          <input
            type="range"
            min={1}
            max={60}
            value={silence}
            disabled={!autoStop}
            onChange={(event) => setSilence(Number(event.target.value))}
          />
        </label>
        <label className="flex items-center justify-between gap-3">
          <span>Save dictation history</span>
          <input
            type="checkbox"
            checked={saveHistoryFlag}
            onChange={(event) => setSaveHistoryFlag(event.target.checked)}
            className="h-4 w-4 accent-teal-600"
          />
        </label>
      </section>

      <section className="rounded-3xl border border-zinc-200 bg-white p-5 text-sm text-zinc-500 dark:border-zinc-800 dark:bg-zinc-900">
        <p className="font-medium text-zinc-800 dark:text-zinc-100">On this device</p>
        <p className="mt-1">
          Stored packs: {stored.length ? stored.join(', ') : 'none yet'}. Unused language packs are not downloaded.
        </p>
      </section>

      <div className="flex flex-wrap gap-2">
        <button
          type="button"
          className="rounded-xl border border-zinc-300 px-4 py-2 text-sm dark:border-zinc-700"
          onClick={() => {
            void downloadPacks(
              packsForLangs(selectedCodes),
              (progress) => setStatus(`Downloading ${progress.label} ${(progress.got / 1e6).toFixed(1)} MB`),
              setStatus,
            ).catch((err) => setStatus(err instanceof Error ? err.message : String(err)))
          }}
        >
          Download selected packs
        </button>
        <button type="button" onClick={() => void save()} className="rounded-xl bg-teal-600 px-4 py-2 text-sm font-semibold text-white">
          Save
        </button>
      </div>
      <p className="text-sm text-zinc-500">{status}</p>
    </div>
  )
}
