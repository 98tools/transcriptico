import { useEffect, useMemo, useState } from 'react'
import { ArrowLeftRight, Cloud, Laptop } from 'lucide-react'
import { useAppState } from '../app/useAppState'
import { preferredLabel, saveConfig, type EngineMode } from '../lib/app-config'
import { LANGUAGES, packsForLangs } from '../lib/languages'
import { downloadPacks, packReady, storedPacks } from '../lib/models'

const ENGINE_OPTIONS = [
  { engine: 'cloud', label: 'Cloud', Icon: Cloud },
  { engine: 'hybrid', label: 'Hybrid', Icon: ArrowLeftRight },
  { engine: 'local', label: 'Local', Icon: Laptop },
] as const satisfies ReadonlyArray<{ engine: EngineMode; label: string; Icon: typeof Cloud }>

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
  const [engine, setEngine] = useState(config.engine)
  const [status, setStatus] = useState('Only packs for the languages you use are downloaded.')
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
    setEngine(config.engine)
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

  async function save(
    nextChecked = checked,
    nextAuto = autoStop,
    nextSilence = silence,
    nextHistory = saveHistoryFlag,
    nextEngine = engine,
  ) {
    const codes = LANGUAGES.filter((lang) => nextChecked[lang.code]).map((lang) => lang.code)
    if (codes.length === 0) {
      setStatus('Choose at least one language.')
      return
    }
    const next = await saveConfig({
      ...config,
      preferred_languages: codes,
      auto_stop: nextAuto,
      silence_seconds: nextSilence,
      save_history: nextHistory,
      engine: nextEngine,
    })
    setConfig(next)
    if (next.engine === 'cloud') {
      setStatus('Using cloud recognition. Browser models are not needed.')
      await controller?.boot()
      return
    }
    const missing = []
    for (const pack of packsForLangs(next.preferred_languages)) {
      if (!(await packReady(pack))) missing.push(pack)
    }
    if (missing.length === 0) {
      setStatus(`Ready for ${preferredLabel(next)}.`)
      await controller?.boot()
    } else {
      setStatus(`Downloading ${missing.join(', ')}…`)
      try {
        await downloadPacks(
          packsForLangs(next.preferred_languages),
          (progress) => setStatus(`Downloading ${progress.label} ${(progress.got / 1e6).toFixed(1)} MB`),
          setStatus,
        )
        await controller?.boot()
        setStatus(`Ready for ${preferredLabel(next)}.`)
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
          onChange={(event) => {
            const next = { ...checked, [lang.code]: event.target.checked }
            setChecked(next)
          }}
          className="h-4 w-4 accent-[#2b8ec4]"
        />
        <span className="min-w-0 flex-1">
          <span className="block">{lang.name}</span>
          <span className="text-xs text-zinc-400">{lang.code}</span>
        </span>
        {engine !== 'cloud' && (
          <span className={`text-xs ${readyMap[lang.pack] ? 'text-[#1d6f9c]' : 'text-zinc-500'}`}>
            {readyMap[lang.pack] ? 'On device' : 'Not downloaded'}
          </span>
        )}
      </label>
    )
  }

  return (
    <div className="grid gap-5">
      <p className="text-sm text-zinc-500">
        Choose whether recognition runs in this browser, on the cloud, or hybrid (cloud until local models are ready).
      </p>

      <section className="grid gap-2">
        <p className="font-medium">Recognition</p>
        <div className="inline-flex overflow-hidden rounded-xl border border-zinc-200 dark:border-zinc-700">
          {ENGINE_OPTIONS.map(({ engine: mode, label, Icon }) => (
            <button
              key={mode}
              type="button"
              onClick={() => {
                setEngine(mode)
                void save(checked, autoStop, silence, saveHistoryFlag, mode)
              }}
              className={`inline-flex items-center gap-1.5 px-4 py-2 text-sm ${
                engine === mode ? 'bg-[#2b8ec4] text-white' : 'bg-white dark:bg-zinc-950'
              }`}
            >
              <Icon className="h-4 w-4" aria-hidden="true" />
              {label}
            </button>
          ))}
        </div>
        <p className="text-sm text-zinc-500">
          {engine === 'cloud'
            ? 'Audio is sent to cloud recognition. Browser models are not downloaded.'
            : engine === 'hybrid'
              ? 'Dictation starts in the cloud while this browser downloads models, then switches to on-device recognition.'
              : 'Recognition stays in this browser. Only the selected language packs are downloaded.'}
        </p>
      </section>

      <section>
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
          className="mb-3 w-full rounded-xl border border-zinc-200 bg-zinc-50 px-3 py-2 text-sm outline-none focus:border-[#40A8E4] dark:border-zinc-700 dark:bg-zinc-950"
        />
        <div className="max-h-72 overflow-auto rounded-2xl border border-zinc-200 dark:border-zinc-800">
          {visible.selected.map(row)}
          {visible.selected.length > 0 && visible.rest.length > 0 && <div className="border-t border-zinc-200 dark:border-zinc-800" />}
          {visible.rest.map(row)}
        </div>
      </section>

      <section className="grid gap-4">
        <label className="flex items-center justify-between gap-3">
          <span>Stop automatically after silence</span>
          <input
            type="checkbox"
            checked={autoStop}
            onChange={(event) => {
              setAutoStop(event.target.checked)
              void save(checked, event.target.checked, silence, saveHistoryFlag)
            }}
            className="h-4 w-4 accent-[#2b8ec4]"
          />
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
            onMouseUp={() => void save(checked, autoStop, silence, saveHistoryFlag)}
            onTouchEnd={() => void save(checked, autoStop, silence, saveHistoryFlag)}
          />
        </label>
        <label className="flex items-center justify-between gap-3">
          <span>Save history</span>
          <input
            type="checkbox"
            checked={saveHistoryFlag}
            onChange={(event) => {
              setSaveHistoryFlag(event.target.checked)
              void save(checked, autoStop, silence, event.target.checked)
            }}
            className="h-4 w-4 accent-[#2b8ec4]"
          />
        </label>
      </section>

      {engine !== 'cloud' && (
        <p className="text-sm text-zinc-500">Stored packs: {stored.length ? stored.join(', ') : 'none yet'}.</p>
      )}

      <div className="flex flex-wrap gap-2">
        <button
          type="button"
          className="rounded-xl bg-[#2b8ec4] px-4 py-2 text-sm font-semibold text-white"
          onClick={() => void save()}
        >
          Save languages
        </button>
      </div>
      <p className="text-sm text-zinc-500">{status}</p>
    </div>
  )
}
