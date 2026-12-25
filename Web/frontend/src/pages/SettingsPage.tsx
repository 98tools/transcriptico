import { useEffect, useMemo, useState } from 'react'
import { useAppState } from '../app/useAppState'
import { preferredLabel, saveConfig } from '../lib/app-config'
import { LANGUAGES, packsForLangs } from '../lib/languages'
import { downloadAll, downloadPacks, packReady } from '../lib/models'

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
  const [status, setStatus] = useState('Save to keep these languages, silence timeout, and history.')
  const [readyMap, setReadyMap] = useState<Record<string, boolean>>({})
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
    })()
  }, [status])

  const order = useMemo(() => {
    const selected = LANGUAGES.filter((lang) => config.preferred_languages.includes(lang.code))
    const rest = LANGUAGES.filter((lang) => !config.preferred_languages.includes(lang.code))
    return { selected, rest }
  }, [config.preferred_languages])

  const selectedCodes = LANGUAGES.filter((lang) => checked[lang.code]).map((lang) => lang.code)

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
    } else {
      setStatus(`Saved. Downloading ${missing.length} new language pack${missing.length === 1 ? '' : 's'}…`)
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
      <label key={lang.code} className="flex items-center gap-3 rounded-xl px-2 py-2 hover:bg-zinc-50 dark:hover:bg-zinc-800">
        <input
          type="checkbox"
          checked={!!checked[lang.code]}
          onChange={(event) => setChecked((prev) => ({ ...prev, [lang.code]: event.target.checked }))}
          className="h-4 w-4 accent-teal-600"
        />
        <span className="flex-1">
          {lang.name} <span className="text-zinc-400">{lang.code}</span>
        </span>
        <span className="text-xs text-zinc-500">{readyMap[lang.pack] ? 'Ready' : 'Download'}</span>
      </label>
    )
  }

  return (
    <div className="grid gap-4">
      <section className="rounded-2xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
        <p className="mb-2 font-medium">Languages</p>
        <div className="max-h-80 overflow-auto rounded-xl border border-zinc-200 dark:border-zinc-800">
          {order.selected.map(row)}
          {order.selected.length > 0 && order.rest.length > 0 && <div className="border-t border-zinc-200 dark:border-zinc-800" />}
          {order.rest.map(row)}
        </div>
      </section>

      <section className="grid gap-3 rounded-2xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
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
          Download checked
        </button>
        <button
          type="button"
          className="rounded-xl border border-zinc-300 px-4 py-2 text-sm dark:border-zinc-700"
          onClick={() => {
            void downloadAll(
              (progress) => setStatus(`Downloading ${progress.label} ${(progress.got / 1e6).toFixed(1)} MB`),
              setStatus,
            ).catch((err) => setStatus(err instanceof Error ? err.message : String(err)))
          }}
        >
          Download all language packs
        </button>
        <button type="button" onClick={() => void save()} className="rounded-xl bg-teal-600 px-4 py-2 text-sm font-semibold text-white">
          Save
        </button>
      </div>
      <p className="text-sm text-zinc-500">{status}</p>
      <p className="text-sm text-zinc-500">
        Models stay in this browser. Recognition does not send audio to a server. TinyASR is GPL-3.0-or-later.
      </p>
    </div>
  )
}
